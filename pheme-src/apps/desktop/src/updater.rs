//! Credential-free release updates. Work and filesystem access stay off the UI thread.
use eframe::egui;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
	path::PathBuf,
	sync::{
		Arc,
		atomic::{AtomicBool, AtomicU64, Ordering},
		mpsc,
	},
	time::{Duration, Instant},
};
use tokio::runtime::Runtime;

#[path = "updater_delta.rs"]
mod delta;
#[path = "updater_install.rs"]
mod install;

const RELEASES: &str = "https://api.github.com/repos/ViceVerse-cz/Serein/releases";
/// Serein Mods: the aaa build (`SEREIN_MODS_AAA` set) updates itself from its own GitHub
/// releases: it downloads quietly, and the new aaa.exe replaces the old one when aaa closes.
pub(crate) const AAA: bool = option_env!("SEREIN_MODS_AAA").is_some();
/// Serein Mods: the `owner/name` repository whose releases aaa.exe updates from.
const AAA_REPO: &str = match option_env!("SEREIN_MODS_UPDATE_REPO") {
	Some(repo) => repo,
	None => "alttanr/aaa",
};
/// The running version: an aaa release build carries its release version (`1.YYYYMMDD.N`).
pub(crate) const VERSION: &str = match option_env!("SEREIN_MODS_AAA_VERSION") {
	Some(version) => version,
	None => env!("CARGO_PKG_VERSION"),
};
/// What the status lines call this app.
const APP: &str = if AAA { "Pheme" } else { "Serein" };
fn releases_url() -> String {
	if AAA {
		format!("https://api.github.com/repos/{AAA_REPO}/releases")
	} else {
		RELEASES.to_owned()
	}
}
const MAX_METADATA: usize = 2 * 1024 * 1024;
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
/// How often a running app checks again; it also checks once at launch. Serein Mods: aaa
/// checks every 6 hours, otherwise only when "Check for updates" is clicked.
const CHECK_INTERVAL: Duration = Duration::from_secs(if AAA { 6 * 60 * 60 } else { 60 * 60 });
const LOG_RELEASES: usize = 30;
const LOG_NOTES: usize = 16 * 1024;
const LOG_ITEMS: usize = 60;

#[derive(Clone, Deserialize)]
struct Asset {
	name: String,
	browser_download_url: String,
	size: u64,
}
#[derive(Clone, Deserialize)]
struct Release {
	tag_name: String,
	draft: bool,
	prerelease: bool,
	assets: Vec<Asset>,
	#[serde(default)]
	published_at: Option<String>,
	#[serde(default)]
	body: Option<String>,
}
#[derive(Clone)]
struct Package {
	version: String,
	// `None` on an installation with no in-app installer: the version is still reported,
	// but there is nothing here to download.
	archive: Option<Asset>,
	checksums: Option<Asset>,
	zsync: Option<Asset>,
	/// Serein Mods (aaa): patches from the running version up to this one, applied in order;
	/// empty when the full package is used.
	chain: Vec<Step>,
}
struct Staged {
	directory: PathBuf,
	installation: PathBuf,
}
/// Serein Mods (aaa): an older release that can be installed again: version, date, package.
type Older = Vec<(String, String, Package)>;
enum Outcome {
	Checked(Option<Package>, Vec<ui::updates::LogEntry>, Older),
	Downloaded(Staged),
	Prepared(install::Prepared),
	Cleaned,
}
struct Job {
	receiver: mpsc::Receiver<Result<Outcome, String>>,
	cancel: Arc<AtomicBool>,
	progress: Arc<AtomicU64>,
	total: u64,
}
pub struct Updater {
	demo: bool,
	channel: Option<bool>,
	next_check: Instant,
	last_check: Option<Instant>,
	job: Option<Job>,
	package: Option<Package>,
	staged: Option<Staged>,
	cleanup_pending: Option<Staged>,
	status: String,
	armed: bool,
	helper: Option<install::Prepared>,
	close_requested: bool,
	auto_download: bool,
	demo_available: bool,
	demo_ready: bool,
	log: Option<Vec<ui::updates::LogEntry>>,
	/// Serein Mods (aaa): the install helper is being prepared in the background.
	preparing: bool,
	/// Serein Mods (aaa): preparing the helper failed; retried after the next download.
	prepare_failed: bool,
	/// Serein Mods (aaa): reopen aaa after installing (Restart to update), not just on close.
	relaunch: bool,
	/// Serein Mods (aaa): releases older than this one, which can be installed again.
	older: Older,
	/// Serein Mods (aaa): the version the owner went back to; newer ones are not installed
	/// by themselves until they return to the latest.
	held: Option<String>,
	/// Serein Mods (aaa): the saved Automatic updates choice, read on the first sync.
	automatic: Option<bool>,
	/// Serein Mods (aaa): files left by earlier updates were swept this session.
	swept: bool,
}
impl Updater {
	pub fn new(demo: bool) -> Self {
		Self {
			demo,
			channel: None,
			next_check: Instant::now(),
			last_check: None,
			job: None,
			package: None,
			staged: None,
			cleanup_pending: None,
			status: "Updates have not been checked yet.".into(),
			armed: false,
			helper: None,
			close_requested: false,
			auto_download: false,
			demo_available: false,
			demo_ready: false,
			log: None,
			preparing: false,
			prepare_failed: false,
			relaunch: false,
			swept: false,
			older: Vec::new(),
			held: hold::load(),
			automatic: None,
		}
	}

