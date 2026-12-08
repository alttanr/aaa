//! Serein Mods: Streamer Mode, like Discord's. One switch plus Discord's options, kept in
//! `%LOCALAPPDATA%\Serein\serein-mods\streamer-mode.txt`. The rest of the client asks the cheap
//! getters below ([`streamer_mode`], [`hide_personal_info`], …) instead of carrying state.
//!
//! The automatic switch watches for streaming software. The desktop app feeds it the running
//! programs: game detection's own scans when they run, otherwise a scan of its own every
//! [`SCAN_INTERVAL`] (see [`process_scan_due`]).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use egui::{Color32, Sense, vec2};

/// What masked text shows instead.
pub(crate) const HIDDEN: &str = "••••••••";

/// How often the running programs are checked while the automatic switch is on.
pub const SCAN_INTERVAL: Duration = Duration::from_secs(15);
/// A scan that never reported back no longer blocks the next one.
const SCAN_TIMEOUT: Duration = Duration::from_secs(60);

/// Executable names (lower case, without the folder) of OBS, Streamlabs and XSplit.
const STREAMING_APPS: [&str; 10] = [
	"obs64.exe",
	"obs32.exe",
	"obs.exe",
	"obs",
	"streamlabs obs.exe",
	"streamlabs desktop.exe",
	"streamlabs obs",
	"xsplit.core.exe",
	"xsplitbroadcaster.exe",
	"xsplit broadcaster.exe",
];

/// Discord's Streamer Mode purple.
const PURPLE: Color32 = Color32::from_rgb(0x59, 0x36, 0x95);
const PURPLE_HOVER: Color32 = Color32::from_rgb(0x6a, 0x45, 0xa8);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Settings {
	/// Turned on by the user (saved); the automatic switch is kept apart in `Runtime::auto_on`.
	enabled: bool,
	auto: bool,
	hide_personal: bool,
	hide_invites: bool,
	disable_sounds: bool,
	disable_notifications: bool,
}

impl Default for Settings {
	fn default() -> Self {
		Self {
			enabled: false,
			auto: false,
			hide_personal: true,
			hide_invites: true,
			disable_sounds: true,
			disable_notifications: true,
		}
	}
}

#[derive(Default)]
struct Runtime {
	settings: Settings,
	/// Read from disk; only then are changes written back (never in the offline preview).
	loaded: bool,
	/// Turned on by the automatic switch for this run; never saved, so a closed OBS cannot
	/// leave Streamer Mode on after a restart.
	auto_on: bool,
	/// Whether streaming software ran at the last scan; `None` until the first scan with the
	/// automatic switch on. Only a change starts or stops Streamer Mode, so turning it off by
	/// hand while OBS runs sticks until OBS starts again.
	streaming_app: Option<bool>,
	observed_at: Option<Instant>,
	scan_started: Option<Instant>,
	toast: Option<&'static str>,
}

static RUNTIME: LazyLock<Mutex<Runtime>> = LazyLock::new(Default::default);

static ACTIVE: AtomicBool = AtomicBool::new(false);
static HIDE_PERSONAL: AtomicBool = AtomicBool::new(false);
static HIDE_INVITES: AtomicBool = AtomicBool::new(false);
static NO_SOUNDS: AtomicBool = AtomicBool::new(false);
static NO_NOTIFICATIONS: AtomicBool = AtomicBool::new(false);

fn runtime() -> MutexGuard<'static, Runtime> {
	RUNTIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn publish(runtime: &Runtime) {
	let settings = runtime.settings;
	let active = settings.enabled || runtime.auto_on;
	ACTIVE.store(active, Relaxed);
	HIDE_PERSONAL.store(active && settings.hide_personal, Relaxed);
	HIDE_INVITES.store(active && settings.hide_invites, Relaxed);
	NO_SOUNDS.store(active && settings.disable_sounds, Relaxed);
	NO_NOTIFICATIONS.store(active && settings.disable_notifications, Relaxed);
}

