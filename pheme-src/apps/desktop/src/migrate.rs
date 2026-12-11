//! Pheme: the move to Discord Phoenix with Sunbird.
//!
//! Pheme is no longer developed. Its last release offers, at every launch until it is done, to
//! install Discord Phoenix (Discord's own native client) and then Sunbird (the plugin platform for
//! it, <https://sunbird.tools/>). Nothing is downloaded until the owner clicks "Switch now".
//!
//! Both downloads are pinned to the exact files Sunbird itself publishes and are checked by size
//! and SHA-256 before anything runs:
//! - the Phoenix setup from the mirror sunbird.tools links to (its site pins the same checksum in
//!   `sunbird-tools/site`, `src/lib/discord.ts`);
//! - the Sunbird launcher from its GitHub release. It installs itself to `%LOCALAPPDATA%\Sunbird`
//!   and updates itself from then on.
//!
//! The downloads are deleted once used. Nothing of Pheme's is kept either: once Pheme has closed,
//! a hidden helper deletes its data folder (settings, cache, logs), its saved logins in Windows
//! Credential Manager, its Windows startup entry, `pheme.exe` itself with the update leftovers and
//! webview data beside it, its clipboard temp files and shortcuts to it. Pheme hands `discord://`
//! links back to whatever opened them before, then closes. Every location comes from the PC it runs
//! on (known folders, environment, the running program's own path).
use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
	path::{Path, PathBuf},
	sync::{
		Arc, Mutex,
		atomic::{AtomicBool, AtomicU64, Ordering},
	},
	time::Duration,
};

struct Download {
	name: &'static str,
	url: &'static str,
	file: &'static str,
	size: u64,
	sha256: &'static str,
}

const PHOENIX: Download = Download {
	name: "Discord Phoenix",
	url: "https://dl.redeem.saarland/desktop/gd033504/windows-x64-setup.exe",
	file: "windows-x64-setup.exe",
	size: 273_799_449,
	sha256: "99ad256dff7a22e513b7c015e840338e3dae870741c6db2848259089462528f8",
};
const SUNBIRD: Download = Download {
	name: "Sunbird",
	url: "https://github.com/sunbird-tools/sunbird/releases/download/v0.8.1/sunbird-windows-x86_64.exe",
	file: "sunbird-windows-x86_64.exe",
	size: 632_320,
	sha256: "ca852811239398ff91bdd02105076edb3be3719849128ece50d85845be4653e7",
};

#[derive(Clone)]
enum Stage {
	Offer,
	Downloading(&'static str),
	Installing,
	StartingSunbird,
	Done,
	Failed(String),
}

pub struct Migration {
	/// Off once the owner chose "Later" (until the next launch) or the move is finished.
	open: bool,
	stage: Arc<Mutex<Stage>>,
	received: Arc<AtomicU64>,
	total: Arc<AtomicU64>,
	cancel: Arc<AtomicBool>,
	running: bool,
}

/// Everything Pheme keeps, deleted after the move: the data folder (local store, mod settings,
/// avatars, logs, the plain-file login fallback) and the speaking-colour folder.
fn pheme_data() -> Option<[PathBuf; 2]> {
	let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
	Some([root.join("aaa"), root.join("pheme")])
}
/// Downloads go outside Pheme's data folder, which is deleted while Sunbird may still be running.
fn work_dir() -> PathBuf {
	std::env::temp_dir().join("pheme-move-to-sunbird")
}
fn installed_sunbird() -> Option<PathBuf> {
	let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
		.join("Sunbird")
		.join("sunbird.exe");
	path.is_file().then_some(path)
}

impl Migration {
	pub fn new(enabled: bool) -> Self {
		// Pheme's own data is gone after a move, so an installed Sunbird is what says it happened.
		let moved = installed_sunbird().is_some();
		// Leftovers of a move that was interrupted (or whose cleanup could not run) go now.
		if enabled {
			let _ = std::fs::remove_dir_all(work_dir());
		}
		Self {
			open: enabled && cfg!(all(windows, target_arch = "x86_64")),
			stage: Arc::new(Mutex::new(if moved { Stage::Done } else { Stage::Offer })),
			received: Arc::default(),
			total: Arc::default(),
			cancel: Arc::default(),
			running: false,
		}
	}

	fn stage(&self) -> Stage {
		self.stage.lock().map(|stage| stage.clone()).unwrap_or(Stage::Offer)
	}