	/// Returns true only when a prepared restart should enter the normal close/draft gate.
	pub fn sync(
		&mut self,
		ctx: &egui::Context,
		runtime: &Runtime,
		view: &mut ui::updates::Updates,
		enabled: bool,
	) -> bool {
		let check = std::mem::take(&mut view.check_requested);
		let download = std::mem::take(&mut view.download_requested);
		let restart = std::mem::take(&mut view.restart_requested);
		if self.demo {
			if self.channel != Some(view.nightly) {
				self.demo_available = false;
				self.demo_ready = false;
			}
			self.channel = Some(view.nightly);
			if check {
				self.demo_available = true;
				view.log = demo_log();
				self.status =
					"Synthetic preview: Serein 99.0.0 is available. No network request was made."
						.into();
			}
			if download && self.demo_available {
				self.demo_ready = true;
				self.status =
					"Synthetic preview: update ready to restart. No files were downloaded.".into();
			}
			if restart && self.demo_ready {
				self.status =
					"Synthetic preview: restart simulated. No installation was changed.".into();
			}
			view.status.clone_from(&self.status);
			view.available = self.demo_available;
			view.ready = self.demo_ready;
			view.busy = false;
			view.progress = None;
			view.supported = true;
			return false;
		}
		// Serein Mods: an in-app update from upstream would replace this build and drop the
		// mods, so only the aaa build updates in-app, from its own releases; it always
		// downloads automatically and has one channel.
		let supported = AAA && cfg!(windows);
		// Serein Mods: other builds never check upstream Serein at all; new Serein versions
		// arrive as patches.
		if !AAA {
			if let Some(job) = &self.job {
				job.cancel.store(true, Ordering::Relaxed);
			}
			view.supported = false;
			view.busy = false;
			view.available = false;
			view.ready = false;
			view.progress = None;
			view.status = "This build doesn't update itself; Serein updates arrive as patches.".into();
			return false;
		}
		if AAA {
			// Serein Mods: Automatic updates is the owner's choice, on unless turned off.
			let saved = *self.automatic.get_or_insert_with(|| {
				let on = automatic::load();
				view.auto_update = on;
				on
			});
			if view.auto_update != saved {
				automatic::save(view.auto_update);
				self.automatic = Some(view.auto_update);
			}
			view.nightly = false;
			// Restart to update: install now and reopen. Before the helper is ready, this
			// waits for it; once it is, the app closes for the install.
			if restart && self.staged.is_some() {
				self.relaunch = true;
				if self.armed {
					self.close_requested = true;
				}
			}
		}
		view.supported = supported;
		view.flatpak = install::flatpak_session();
		view.linux_update_cmd = install::linux_package_manager_update_command().map(str::to_owned);
		if !enabled {
			if let Some(job) = &self.job {
				job.cancel.store(true, Ordering::Relaxed);
			}
			view.busy = self.job.is_some();
			view.available = false;
			view.ready = false;
			view.progress = None;
			view.status = if cfg!(debug_assertions) {
				"Update checks are disabled in debug builds."
			} else {
				"Load update preferences or choose your update settings to enable checking."
			}
			.into();
			return false;
		}
		if supported && !std::mem::replace(&mut self.swept, true) {
			runtime.spawn(async {
				// The helper that just installed this version finishes its own cleanup first.
				tokio::time::sleep(Duration::from_secs(20)).await;
				let _ = tokio::task::spawn_blocking(install::sweep_leftovers).await;
			});
		}
		if AAA && supported {
			view.held = self.held.clone();
			if std::mem::take(&mut view.return_to_latest) {
				hold::clear();
				self.held = None;
				self.next_check = Instant::now();
				self.last_check = None;
				if self.package.is_some() && self.staged.is_none() {
					self.auto_download = true;
				}
			}
			if let Some(target) = view.downgrade_requested.take()
				&& let Some(package) = self
					.older
					.iter()
					.find(|(version, ..)| *version == target)
					.map(|(.., package)| package.clone())
			{
				// Anything already downloaded or prepared for another version is dropped.
				if let Some(job) = &self.job {
					job.cancel.store(true, Ordering::Relaxed);
				}
				self.armed = false;
				self.relaunch = false;
				self.close_requested = false;
				self.prepare_failed = false;
				self.discard_stage();
				hold::save(&target);
				self.held = Some(target.clone());
				self.package = Some(package);
				self.auto_download = true;
				self.status = format!("Going back to {APP} {target}…");
			}
			if download {
				// Downloading a newer version by hand also ends the hold.
				hold::clear();
				self.held = None;
			}
		}
		if self.channel != Some(view.nightly) {
			if let Some(job) = &self.job {
				job.cancel.store(true, Ordering::Relaxed);
			}
			self.channel = Some(view.nightly);
			self.package = None;
			self.auto_download = false;
			self.cancel_restart();
			self.discard_stage();
			self.next_check = Instant::now();
			self.last_check = None;
			self.status = "Updates have not been checked on this channel yet.".into();
			view.log.clear();
		}
		if let Some(job) = &self.job {
			match job.receiver.try_recv() {
				Ok(result) => {
					let cancelled = job.cancel.load(Ordering::Relaxed);
					self.job = None;
					if cancelled {
						match result {
							Ok(Outcome::Downloaded(stage)) => {
								self.queue_cleanup(stage);
							}
							Ok(Outcome::Prepared(helper)) => {
								self.helper = Some(helper);
							}
							_ => {}
						}
					} else {
						match result {
							Ok(Outcome::Checked(package, log, older)) => {
								self.log = Some(log);
								self.older = older;
								self.status = package.as_ref().map_or_else(
									|| {
										if AAA {
											"aaa is up to date.".into()
										} else {
											"Serein is up to date on this channel.".into()
										}
									},
									|p| {
										if AAA && !view.auto_update {
											format!(
												"{APP} {} is available. Automatic updates are off; choose Download update to get it.",
												p.version
											)
										} else if AAA {
											format!("{APP} {} is available. Downloading…", p.version)
										} else if install::flatpak_session() {
											format!(
												"Serein {} is available. Update with `flatpak update` or your Software center.",
												p.version,
											)
										} else if install::nix_session() {
											format!(
												"Serein {} is available. Update it through Nix.",
												p.version,
											)
										} else if let Some(cmd) =
											install::linux_package_manager_update_command()
										{
											format!(
												"Serein {} is available. Run `{cmd}` to update.",
												p.version,
											)
										} else {
											format!("Serein {} is available.", p.version)
										}
									},
								);
								// Serein Mods (aaa): while held on an older version, a newer one waits.
								if let (Some(held), Some(newer)) = (&self.held, &package) {
									self.status = format!(
										"Staying on {APP} {held}. {APP} {} is available; choose Return to latest to update.",
										newer.version
									);
									self.auto_download = false;
								} else {
									self.auto_download = true;
								}
								self.package = package;
							}
							Ok(Outcome::Downloaded(stage)) => {
								self.staged = Some(stage);
								self.prepare_failed = false;
								self.status =
									"Update downloaded and verified. Restart when you are ready."
										.into();
							}
							Ok(Outcome::Cleaned) => {}
							Ok(Outcome::Prepared(helper)) if AAA => {
								// Serein Mods: armed quietly; the install runs when aaa closes.
								self.preparing = false;
								self.helper = Some(helper);
								self.armed = true;
								self.close_requested = self.relaunch;
								self.status = format!(
									"aaa {} is ready. It installs when aaa closes, or restart now.",
									self.package
										.as_ref()
										.map_or("update", |package| package.version.as_str())
								);
							}
							Ok(Outcome::Prepared(helper)) => {
								self.helper = Some(helper);
								self.armed = true;
								self.close_requested = true;
								self.status =
									"Update ready. Close Serein to install and restart.".into();
							}
							Err(error) => {
								if std::mem::take(&mut self.preparing) {
									self.prepare_failed = true;
									self.relaunch = false;
								}
								self.auto_download = false;
								self.status = error;
								self.next_check = Instant::now() + CHECK_INTERVAL;
							}
						}
					}
				}
				Err(mpsc::TryRecvError::Disconnected) => {
					self.job = None;
					self.status = "The update worker stopped. Please try again.".into();
				}
				Err(mpsc::TryRecvError::Empty) => {}
			}
		}
		if self.job.is_none() {
			if let Some(stage) = self.cleanup_pending.take() {
				let helper = self.helper.take();
				self.start(runtime, ctx, 0, move |_, _| async move {
					tokio::task::spawn_blocking(move || {
						if let Some(helper) = helper {
							helper.stop();
						}
						install::cleanup(&stage.directory);
					})
					.await
					.map_err(|_| "Could not clear old update storage.".to_owned())?;
					Ok(Outcome::Cleaned)
				});
			} else if self.staged.is_some()
				&& !self.armed
				&& (if AAA {
					// Serein Mods: a verified download gets its install helper straight away.
					self.helper.is_none() && !self.prepare_failed
				} else {
					restart
				}) {
				self.preparing = AAA;
				let stage = self.staged.as_ref().expect("checked stage");
				let directory = stage.directory.clone();
				let installation = stage.installation.clone();
				let version = self.package.as_ref().map(|p| p.version.clone());
				let old_helper = self.helper.take();
				self.start(runtime, ctx, 0, move |cancel, _| async move {
					let helper = tokio::task::spawn_blocking(move || {
						if let Some(helper) = old_helper {
							helper.stop();
						}
						if cancel.load(Ordering::Relaxed) {
							return Err("Update cancelled.".into());
						}
						install::prepare_restart(&directory, &installation, version.as_deref())
					})
					.await
					.map_err(|_| "Could not prepare the update restart.".to_owned())??;
					Ok(Outcome::Prepared(helper))
				});
				self.status = if AAA {
					"Getting the update ready…"
				} else {
					"Preparing to restart…"
				}
				.into();
			} else if supported
				&& (download || (view.auto_update && self.auto_download))
				&& self.package.is_some()
				&& self.staged.is_none()
			{
				let package = self.package.as_ref().expect("checked package").clone();
				// Serein Mods (aaa): a patch download is measured against its own size.
				let total = if package.chain.is_empty() {
					package
						.archive
						.as_ref()
						.expect("a supported platform's checked package has a downloadable archive")
						.size
				} else {
					package.chain.iter().map(|step| step.patch.size).sum()
				};
				self.auto_download = false;
				self.status = if package.chain.len() > 1 {
					format!(
						"Downloading {} small patches up to {APP} {}…",
						package.chain.len(),
						package.version
					)
				} else if !package.chain.is_empty() {
					format!("Downloading the {APP} {} patch…", package.version)
				} else {
					format!("Downloading {APP} {}…", package.version)
				};
				self.start(runtime, ctx, total, move |cancel, progress| {
					download_package(package, cancel, progress)
				});
			} else if self.staged.is_none() && (check || Instant::now() >= self.next_check) {
				if check
					&& self
						.last_check
						.is_some_and(|last| last.elapsed() < Duration::from_secs(60))
				{
					self.status = "Please wait one minute between update checks.".into();
				} else {
					self.last_check = Some(Instant::now());
					self.next_check = Instant::now() + CHECK_INTERVAL;
					let nightly = view.nightly;
					self.start(runtime, ctx, 0, move |cancel, _| async move {
						check_release(nightly, cancel)
							.await
							.map(|(package, log, older)| Outcome::Checked(package, log, older))
					});
					self.status = "Checking for updates…".into();
				}
			}
		}
		view.busy = self.job.is_some();
		view.progress = self.job.as_ref().filter(|job| job.total > 0).map(|job| {
			(job.progress.load(Ordering::Relaxed) as f64 / job.total as f64).min(1.0) as f32
		});
		view.available = self.package.is_some()
			|| self.staged.is_some()
			|| self.job.as_ref().is_some_and(|job| job.total > 0);
		view.ready = self.staged.is_some() && self.job.is_none();
		view.status.clone_from(&self.status);
		if let Some(log) = self.log.take() {
			view.log = log;
			view.older = self
				.older
				.iter()
				.map(|(version, date, _)| (version.clone(), date.clone(), stays(version)))
				.collect();
		}
		if self.job.is_some() {
			ctx.request_repaint_after(Duration::from_millis(200));
		} else if self.staged.is_none() {
			ctx.request_repaint_after(
				self.next_check
					.saturating_duration_since(Instant::now())
					.max(Duration::from_secs(1)),
			);
		}
		std::mem::take(&mut self.close_requested)
	}
	fn start<F, Fut>(&mut self, runtime: &Runtime, ctx: &egui::Context, total: u64, work: F)
	where
		F: FnOnce(Arc<AtomicBool>, Arc<AtomicU64>) -> Fut + Send + 'static,
		Fut: std::future::Future<Output = Result<Outcome, String>> + Send + 'static,
	{
		let (sender, receiver) = mpsc::sync_channel(1);
		let cancel = Arc::new(AtomicBool::new(false));
		let progress = Arc::new(AtomicU64::new(0));
		let worker_cancel = Arc::clone(&cancel);
		let worker_progress = Arc::clone(&progress);
		let ctx = ctx.clone();
		runtime.spawn(async move {
			let result = work(worker_cancel, worker_progress)
				.await
				.map_err(|error| format!("Update failed: {error}"));
			if let Err(mpsc::SendError(result)) = sender.send(result) {
				tokio::task::spawn_blocking(move || match result {
					Ok(Outcome::Downloaded(stage)) => install::cleanup(&stage.directory),
					Ok(Outcome::Prepared(helper)) => helper.stop(),
					_ => {}
				});
			}
			ctx.request_repaint();
		});
		self.job = Some(Job {
			receiver,
			cancel,
			progress,
			total,
		});
	}
	/// Serein Mods (aaa): a download to throw away. One waits for the worker; a second one at the
	/// same time (a version chosen while another download was dropped) is removed straight away.
	fn queue_cleanup(&mut self, stage: Staged) {
		if let Some(earlier) = self.cleanup_pending.replace(stage) {
			std::thread::spawn(move || install::cleanup(&earlier.directory));
		}
	}
	fn discard_stage(&mut self) {
		if let Some(stage) = self.staged.take() {
			self.queue_cleanup(stage);
		}
	}