// ---- Getters for the rest of the client ---------------------------------------------------------

/// Whether Streamer Mode is on, by hand or by the automatic switch.
pub fn streamer_mode() -> bool {
	ACTIVE.load(Relaxed)
}

/// Streamer Mode is on and hides email, phone, your username, connections and user notes.
pub fn hide_personal_info() -> bool {
	HIDE_PERSONAL.load(Relaxed)
}

/// Streamer Mode is on and hides invite codes.
pub fn hide_invite_links() -> bool {
	HIDE_INVITES.load(Relaxed)
}

/// Streamer Mode is on and mutes Serein's sounds.
pub fn sounds_disabled() -> bool {
	NO_SOUNDS.load(Relaxed)
}

/// Streamer Mode is on and suppresses desktop notifications.
pub fn notifications_disabled() -> bool {
	NO_NOTIFICATIONS.load(Relaxed)
}

/// `text`, or dots while personal information is hidden. Empty text stays empty.
pub(crate) fn personal(text: &str) -> String {
	if hide_personal_info() && !text.is_empty() {
		HIDDEN.to_owned()
	} else {
		text.to_owned()
	}
}

/// An invite code or link, with the code replaced by dots while invite links are hidden:
/// `https://discord.gg/abc` shows as `https://discord.gg/••••••••`.
pub(crate) fn invite(text: &str) -> String {
	if !hide_invite_links() || text.is_empty() {
		return text.to_owned();
	}
	match text.rfind('/') {
		Some(slash) => format!("{}{}", &text[..=slash], HIDDEN),
		None => HIDDEN.to_owned(),
	}
}

/// Turns Streamer Mode on or off by hand. Off also cancels the automatic switch until the
/// streaming software starts again.
pub fn set_enabled(on: bool) {
	let mut runtime = runtime();
	runtime.settings.enabled = on;
	if !on {
		runtime.auto_on = false;
	}
	if runtime.loaded {
		save(&runtime.settings);
	}
	publish(&runtime);
}

// ---- Automatic switch ---------------------------------------------------------------------------

fn is_streaming_app(path: &str) -> bool {
	let file = path
		.rsplit(['\\', '/'])
		.next()
		.unwrap_or(path)
		.trim()
		.to_ascii_lowercase();
	STREAMING_APPS.contains(&file.as_str())
}

/// Whether the desktop app should list the running programs now. True at most once per
/// [`SCAN_INTERVAL`] while the automatic switch is on and nothing else reported a scan; the
/// caller must then call [`observe_processes`] or [`scan_failed`].
pub fn process_scan_due() -> bool {
	let mut runtime = runtime();
	if !runtime.settings.auto {
		return false;
	}
	let now = Instant::now();
	if runtime
		.scan_started
		.is_some_and(|at| now.duration_since(at) < SCAN_TIMEOUT)
		|| runtime
			.observed_at
			.is_some_and(|at| now.duration_since(at) < SCAN_INTERVAL)
	{
		return false;
	}
	runtime.scan_started = Some(now);
	true
}

/// Running executable paths from any scan (game detection's or Streamer Mode's own).
pub fn observe_processes(paths: &[String]) {
	let running = paths.iter().any(|path| is_streaming_app(path));
	let mut runtime = runtime();
	runtime.scan_started = None;
	runtime.observed_at = Some(Instant::now());
	if !runtime.settings.auto {
		runtime.streaming_app = None;
		return;
	}
	let previous = runtime.streaming_app.replace(running);
	if previous == Some(running) {
		return;
	}
	if running {
		if !runtime.settings.enabled && !runtime.auto_on {
			runtime.toast = Some("Streamer Mode enabled: streaming software is running");
		}
		runtime.auto_on = true;
	} else if runtime.auto_on {
		runtime.auto_on = false;
		if !runtime.settings.enabled {
			runtime.toast = Some("Streamer Mode disabled: streaming software closed");
		}
	}
	publish(&runtime);
}