	fn start(&mut self, runtime: &tokio::runtime::Runtime, ctx: &egui::Context) {
		self.cancel.store(false, Ordering::Relaxed);
		self.running = true;
		let stage = self.stage.clone();
		let received = self.received.clone();
		let total = self.total.clone();
		let cancel = self.cancel.clone();
		let ctx = ctx.clone();
		runtime.spawn(async move {
			let result = run(&stage, &received, &total, &cancel, &ctx).await;
			let next = match result {
				Ok(()) => Stage::Done,
				Err(error) => {
					let _ = std::fs::remove_dir_all(work_dir());
					Stage::Failed(error)
				}
			};
			if let Ok(mut stage) = stage.lock() {
				*stage = next;
			}
			ctx.request_repaint();
		});
	}

	/// Draws the move dialog. Returns `true` once Sunbird has started, so Pheme can close.
	pub fn ui(&mut self, ctx: &egui::Context, runtime: &tokio::runtime::Runtime) -> bool {
		if !self.open {
			return false;
		}
		let stage = self.stage();
		if matches!(stage, Stage::Done) && !self.running {
			// Moved on an earlier launch: offer to open Sunbird instead.
			return self.moved_ui(ctx);
		}
		let busy = matches!(
			stage,
			Stage::Downloading(_) | Stage::Installing | Stage::StartingSunbird
		);
		let mut start = false;
		let mut later = false;
		let response = ui::dialog::Dialog::new("pheme-move-to-sunbird", "Pheme is moving to Sunbird")
			.width(480.0)
			.show(ctx, |d| {
				d.content(|ui| {
					match &stage {
						Stage::Offer | Stage::Failed(_) => {
							ui.label(
								"Pheme won't get any more updates. Switch now installs Discord \
								 Phoenix, Discord's own new native app, and then Sunbird, which adds \
								 plugins and themes to it the way Pheme did.",
							);
							ui::dialog::hint(
								ui,
								"About 270 MB is downloaded. Once Pheme closes, it removes itself: the \
								 program, settings, cache, saved logins and shortcuts. You sign in again in \
								 the new app.",
							);
							if let Stage::Failed(error) = &stage {
								ui::dialog::notice(ui, ui::dialog::Level::Error, error);
							}
						}
						Stage::Downloading(name) => {
							let got = self.received.load(Ordering::Relaxed);
							let total = self.total.load(Ordering::Relaxed).max(1);
							ui.label(format!(
								"Downloading {name}… {} of {} MB",
								got / 1_000_000,
								total / 1_000_000
							));
							ui.add(egui::ProgressBar::new(got as f32 / total as f32));
							ctx.request_repaint_after(Duration::from_millis(200));
						}
						Stage::Installing => {
							ui.label(
								"Installing Discord Phoenix. Follow its window; Sunbird starts \
								 when it finishes.",
							);
							ui.spinner();
						}
						Stage::StartingSunbird | Stage::Done => {
							ui.label("Starting Sunbird. Pheme closes in a moment.");
							ui.spinner();
						}
					}
				});
				d.footer(|ui| match &stage {
					Stage::Offer | Stage::Failed(_) => {
						let label = if matches!(stage, Stage::Failed(_)) {
							"Try again"
						} else {
							"Switch now"
						};
						start = ui::dialog::action(ui, label, ui::dialog::Action::Primary).clicked();
						later = ui::dialog::action(ui, "Later", ui::dialog::Action::Neutral).clicked();
					}
					Stage::Downloading(_) => {
						if ui::dialog::action(ui, "Cancel", ui::dialog::Action::Neutral).clicked() {
							self.cancel.store(true, Ordering::Relaxed);
						}
					}
					_ => {}
				});
			});
		if start {
			self.start(runtime, ctx);
		}
		if later || (response.close && !busy) {
			self.open = false;
		}
		if self.running && matches!(stage, Stage::Done) {
			self.running = false;
			self.open = false;
			return true;
		}
		if self.running && matches!(stage, Stage::Failed(_)) {
			self.running = false;
		}
		false
	}