	pub fn cancel_restart(&mut self) {
		// Serein Mods: aaa stays armed to install on close; only the immediate restart stops.
		if AAA {
			self.relaunch = false;
			self.close_requested = false;
			return;
		}
		self.armed = false;
		self.close_requested = false;
		if let Some(job) = &self.job {
			job.cancel.store(true, Ordering::Relaxed);
		}
	}

	/// Called only during the application's approved shutdown, after draft/close gates.
	pub fn finish_restart(&mut self) -> Result<bool, String> {
		if self.demo || !self.armed {
			return Ok(false);
		}
		let handing_off = self.staged.is_some();
		if handing_off {
			// Serein Mods: aaa's helper reopens the app only after Restart to update.
			let contents: &[u8] = match (AAA, self.relaunch) {
				(false, _) => b"",
				(true, true) => b"restart",
				(true, false) => b"close",
			};
			std::fs::write(
				&self
					.helper
					.as_ref()
					.ok_or("No update helper is ready.")?
					.marker,
				contents,
			)
			.map_err(|_| "Could not hand off the update to the installer.".to_owned())?;
			self.staged = None; // The helper owns cleanup after this handoff.
			self.helper = None;
		}
		self.armed = false;
		Ok(handing_off)
	}
}
impl Drop for Updater {
	fn drop(&mut self) {
		if let Some(job) = &self.job {
			job.cancel.store(true, Ordering::Relaxed);
		}
		let helper = self.helper.take();
		let stage = self.staged.take().or_else(|| self.cleanup_pending.take());
		if helper.is_some() || stage.is_some() {
			std::thread::spawn(move || {
				if let Some(helper) = helper {
					helper.stop();
				}
				if let Some(stage) = stage {
					install::cleanup(&stage.directory);
				}
			});
		}
	}
}