/// The running programs could not be listed; try again after [`SCAN_INTERVAL`].
pub fn scan_failed() {
	let mut runtime = runtime();
	runtime.scan_started = None;
	runtime.observed_at = Some(Instant::now());
}

// ---- Persistence --------------------------------------------------------------------------------

fn settings_file() -> Option<std::path::PathBuf> {
	let base = std::env::var_os("LOCALAPPDATA")
		.map(std::path::PathBuf::from)
		.or_else(|| {
			std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".local/share"))
		})?;
	Some(
		base.join(crate::mods::APP_FOLDER)
			.join("serein-mods")
			.join("streamer-mode.txt"),
	)
}

/// `key=1` or `key=0` per line; unknown or missing keys keep their defaults.
fn load() -> Settings {
	let mut settings = Settings::default();
	let Some(text) = settings_file().and_then(|path| std::fs::read_to_string(path).ok()) else {
		return settings;
	};
	for line in text.lines().take(64) {
		let Some((key, value)) = line.split_once('=') else {
			continue;
		};
		let on = value.trim() == "1";
		match key.trim() {
			"enabled" => settings.enabled = on,
			"auto" => settings.auto = on,
			"hide_personal" => settings.hide_personal = on,
			"hide_invites" => settings.hide_invites = on,
			"disable_sounds" => settings.disable_sounds = on,
			"disable_notifications" => settings.disable_notifications = on,
			_ => {}
		}
	}
	settings
}

fn save(settings: &Settings) {
	let Some(path) = settings_file() else {
		return;
	};
	let text = format!(
		"enabled={}\nauto={}\nhide_personal={}\nhide_invites={}\ndisable_sounds={}\ndisable_notifications={}\n",
		u8::from(settings.enabled),
		u8::from(settings.auto),
		u8::from(settings.hide_personal),
		u8::from(settings.hide_invites),
		u8::from(settings.disable_sounds),
		u8::from(settings.disable_notifications),
	);
	if let Some(parent) = path.parent() {
		let _ = std::fs::create_dir_all(parent);
	}
	let _ = std::fs::write(path, text);
}

// ---- UI -----------------------------------------------------------------------------------------

/// Per-frame hook from `mods::frame`: loads the saved settings once signed in (never in the
/// offline preview or unit tests), reports the automatic switch and keeps frames coming for
/// its scans.
pub(crate) fn frame(
	ctx: &egui::Context,
	state: &client_core::State,
	toasts: &mut crate::toasts::Toasts,
) {
	let mut runtime = runtime();
	// Unit tests keep the defaults: a saved Streamer Mode must not change what they see.
	if !runtime.loaded && !state.demo && !cfg!(test) {
		runtime.settings = load();
		runtime.loaded = true;
		publish(&runtime);
	}
	if let Some(text) = runtime.toast.take() {
		toasts.push(crate::design::Level::Info, text);
	}
	if runtime.settings.auto {
		ctx.request_repaint_after(SCAN_INTERVAL);
	}
}

/// Discord's indicator, sized for the title bar: a purple "Streamer Mode" pill that turns
/// Streamer Mode off when clicked. Left out when the bar has no room for it.
pub(crate) fn title_bar_pill(ui: &mut egui::Ui) {
	if !streamer_mode() {
		return;
	}
	let font = egui::FontId::new(11.0, crate::design::semibold_family(ui.ctx()));
	let galley = ui
		.painter()
		.layout_no_wrap("Streamer Mode".to_owned(), font, Color32::WHITE);
	let pad = vec2(8.0, 3.0);
	let size = galley.size() + pad * 2.0;
	if ui.available_width() < size.x + 8.0 {
		return;
	}
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
	let fill = if response.hovered() {
		PURPLE_HOVER
	} else {
		PURPLE
	};
	ui.painter().rect_filled(rect, 255, fill);
	ui.painter().galley(rect.min + pad, galley, Color32::WHITE);
	if response
		.on_hover_cursor(egui::CursorIcon::PointingHand)
		.on_hover_text("Streamer Mode is enabled. Click to disable it.")
		.clicked()
	{
		set_enabled(false);
	}
}