	fn moved_ui(&mut self, ctx: &egui::Context) -> bool {
		let mut open = false;
		let mut stay = false;
		let response = ui::dialog::Dialog::new("pheme-moved-to-sunbird", "You've moved to Sunbird")
			.width(440.0)
			.show(ctx, |d| {
				d.content(|ui| {
					ui.label(
						"Pheme no longer gets updates. Discord Phoenix with Sunbird is where things \
						 continue.",
					);
				});
				d.footer(|ui| {
					if installed_sunbird().is_some() {
						open = ui::dialog::action(ui, "Open Sunbird", ui::dialog::Action::Primary)
							.clicked();
					}
					stay = ui::dialog::action(ui, "Keep using Pheme", ui::dialog::Action::Neutral)
						.clicked();
				});
			});
		if stay || response.close {
			self.open = false;
		}
		if open && let Some(sunbird) = installed_sunbird() {
			self.open = false;
			return std::process::Command::new(sunbird).spawn().is_ok();
		}
		false
	}
}

async fn run(
	stage: &Mutex<Stage>,
	received: &AtomicU64,
	total: &AtomicU64,
	cancel: &AtomicBool,
	ctx: &egui::Context,
) -> Result<(), String> {
	let set = |next: Stage| {
		if let Ok(mut stage) = stage.lock() {
			*stage = next;
		}
		ctx.request_repaint();
	};
	let dir = work_dir();
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).map_err(|_| "Could not create the download folder.".to_owned())?;
	let client = client()?;
	let mut paths = Vec::new();
	for download in [&PHOENIX, &SUNBIRD] {
		set(Stage::Downloading(download.name));
		received.store(0, Ordering::Relaxed);
		total.store(download.size, Ordering::Relaxed);
		let path = dir.join(download.file);
		fetch(&client, download, &path, received, cancel).await?;
		paths.push(path);
	}
	set(Stage::Installing);
	let setup = paths[0].clone();
	tokio::task::spawn_blocking(move || install(&setup))
		.await
		.map_err(|_| "The Discord Phoenix installer stopped unexpectedly.".to_owned())??;
	let _ = std::fs::remove_file(&paths[0]);
	set(Stage::StartingSunbird);
	start_sunbird(&paths[1], &dir)
}

fn client() -> Result<wreq::Client, String> {
	wreq::Client::builder()
		.https_only(true)
		.user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) pheme-migrate")
		.connect_timeout(Duration::from_secs(15))
		.read_timeout(Duration::from_secs(60))
		.timeout(Duration::from_secs(2 * 60 * 60))
		.redirect(wreq::redirect::Policy::custom(|attempt| {
			if attempt.previous.len() < 5
				&& url::Url::parse(&attempt.uri.to_string()).is_ok_and(|url| trusted(&url))
			{
				attempt.follow()
			} else {
				attempt.error("Untrusted download redirect")
			}
		}))
		.build()
		.map_err(|_| "Could not start a secure download.".into())
}

fn trusted(url: &url::Url) -> bool {
	url.scheme() == "https"
		&& url.port_or_known_default() == Some(443)
		&& matches!(
			url.host_str(),
			Some(
				"dl.redeem.saarland"
					| "github.com"
					| "release-assets.githubusercontent.com"
					| "objects.githubusercontent.com"
			)
		)
}

async fn fetch(
	client: &wreq::Client,
	download: &Download,
	path: &Path,
	received: &AtomicU64,
	cancel: &AtomicBool,
) -> Result<(), String> {
	use tokio::io::AsyncWriteExt;
	let failed = || format!("Could not download {}. Check your connection and try again.", download.name);
	let response = client.get(download.url).send().await.map_err(|_| failed())?;
	if response.status().as_u16() != 200 {
		return Err(failed());
	}
	if response.content_length().is_some_and(|size| size != download.size) {
		return Err(format!("The {} download has the wrong size. Nothing was installed.", download.name));
	}
	let mut file = tokio::fs::OpenOptions::new()
		.write(true)
		.create_new(true)
		.open(path)
		.await
		.map_err(|_| "Could not save the download.".to_owned())?;
	let mut hasher = Sha256::new();
	let mut got = 0_u64;
	let mut body = std::pin::pin!(response.bytes_stream());
	while let Some(chunk) = futures_util::StreamExt::next(&mut body)
		.await
		.transpose()
		.map_err(|_| failed())?
	{
		if cancel.load(Ordering::Relaxed) {
			return Err("Cancelled. Nothing was installed.".into());
		}
		got += chunk.len() as u64;
		if got > download.size {
			return Err(format!("The {} download is too large. Nothing was installed.", download.name));
		}
		file.write_all(&chunk)
			.await
			.map_err(|_| "Could not save the download. Check available disk space.".to_owned())?;
		hasher.update(&chunk);
		received.store(got, Ordering::Relaxed);
	}
	file.sync_all().await.map_err(|_| "Could not save the download.".to_owned())?;
	drop(file);
	let digest = hasher.finalize();
	let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
	if got != download.size || hex != download.sha256 {
		return Err(format!(
			"The {} download did not match its checksum. Nothing was installed.",
			download.name
		));
	}
	Ok(())
}