fn client() -> Result<wreq::Client, String> {
	wreq::Client::builder()
		.https_only(true)
		.no_proxy()
		.user_agent(if AAA {
			"aaa-updater"
		} else {
			concat!("Serein/", env!("CARGO_PKG_VERSION"))
		})
		.connect_timeout(Duration::from_secs(10))
		.read_timeout(Duration::from_secs(30))
		.timeout(Duration::from_secs(600))
		.redirect(wreq::redirect::Policy::custom(|attempt| {
			if attempt.previous.len() < 5
				&& url::Url::parse(&attempt.uri.to_string()).is_ok_and(|url| trusted_url(&url))
			{
				attempt.follow()
			} else {
				attempt.error("Untrusted update redirect")
			}
		}))
		.build()
		.map_err(|_| "Could not initialize secure update transport.".into())
}
fn trusted_url(url: &url::Url) -> bool {
	url.scheme() == "https"
		&& url.port_or_known_default() == Some(443)
		&& url.username().is_empty()
		&& url.password().is_none()
		&& url.fragment().is_none()
		&& matches!(
			url.host_str(),
			Some(
				"api.github.com"
					| "github.com"
					| "release-assets.githubusercontent.com"
					| "objects.githubusercontent.com"
			)
		)
}
async fn response(client: &wreq::Client, url: &str) -> Result<wreq::Response, String> {
	if !url::Url::parse(url).is_ok_and(|url| trusted_url(&url)) {
		return Err("The release contains an untrusted download address.".into());
	}
	let response = client
		.get(url)
		.header(wreq::header::ACCEPT, "application/vnd.github+json")
		.send()
		.await
		.map_err(|_| "Could not reach GitHub. Check your connection and try again.".to_owned())?;
	match response.status().as_u16() {
		200 => Ok(response),
		403 | 429 => Err("GitHub's update limit was reached. Try again later.".into()),
		404 => Err("No published release is available on this channel yet.".into()),
		_ => Err("GitHub could not provide the update. Try again later.".into()),
	}
}
async fn bounded_body(
	client: &wreq::Client,
	url: &str,
	limit: usize,
	cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
	let response = response(client, url).await?;
	if response
		.content_length()
		.is_some_and(|length| length > limit as u64)
	{
		return Err("Release metadata exceeds the size limit.".into());
	}
	let mut body = Vec::new();
	let mut response_body = std::pin::pin!(response.bytes_stream());
	while let Some(chunk) = futures_util::StreamExt::next(&mut response_body)
		.await
		.transpose()
		.map_err(|_| "The update response was interrupted.".to_owned())?
	{
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		if chunk.len() > limit.saturating_sub(body.len()) {
			return Err("Release metadata exceeds the size limit.".into());
		}
		body.extend_from_slice(&chunk);
	}
	Ok(body)
}
fn release_version(tag: &str) -> Option<semver::Version> {
	if tag.len() > 96
		|| !tag
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
	{
		return None;
	}
	semver::Version::parse(tag.strip_prefix('v')?).ok()
}
fn asset_name(tag: &str) -> Option<String> {
	if AAA {
		return (cfg!(windows) && cfg!(target_arch = "x86_64"))
			.then(|| format!("aaa-{tag}-Windows-X64.zip"));
	}
	if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
		return install::appimage_session().then(|| format!("serein-{tag}-Linux-X64.AppImage"));
	}
	let os = if cfg!(target_os = "macos") {
		"macOS"
	} else if cfg!(windows) {
		"Windows"
	} else {
		return None;
	};
	let arch = if cfg!(target_arch = "aarch64") {
		"ARM64"
	} else if cfg!(target_arch = "x86_64") {
		"X64"
	} else {
		return None;
	};
	Some(format!("serein-{tag}-{os}-{arch}.zip"))
}
fn on_channel(release: &Release, version: &semver::Version, nightly: bool) -> bool {
	// Serein Mods: aaa has one channel, its published (non-draft, non-prerelease) releases.
	if AAA {
		return !release.draft && !release.prerelease && version.pre.is_empty();
	}
	let is_nightly = version.pre.as_str().starts_with("nightly.");
	!release.draft
		&& ((nightly && release.prerelease && is_nightly)
			|| (!nightly && !release.prerelease && version.pre.is_empty()))
}
/// Releases between the running build and the newest one, notes reduced to plain bullets.
fn release_log(
	releases: &[Release],
	nightly: bool,
	current: &semver::Version,
) -> Vec<ui::updates::LogEntry> {
	let mut entries = releases
		.iter()
		.filter_map(|release| {
			let version = release_version(&release.tag_name)?;
			(version > *current && on_channel(release, &version, nightly))
				.then_some((version, release))
		})
		.collect::<Vec<_>>();
	entries.sort_by(|a, b| b.0.cmp(&a.0));
	entries
		.into_iter()
		.take(LOG_RELEASES)
		.map(|(version, release)| ui::updates::LogEntry {
			version: version.to_string(),
			date: release
				.published_at
				.as_deref()
				.and_then(|date| date.get(..10))
				.filter(|date| date.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
				.unwrap_or_default()
				.to_owned(),
			sections: release_notes(release.body.as_deref().unwrap_or_default()),
		})
		.collect()
}
/// Release-please markdown to `(heading, bullets)`: links keep their text, commit hashes go.
fn release_notes(body: &str) -> Vec<(String, Vec<String>)> {
	let body = body
		.get(..body.floor_char_boundary(LOG_NOTES))
		.unwrap_or(body);
	let mut sections: Vec<(String, Vec<String>)> = Vec::new();
	let mut items = 0;
	for line in body.lines().map(str::trim) {
		if let Some(heading) = line.strip_prefix("### ") {
			sections.push((plain_markdown(heading), Vec::new()));
		} else if let Some(item) = line.strip_prefix("* ").or_else(|| line.strip_prefix("- ")) {
			let item = plain_markdown(item);
			if item.is_empty() || items == LOG_ITEMS {
				continue;
			}
			items += 1;
			if sections.is_empty() {
				sections.push((String::new(), Vec::new()));
			}
			sections.last_mut().expect("pushed").1.push(item);
		}
	}
	sections.retain(|(_, items)| !items.is_empty());
	sections
}
fn plain_markdown(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut rest = text;
	while let Some(open) = rest.find('[') {
		let Some(mid) = rest[open..].find("](").map(|i| open + i) else {
			break;
		};
		let Some(close) = rest[mid..].find(')').map(|i| mid + i) else {
			break;
		};
		out.push_str(&rest[..open]);
		out.push_str(&rest[open + 1..mid]);
		rest = &rest[close + 1..];
	}
	out.push_str(rest);
	let mut out = out.replace("**", "").replace('`', "");
	// Release-please closes every bullet with its commit, ` (abc1234)` once unlinked.
	if out.ends_with(')')
		&& let Some(start) = out.rfind(" (")
		&& out[start + 2..out.len() - 1]
			.bytes()
			.all(|b| b.is_ascii_hexdigit())
	{
		out.truncate(start);
	}
	out.trim().to_owned()
}
fn select_release(
	releases: Vec<Release>,
	nightly: bool,
	current: &semver::Version,
) -> Result<Option<Package>, String> {
	if releases.len() > 100 {
		return Err("The release list exceeds its limit.".into());
	}
	// Serein Mods: every release on the channel is kept, for aaa's patch chain.
	// Once on 1.x.x (minor < 10_000), ignore legacy 1.YYYYMMDD.N date tags so they never
	// outrank semantic releases.
	let published: Vec<(semver::Version, Release)> = releases
		.into_iter()
		.filter_map(|release| {
			let version = release_version(&release.tag_name)?;
			if AAA && current.minor < 10_000 && version.minor >= 10_000 {
				return None;
			}
			on_channel(&release, &version, nightly).then_some((version, release))
		})
		.collect();
	let candidate = published
		.iter()
		.max_by(|a, b| a.0.cmp(&b.0))
		.cloned();
	let Some((version, release)) = candidate else {
		return Err("No published release is available on this channel yet.".into());
	};
	// Channel changes never silently downgrade an installed build.
	if version <= *current {
		return Ok(None);
	}
	if release.assets.len() > 32 {
		return Err("The release contains too many assets.".into());
	}
	// No in-app installer for this installation: still report the newer version so the
	// UI can show it, but there is no asset to look up or download.
	let Some(wanted) = asset_name(&release.tag_name) else {
		return Ok(Some(Package {
			version: version.to_string(),
			archive: None,
			checksums: None,
			zsync: None,
			chain: Vec::new(),
		}));
	};
	let find = |name: &str| release_asset(&release, name);
	let archive = if AAA {
		let ver = release.tag_name.trim_start_matches('v');
		find(&format!("pheme-{ver}.zip")).or_else(|_| find(&wanted))?
	} else {
		find(&wanted)?
	};
	let checksums = find("SHA256SUMS.txt")?;
	let zsync = wanted
		.ends_with(".AppImage")
		.then(|| find(&format!("{wanted}.zsync")).ok())
		.flatten()
		.filter(|asset| asset.size <= delta::MAX_CONTROL as u64);
	if checksums.size > 64 * 1024 {
		return Err("The checksum list exceeds its size limit.".into());
	}
	let chain = if AAA {
		patch_chain(&published, current, archive.size)
	} else {
		Vec::new()
	};
	Ok(Some(Package {
		version: version.to_string(),
		archive: Some(archive),
		checksums: Some(checksums),
		zsync,
		chain,
	}))
}

/// One release's asset `name`, checked to be a sane download from this app's own repository.
fn release_asset(release: &Release, name: &str) -> Result<Asset, String> {
	let mut found = release.assets.iter().filter(|asset| asset.name == name);
	let asset = found
		.next()
		.ok_or_else(|| format!("This release has no {name} package. Try a later release."))?;
	if found.next().is_some()
		|| asset.size == 0
		|| asset.size > MAX_DOWNLOAD
		|| asset.browser_download_url.len() > 4096
	{
		return Err("The release asset metadata is invalid.".into());
	}
	let expected = format!(
		"https://github.com/{}/releases/download/{}/{name}",
		if AAA { AAA_REPO } else { "ViceVerse-cz/Serein" },
		release.tag_name
	);
	if asset.browser_download_url != expected {
		return Err(format!("The asset is not from the {APP} release repository."));
	}
	Ok(asset.clone())
}

/// Serein Mods (aaa): one step of a patch chain: the patch into a release, that release's
/// checksum list, and the name its rebuilt aaa.exe is listed under there.
#[derive(Clone)]
struct Step {
	patch: Asset,
	sums: Asset,
	exe: String,
}
/// Most patches applied in one update; a copy further behind takes the full package.
const MAX_CHAIN: usize = 24;

/// Serein Mods (aaa): every patch from the running version up to the newest release, in order,
/// each made from the release before it. Empty (so the full package is used) if any link is
/// missing, there are too many, or together they are no smaller than the full package.
fn patch_chain(
	published: &[(semver::Version, Release)],
	current: &semver::Version,
	full: u64,
) -> Vec<Step> {
	let mut newer: Vec<_> = published.iter().filter(|(v, _)| v > current).collect();
	newer.sort_by(|a, b| a.0.cmp(&b.0));
	if newer.len() > MAX_CHAIN {
		return Vec::new();
	}
	let mut from = current.clone();
	let mut chain = Vec::new();
	let mut total = 0_u64;
	for (version, release) in newer {
		let pheme_patch = format!("pheme-{}-from-v{from}.patch", release.tag_name);
		let aaa_patch = format!("aaa-{}-from-v{from}.patch", release.tag_name);
		let (patch, exe) = if let Ok(patch) = release_asset(release, &pheme_patch) {
			(patch, format!("pheme-{}-Windows-X64.exe", release.tag_name))
		} else if let Ok(patch) = release_asset(release, &aaa_patch) {
			(patch, format!("aaa-{}-Windows-X64.exe", release.tag_name))
		} else {
			return Vec::new();
		};
		let Ok(sums) = release_asset(release, "SHA256SUMS.txt") else {
			return Vec::new();
		};
		if sums.size > 64 * 1024 {
			return Vec::new();
		}
		total = total.saturating_add(patch.size);
		chain.push(Step { patch, sums, exe });
		from = version.clone();
	}
	if total >= full { Vec::new() } else { chain }
}
/// Most older releases offered to go back to.
const OLDER_RELEASES: usize = 15;
/// Serein Mods (aaa): the first release that keeps an older version once chosen. Earlier ones
/// do not know about the hold and update themselves back to the latest.
const HOLD_SINCE: semver::Version = semver::Version::new(1, 2, 13);
fn stays(version: &str) -> bool {
	semver::Version::parse(version).is_ok_and(|version| version >= HOLD_SINCE)
}

/// Serein Mods (aaa): published releases older than the running one, newest first, each with
/// its full package and, where the running release carries one, a reverse patch down to it.
fn older_releases(releases: &[Release], current: &semver::Version) -> Older {
	let running = releases
		.iter()
		.find(|release| release_version(&release.tag_name).as_ref() == Some(current));
	let mut older: Vec<_> = releases
		.iter()
		.filter_map(|release| {
			let version = release_version(&release.tag_name)?;
			(version < *current
				&& version.minor < 10_000
				&& on_channel(release, &version, false)
				&& release.assets.len() <= 32)
				.then_some((version, release))
		})
		.collect();
	older.sort_by(|a, b| b.0.cmp(&a.0));
	older
		.into_iter()
		.take(OLDER_RELEASES)
		.filter_map(|(version, release)| {
			let ver = release.tag_name.trim_start_matches('v');
			let archive = release_asset(release, &format!("pheme-{ver}.zip"))
				.or_else(|_| {
					let name = asset_name(&release.tag_name).ok_or_else(String::new)?;
					release_asset(release, &name)
				})
				.ok()?;
			let checksums = release_asset(release, "SHA256SUMS.txt")
				.ok()
				.filter(|sums| sums.size <= 64 * 1024)?;
			let chain = running
				.and_then(|running| {
					let patch = release_asset(
						running,
						&format!("pheme-{}-from-v{current}.patch", release.tag_name),
					)
					.ok()
					.filter(|patch| patch.size < archive.size)?;
					let sums = release_asset(running, "SHA256SUMS.txt")
						.ok()
						.filter(|sums| sums.size <= 64 * 1024)?;
					Some(vec![Step {
						patch,
						sums,
						exe: format!("pheme-{}-Windows-X64.exe", release.tag_name),
					}])
				})
				.unwrap_or_default();
			let date = release
				.published_at
				.as_deref()
				.and_then(|date| date.get(..10))
				.filter(|date| date.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
				.unwrap_or_default()
				.to_owned();
			Some((
				version.to_string(),
				date,
				Package {
					version: version.to_string(),
					archive: Some(archive),
					checksums: Some(checksums),
					zsync: None,
					chain,
				},
			))
		})
		.collect()
}

/// Serein Mods (aaa): whether new versions download by themselves. Kept in its own file, on by
/// default: the shared `auto_update` preference was saved as off by builds that ignored it.
mod automatic {
	fn file() -> Option<std::path::PathBuf> {
		Some(
			std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
				.join("aaa")
				.join("serein-mods")
				.join("automatic-updates-off"),
		)
	}
	pub(super) fn load() -> bool {
		file().is_none_or(|path| !path.is_file())
	}
	pub(super) fn save(on: bool) {
		let Some(path) = file() else {
			return;
		};
		if on {
			let _ = std::fs::remove_file(path);
		} else {
			if let Some(parent) = path.parent() {
				let _ = std::fs::create_dir_all(parent);
			}
			let _ = std::fs::write(path, b"");
		}
	}
}

/// Serein Mods (aaa): the version the owner chose to stay on, kept beside the other mod
/// settings. It lapses once a different version runs (a newer one was installed some other way).
mod hold {
	fn file() -> Option<std::path::PathBuf> {
		Some(
			std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
				.join("aaa")
				.join("serein-mods")
				.join("update-hold.txt"),
		)
	}
	pub(super) fn load() -> Option<String> {
		if !super::AAA {
			return None;
		}
		let held = std::fs::read_to_string(file()?).ok()?;
		let held = held.trim();
		if held == super::VERSION {
			return Some(held.to_owned());
		}
		clear();
		None
	}
	pub(super) fn save(version: &str) {
		if let Some(path) = file() {
			if let Some(parent) = path.parent() {
				let _ = std::fs::create_dir_all(parent);
			}
			let _ = std::fs::write(path, version);
		}
	}
	pub(super) fn clear() {
		if let Some(path) = file() {
			let _ = std::fs::remove_file(path);
		}
	}
}

async fn check_release(
	nightly: bool,
	cancel: Arc<AtomicBool>,
) -> Result<(Option<Package>, Vec<ui::updates::LogEntry>, Older), String> {
	let client = client()?;
	let releases = releases_url();
	// Serein Mods: aaa reads its release list so the update log shows every new version.
	let list = nightly || AAA;
	let endpoint = if list {
		format!("{releases}?per_page=100")
	} else {
		format!("{releases}/latest")
	};
	let body = bounded_body(&client, &endpoint, MAX_METADATA, &cancel).await?;
	let releases = if list {
		serde_json::from_slice::<Vec<Release>>(&body)
	} else {
		serde_json::from_slice::<Release>(&body).map(|r| vec![r])
	}
	.map_err(|_| "GitHub returned invalid release metadata.".to_owned())?;
	let current = semver::Version::parse(VERSION)
		.map_err(|_| "This build has an invalid version.".to_owned())?;
	let log = release_log(&releases, nightly, &current);
	let older = if AAA { older_releases(&releases, &current) } else { Vec::new() };
	select_release(releases, nightly, &current).map(|package| (package, log, older))
}
fn demo_log() -> Vec<ui::updates::LogEntry> {
	[
		(
			"99.0.0",
			"2026-09-30",
			"Message search filters",
			"Fixed voice reconnects after sleep",
		),
		(
			"98.2.0",
			"2026-09-20",
			"Forum gallery view",
			"Reply previews keep their attachment icon",
		),
	]
	.into_iter()
	.map(|(version, date, feature, fix)| ui::updates::LogEntry {
		version: version.into(),
		date: date.into(),
		sections: vec![
			(
				"Features".into(),
				vec![format!("Synthetic preview: {feature}")],
			),
			(
				"Bug Fixes".into(),
				vec![format!("Synthetic preview: {fix}")],
			),
		],
	})
	.collect()
}
fn checksum(body: &[u8], name: &str) -> Result<[u8; 32], String> {
	let body = std::str::from_utf8(body).map_err(|_| "The checksum file is invalid.".to_owned())?;
	let mut result = None;
	for line in body.lines() {
		let mut fields = line.split_whitespace();
		let (Some(hash), Some(file)) = (fields.next(), fields.next()) else {
			continue;
		};
		if file
			.trim_start_matches('*')
			.strip_prefix("./")
			.unwrap_or(file.trim_start_matches('*'))
			!= name
		{
			continue;
		}
		if result.is_some()
			|| fields.next().is_some()
			|| hash.len() != 64
			|| !hash.bytes().all(|b| b.is_ascii_hexdigit())
		{
			return Err("The package checksum is invalid or duplicated.".into());
		}
		let mut bytes = [0; 32];
		for (i, byte) in bytes.iter_mut().enumerate() {
			*byte = u8::from_str_radix(&hash[i * 2..i * 2 + 2], 16)
				.map_err(|_| "Invalid checksum.".to_owned())?;
		}
		result = Some(bytes);
	}
	result.ok_or_else(|| "The release has no checksum for this package.".into())
}
async fn download_package(
	package: Package,
	cancel: Arc<AtomicBool>,
	progress: Arc<AtomicU64>,
) -> Result<Outcome, String> {
	// Only reachable on a platform with an in-app installer; `select_release` only omits
	// these when there is nothing to download, and that path never reaches this function.
	let archive = package
		.archive
		.ok_or("This platform cannot install updates in-app.")?;
	let checksums = package
		.checksums
		.ok_or("This platform cannot install updates in-app.")?;
	let client = client()?;
	let checksum_body =
		bounded_body(&client, &checksums.browser_download_url, 64 * 1024, &cancel).await?;
	let expected = checksum(&checksum_body, &archive.name)?;
	let stage = tokio::task::spawn_blocking(install::create_stage)
		.await
		.map_err(|_| "Could not prepare update storage.".to_owned())??;
	let directory = stage.directory.clone();
	let chain = package.chain.clone();
	let result = async {
		// Serein Mods (aaa): the small patches first; if anything about them fails, the full zip.
		if !chain.is_empty() {
			match apply_chain(&client, &chain, &directory, &cancel, &progress).await {
				Ok(()) => return Ok(()),
				Err(_) if cancel.load(Ordering::Relaxed) => return Err("Update cancelled.".into()),
				Err(_) => {
					let path = directory.clone();
					tokio::task::spawn_blocking(move || install::discard_patch(&path))
						.await
						.map_err(|_| "Could not discard the patch.".to_owned())??;
				}
			}
		}
		let reused = if let Some(control) = package.zsync.filter(|_| install::appimage_session()) {
			delta::download(
				&client,
				&archive,
				&control,
				&checksum_body,
				&stage,
				&cancel,
				&progress,
			)
			.await
			.is_ok()
		} else {
			false
		};
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		if !reused {
			let partial = directory.join("package.zip");
			match tokio::fs::remove_file(&partial).await {
				Ok(()) => {}
				Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
				Err(_) => return Err("Could not discard the partial update.".into()),
			}
			progress.store(0, Ordering::Relaxed);
			download_full(&client, &archive, &directory, &expected, &cancel, &progress).await?;
		}
		let path = directory.clone();
		let installation = stage.installation.clone();
		tokio::task::spawn_blocking(move || install::unpack(&path, &installation, &cancel))
			.await
			.map_err(|_| "Could not unpack the update.".to_owned())??;
		Ok(())
	}
	.await;
	match result {
		Ok(()) => Ok(Outcome::Downloaded(stage)),
		Err(error) => {
			tokio::task::spawn_blocking(move || install::cleanup(&directory))
				.await
				.ok();
			Err(error)
		}
	}
}

/// Serein Mods (aaa): applies each patch of the chain in turn, starting from the running aaa.exe.
/// Every patch and every rebuilt aaa.exe must match its own release's SHA256SUMS.txt; the final
/// one is staged for the install helper. Any mismatch stages nothing.
async fn apply_chain(
	client: &wreq::Client,
	chain: &[Step],
	directory: &std::path::Path,
	cancel: &Arc<AtomicBool>,
	progress: &AtomicU64,
) -> Result<(), String> {
	let mut current = tokio::task::spawn_blocking(install::read_running)
		.await
		.map_err(|_| "Could not read the running aaa.exe.".to_owned())??;
	progress.store(0, Ordering::Relaxed);
	let mut offset = 0;
	for step in chain {
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		let sums = bounded_body(client, &step.sums.browser_download_url, 64 * 1024, cancel).await?;
		let expected_patch = checksum(&sums, &step.patch.name)?;
		let expected_exe = checksum(&sums, &step.exe)?;
		download_at(client, &step.patch, directory, &expected_patch, cancel, progress, offset)
			.await?;
		offset += step.patch.size;
		let path = directory.to_owned();
		current = tokio::task::spawn_blocking(move || {
			install::apply_patch(&path, &current, &expected_exe)
		})
		.await
		.map_err(|_| "Could not apply a patch.".to_owned())??;
	}
	let path = directory.to_owned();
	tokio::task::spawn_blocking(move || install::stage_rebuilt(&path, &current))
		.await
		.map_err(|_| "Could not stage the update.".to_owned())?
}

async fn download_full(
	client: &wreq::Client,
	archive: &Asset,
	directory: &std::path::Path,
	expected: &[u8; 32],
	cancel: &AtomicBool,
	progress: &AtomicU64,
) -> Result<(), String> {
	download_at(client, archive, directory, expected, cancel, progress, 0).await
}

/// Downloads `archive` to the stage's `package.zip`; `progress` counts from `offset`.
async fn download_at(
	client: &wreq::Client,
	archive: &Asset,
	directory: &std::path::Path,
	expected: &[u8; 32],
	cancel: &AtomicBool,
	progress: &AtomicU64,
	offset: u64,
) -> Result<(), String> {
	use tokio::io::AsyncWriteExt;
	let response = response(client, &archive.browser_download_url).await?;
	if response
		.content_length()
		.is_some_and(|size| size != archive.size)
	{
		return Err("The package size does not match its release metadata.".into());
	}
	let mut file = tokio::fs::OpenOptions::new()
		.write(true)
		.create_new(true)
		.open(directory.join("package.zip"))
		.await
		.map_err(|_| "Could not create the update download.".to_owned())?;
	let mut hasher = Sha256::new();
	let mut received = 0_u64;
	let mut response_body = std::pin::pin!(response.bytes_stream());
	while let Some(chunk) = futures_util::StreamExt::next(&mut response_body)
		.await
		.transpose()
		.map_err(|_| "The update download was interrupted.".to_owned())?
	{
		if cancel.load(Ordering::Relaxed) {
			return Err("Update cancelled.".into());
		}
		received = received
			.checked_add(chunk.len() as u64)
			.ok_or("Update size overflow.")?;
		if received > archive.size || received > MAX_DOWNLOAD {
			return Err("The downloaded package exceeds its size limit.".into());
		}
		file.write_all(&chunk)
			.await
			.map_err(|_| "Could not write the update. Check available disk space.".to_owned())?;
		hasher.update(&chunk);
		progress.store(offset + received, Ordering::Relaxed);
	}
	if received != archive.size || hasher.finalize().as_slice() != expected.as_slice() {
		return Err("The update checksum or length did not match. Nothing was installed.".into());
	}
	file.sync_all()
		.await
		.map_err(|_| "Could not save the update package.".to_owned())?;
	drop(file);
	Ok(())
}

/// Offline checks used by the explicit demo debug path, never by release startup.
#[cfg(feature = "demo")]
pub fn debug_check() -> Result<(), String> {
	delta::debug_check()?;
	let stable = release_version("v1.2.3").ok_or("stable version")?;
	let nightly = release_version("v1.2.3-nightly.9.1").ok_or("nightly version")?;
	if nightly >= stable || release_version("v1.2.3/../../bad").is_some() {
		return Err("Version ordering or tag validation failed.".into());
	}
	for address in [
		"http://github.com/x",
		"https://github.com.evil.test/x",
		"https://user@github.com/x",
	] {
		if trusted_url(&url::Url::parse(address).map_err(|_| "URL parse")?) {
			return Err("Untrusted origin accepted.".into());
		}
	}
	let hash = "00".repeat(32);
	if checksum(format!("{hash}  ./package.zip\n").as_bytes(), "package.zip")? != [0; 32]
		|| checksum(
			format!("{hash}  ./package.zip\n{hash}  ./package.zip\n").as_bytes(),
			"package.zip",
		)
		.is_ok()
	{
		return Err("Checksum validation failed.".into());
	}
	let notes = release_notes(
		"## [1.0.0](https://x) (2026-09-28)\n\n### Features\n\n* **voice:** add preview by [@a](https://x) in [#457](https://x) ([f15eac0](https://x))\n",
	);
	if notes
		!= [(
			"Features".to_owned(),
			vec!["voice: add preview by @a in #457".to_owned()],
		)] {
		return Err(format!("Release notes parsed as {notes:?}."));
	}
	aaa_check()?;
	install::debug_check()
}

/// Serein Mods: aaa takes the newest published release of its own repository only, and
/// patches up to it only along an unbroken chain from the running version.
#[cfg(any(test, feature = "demo"))]
fn aaa_check() -> Result<(), String> {
	if AAA && cfg!(windows) && cfg!(target_arch = "x86_64") {
		let asset = |name: String, repo: &str, tag: &str| Asset {
			browser_download_url: format!("https://github.com/{repo}/releases/download/{tag}/{name}"),
			name,
			size: 10,
		};
		let release = |tag: &str, prerelease: bool, repo: &str| Release {
			tag_name: tag.into(),
			draft: false,
			prerelease,
			assets: vec![
				asset(format!("aaa-{tag}-Windows-X64.zip"), repo, tag),
				asset("SHA256SUMS.txt".into(), repo, tag),
			],
			published_at: None,
			body: None,
		};
		let current = semver::Version::new(1, 20261208, 1);
		let picked = select_release(
			vec![
				release("v1.20261208.2", false, AAA_REPO),
				release("v1.20261209.1", true, AAA_REPO),
			],
			false,
			&current,
		)?
		.ok_or("aaa: the newer release was not offered.")?;
		if picked.version != "1.20261208.2"
			|| picked
				.archive
				.as_ref()
				.is_none_or(|archive| archive.name != "aaa-v1.20261208.2-Windows-X64.zip")
		{
			return Err("aaa: the wrong release or package was picked.".into());
		}
		// Patch chains: each release carries a patch from the one before it.
		let patched = |tag: &str, from: &[&str], size: u64| {
			let mut release = release(tag, false, AAA_REPO);
			for from in from {
				let mut patch = asset(format!("aaa-{tag}-from-{from}.patch"), AAA_REPO, tag);
				patch.size = size;
				release.assets.push(patch);
			}
			release
		};
		let chain = |releases: Vec<Release>, current: &semver::Version| {
			select_release(releases, false, current).map(|package| {
				package.map_or_else(Vec::new, |package| {
					package
						.chain
						.into_iter()
						.map(|step| step.patch.name)
						.collect::<Vec<_>>()
				})
			})
		};
		// Two releases behind: both patches, oldest first; a patch from another version is
		// ignored.
		let two = || {
			vec![
				patched("v1.20261208.3", &["v1.20261208.2"], 3),
				patched("v1.20261208.2", &["v1.20261208.1", "v1.20261207.4"], 3),
			]
		};
		if chain(two(), &current)?
			!= [
				"aaa-v1.20261208.2-from-v1.20261208.1.patch",
				"aaa-v1.20261208.3-from-v1.20261208.2.patch",
			] {
			return Err("aaa: the patch chain is wrong.".into());
		}
		// One behind: only the last patch.
		if chain(two(), &semver::Version::new(1, 20261208, 2))?
			!= ["aaa-v1.20261208.3-from-v1.20261208.2.patch"]
		{
			return Err("aaa: the one-step chain is wrong.".into());
		}
		// A missing link, or patches as large as the full package: the full package.
		let broken = vec![
			patched("v1.20261208.3", &[], 3),
			patched("v1.20261208.2", &["v1.20261208.1"], 3),
		];
		let heavy = vec![
			patched("v1.20261208.3", &["v1.20261208.2"], 6),
			patched("v1.20261208.2", &["v1.20261208.1"], 6),
		];
		if !chain(broken, &current)?.is_empty() || !chain(heavy, &current)?.is_empty() {
			return Err("aaa: an unusable chain was used.".into());
		}
		// Going back: older releases newest first, with a reverse patch from the running one.
		let mut running = release("v1.2.12", false, AAA_REPO);
		running.assets.push(asset("pheme-v1.2.11-from-v1.2.12.patch".into(), AAA_REPO, "v1.2.12"));
		running.assets[2].size = 3;
		let older = older_releases(
			&[
				running,
				release("v1.2.11", false, AAA_REPO),
				release("v1.2.10", false, AAA_REPO),
				release("v1.20261209.6", false, AAA_REPO),
				release("v1.2.13", false, AAA_REPO),
			],
			&semver::Version::new(1, 2, 12),
		);
		let versions: Vec<_> = older.iter().map(|(version, ..)| version.as_str()).collect();
		if versions != ["1.2.11", "1.2.10"] {
			return Err(format!("aaa: wrong older releases {versions:?}."));
		}
		let back = &older[0].2;
		if back.chain.len() != 1
			|| back.chain[0].patch.name != "pheme-v1.2.11-from-v1.2.12.patch"
			|| back.chain[0].exe != "pheme-v1.2.11-Windows-X64.exe"
			|| !older[1].2.chain.is_empty()
		{
			return Err("aaa: going back does not use the reverse patch.".into());
		}
		if select_release(vec![release("v1.20261208.1", false, AAA_REPO)], false, &current)?
			.is_some()
		{
			return Err("aaa: the running version was offered again.".into());
		}
		if select_release(vec![release("v1.20261208.3", false, "someone/else")], false, &current)
			.is_ok()
		{
			return Err("aaa: a package from another repository was accepted.".into());
		}
	}
	Ok(())
}

#[cfg(test)]
mod aaa_tests {
	#[test]
	fn aaa_release_choice_and_patch_chains() {
		super::aaa_check().unwrap();
	}
}