/// The same indicator as a thin bar at the top, for windows using the system title bar.
pub(crate) fn banner(ui: &mut egui::Ui) {
	if !streamer_mode() {
		return;
	}
	egui::Panel::top("serein-mods-streamer-mode")
		.exact_size(24.0)
		.show_separator_line(false)
		.frame(
			egui::Frame::new()
				.fill(PURPLE)
				.inner_margin(egui::Margin::symmetric(10, 0)),
		)
		.show(ui, |ui| {
			ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
				ui.label(
					egui::RichText::new("Streamer Mode is enabled")
						.size(12.0)
						.color(Color32::WHITE),
				);
				ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
					if ui.small_button("Disable").clicked() {
						set_enabled(false);
					}
				});
			});
		});
}

/// The Streamer Mode section of the Serein Mods window.
pub(crate) fn settings_ui(ui: &mut egui::Ui) {
	let muted = crate::design::palette(ui).muted;
	let note = |ui: &mut egui::Ui, text: &str| {
		ui.label(egui::RichText::new(text).size(11.0).color(muted));
	};
	let mut runtime = runtime();
	let before = runtime.settings;
	let mut settings = before;
	let was_active = before.enabled || runtime.auto_on;
	let mut active = was_active;
	ui.strong("Streamer Mode");
	ui.checkbox(&mut active, "Enable Streamer Mode");
	note(
		ui,
		"Hides personal information and invite links while you stream. The purple pill in the \
		 title bar shows it is on; click it to turn it off.",
	);
	ui.checkbox(&mut settings.auto, "Automatically enable/disable");
	note(
		ui,
		"Turns Streamer Mode on while OBS, Streamlabs or XSplit is running and off when it closes.",
	);
	if before.auto && settings.auto {
		note(
			ui,
			match runtime.streaming_app {
				Some(true) => "Streaming software is running.",
				Some(false) => "No streaming software is running.",
				None => "Checking running programs…",
			},
		);
	}
	ui.checkbox(&mut settings.hide_personal, "Hide Personal Information");
	note(
		ui,
		"Hides your username and connections on your own profile, in the account menu and the \
		 account switcher, and hides user notes.",
	);
	ui.checkbox(&mut settings.hide_invites, "Hide Invite Links");
	note(
		ui,
		"Hides invite codes in the invite dialog and the server's invite list. Copying still works.",
	);
	ui.checkbox(&mut settings.disable_sounds, "Disable Sounds");
	note(ui, "Mutes Serein's sound effects: messages, calls and voice cues.");
	ui.checkbox(&mut settings.disable_notifications, "Disable Notifications");
	note(ui, "Shows no desktop notifications.");
	if active != was_active {
		settings.enabled = active;
		if !active {
			runtime.auto_on = false;
		}
	}
	if settings.auto != before.auto {
		// A fresh scan decides; turning the switch off also ends what it turned on.
		runtime.streaming_app = None;
		runtime.observed_at = None;
		if !settings.auto {
			runtime.auto_on = false;
		}
	}
	if settings != before || active != was_active {
		runtime.settings = settings;
		if runtime.loaded {
			save(&settings);
		}
		publish(&runtime);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn streaming_apps_match_by_file_name_on_every_platform() {
		for path in [
			r"C:\Program Files\obs-studio\bin\64bit\obs64.exe",
			"obs64.exe",
			r"C:\Program Files\Streamlabs OBS\Streamlabs OBS.exe",
			r"C:\Program Files\XSplit\XSplit.Core.exe",
			"/usr/bin/obs",
			"/Applications/OBS.app/Contents/MacOS/OBS",
		] {
			assert!(is_streaming_app(path), "{path}");
		}
		for path in [r"C:\Windows\notepad.exe", "/usr/bin/obsidian", "jobs.exe", ""] {
			assert!(!is_streaming_app(path), "{path}");
		}
	}
}