/// Runs the Phoenix setup and waits for it to finish. An installer that needs administrator
/// rights is started through Windows' own elevation prompt instead.
fn install(setup: &Path) -> Result<(), String> {
	const ELEVATION_REQUIRED: i32 = 740;
	let status = match std::process::Command::new(setup).status() {
		Ok(status) => status,
		Err(error) if error.raw_os_error() == Some(ELEVATION_REQUIRED) => {
			let quoted = setup.display().to_string().replace('\'', "''");
			std::process::Command::new("powershell.exe")
				.args([
					"-NoProfile",
					"-WindowStyle",
					"Hidden",
					"-Command",
					&format!("$p = Start-Process -FilePath '{quoted}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode"),
				])
				.status()
				.map_err(|_| "Could not start the Discord Phoenix installer.".to_owned())?
		}
		Err(_) => return Err("Could not start the Discord Phoenix installer.".into()),
	};
	// The setup's exit codes are not documented, so any finish moves on: if Phoenix is missing,
	// Sunbird says so itself.
	let _ = status;
	Ok(())
}

/// The Credential Manager entries Pheme's logins are saved under all end with this
/// (`discord-session.cz.viceverse.serein.aaa`, one more per remembered account).
const LOGIN_SERVICE: &str = ".cz.viceverse.serein.aaa";
/// Pheme's value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
const STARTUP_VALUE: &str = "aaa";

fn quote(path: &Path) -> String {
	format!("'{}'", path.display().to_string().replace('\'', "''"))
}

/// The hidden helper: starts Sunbird; once Pheme (`pheme`, its process id) has exited, deletes
/// every trace of it: its data folders, the program (`exe`) with the update leftovers and webview
/// data beside it, its clipboard temp files, shortcuts to it, its saved logins and its startup
/// entry. Once Sunbird's launcher has exited, it deletes the downloads. Anything still in use is
/// retried for a minute.
fn helper_script(launcher: &Path, work: &Path, pheme: u32, data: &[PathBuf], exe: &Path) -> String {
	let remove = |path: &Path| {
		let path = quote(path);
		format!(
			"for ($i = 0; $i -lt 30 -and (Test-Path -LiteralPath {path}); $i++) {{ \
			 Remove-Item -LiteralPath {path} -Recurse -Force -ErrorAction SilentlyContinue; \
			 if (Test-Path -LiteralPath {path}) {{ Start-Sleep -Seconds 2 }} }}; "
		)
	};
	let mut script = format!(
		"$ErrorActionPreference = 'SilentlyContinue'; \
		 $sunbird = Start-Process -FilePath {} -PassThru; \
		 Wait-Process -Id {pheme}; Start-Sleep -Seconds 1; ",
		quote(launcher)
	);
	for path in data {
		script.push_str(&remove(path));
	}
	// The program and what sits beside it: the update lock and stage folders, and webview data.
	script.push_str(&remove(exe));
	let mut webview = exe.as_os_str().to_owned();
	webview.push(".WebView2");
	script.push_str(&remove(Path::new(&webview)));
	if let Some(folder) = exe.parent() {
		script.push_str(&remove(&folder.join(".serein-update.lock")));
		script.push_str(&format!(
			"Get-ChildItem -LiteralPath {} -Directory -Force -Filter '.serein-update-*' | \
			 Remove-Item -Recurse -Force; ",
			quote(folder)
		));
	}
	script.push_str(
		"Get-ChildItem -LiteralPath ([IO.Path]::GetTempPath()) -Force -Filter 'serein-clipboard-*' | \
		 Remove-Item -Recurse -Force; ",
	);
	// Shortcuts anyone made to the program: desktop, Start menu and taskbar pins.
	script.push_str(&format!(
		"$exe = {}; $shell = New-Object -ComObject WScript.Shell; \
		 $pins = Join-Path $env:APPDATA 'Microsoft\\Internet Explorer\\Quick Launch'; \
		 @(@([Environment]::GetFolderPath('Desktop'), $false), \
		 @([Environment]::GetFolderPath('CommonDesktopDirectory'), $false), \
		 @([Environment]::GetFolderPath('StartMenu'), $true), \
		 @([Environment]::GetFolderPath('CommonStartMenu'), $true), @($pins, $true)) | ForEach-Object {{ \
		 if ($_[0] -and (Test-Path -LiteralPath $_[0])) {{ \
		 Get-ChildItem -LiteralPath $_[0] -Filter '*.lnk' -File -Recurse:$_[1] | ForEach-Object {{ \
		 if ($shell.CreateShortcut($_.FullName).TargetPath -eq $exe) {{ \
		 Remove-Item -LiteralPath $_.FullName -Force }} }} }} }}; ",
		quote(exe)
	));
	script.push_str(&format!(
		"cmdkey /list | ForEach-Object {{ if ($_ -match 'target=(\\S+{})\\s*$') {{ \
		 cmdkey /delete:$($Matches[1]) | Out-Null }} }}; \
		 Remove-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' \
		 -Name '{STARTUP_VALUE}'; \
		 if ($sunbird) {{ $sunbird.WaitForExit() }}; ",
		LOGIN_SERVICE.replace('.', "\\.")
	));
	script.push_str(&remove(work));
	script
}

/// Starts the downloaded Sunbird launcher, which installs itself and opens Discord with Sunbird,
/// through the hidden helper that cleans up after Pheme closes.
fn start_sunbird(launcher: &Path, dir: &Path) -> Result<(), String> {
	#[cfg(windows)]
	use std::os::windows::process::CommandExt;
	const CREATE_NO_WINDOW: u32 = 0x0800_0000;
	// `discord://` links go back to whatever opened them before Pheme, if Pheme had them.
	if platform::url_protocol::load() == Some(true) {
		let _ = platform::url_protocol::save(false);
	}
	let data = pheme_data().map(Vec::from).unwrap_or_default();
	let exe = std::env::current_exe()
		.map_err(|_| "Could not find pheme.exe to remove it afterwards.".to_owned())?;
	let script = helper_script(launcher, dir, std::process::id(), &data, &exe);
	let mut command = std::process::Command::new("powershell.exe");
	command.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script]);
	#[cfg(windows)]
	command.creation_flags(CREATE_NO_WINDOW);
	command
		.spawn()
		.map(|_| ())
		.map_err(|_| "Discord Phoenix is installed, but Sunbird could not be started.".into())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn downloads_are_pinned_to_trusted_hosts() {
		for download in [&PHOENIX, &SUNBIRD] {
			let url = url::Url::parse(download.url).expect("valid url");
			assert!(trusted(&url), "{} is not on a trusted host", download.url);
			assert_eq!(download.sha256.len(), 64);
			assert!(download.sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
		}
		assert!(!trusted(&url::Url::parse("https://example.com/setup.exe").unwrap()));
		assert!(!trusted(&url::Url::parse("http://github.com/x").unwrap()));
	}

	#[test]
	fn the_helper_cleans_up_only_phemes_things() {
		let script = helper_script(
			Path::new(r"C:\Temp\pheme-move-to-sunbird\sunbird-windows-x86_64.exe"),
			Path::new(r"C:\Temp\pheme-move-to-sunbird"),
			4242,
			&[PathBuf::from(r"C:\Users\O'Neil\AppData\Local\aaa")],
			Path::new(r"D:\Apps\pheme.exe"),
		);
		assert!(script.contains(r"-LiteralPath 'D:\Apps\pheme.exe'"));
		assert!(script.contains(r"'D:\Apps\pheme.exe.WebView2'"));
		assert!(script.contains(r"'D:\Apps\.serein-update.lock'"));
		assert!(script.contains("'.serein-update-*'"));
		assert!(script.contains("'serein-clipboard-*'"));
		assert!(script.contains(r"$exe = 'D:\Apps\pheme.exe'"));
		assert!(script.contains("Wait-Process -Id 4242"));
		// Quotes in a path are doubled, so the path cannot end the PowerShell string early.
		assert!(script.contains(r"-LiteralPath 'C:\Users\O''Neil\AppData\Local\aaa'"));
		assert!(script.contains(r"target=(\S+\.cz\.viceverse\.serein\.aaa)\s*$"));
		assert!(script.contains("-Name 'aaa'"));
		// Pheme's data goes once Pheme has exited, the downloads once Sunbird's launcher has.
		let pheme_gone = script.find("Wait-Process").unwrap();
		let data = script.find(r"Local\aaa").unwrap();
		let sunbird_gone = script.find("WaitForExit").unwrap();
		let downloads = script.rfind(r"'C:\Temp\pheme-move-to-sunbird'").unwrap();
		assert!(pheme_gone < data && data < sunbird_gone && sunbird_gone < downloads);
	}

	/// Writes the helper for a made-up install to `PHEME_HELPER_OUT`, for a dry run by hand.
	#[test]
	#[ignore = "writes a script for a manual dry run"]
	fn write_helper_for_a_dry_run() {
		let root = PathBuf::from(std::env::var_os("PHEME_HELPER_ROOT").expect("root"));
		let script = helper_script(
			&root.join("work").join("launcher.cmd"),
			&root.join("work"),
			std::process::id(),
			&[root.join("data")],
			&root.join("app").join("pheme.exe"),
		);
		std::fs::write(std::env::var_os("PHEME_HELPER_OUT").expect("out"), script).unwrap();
	}
}
