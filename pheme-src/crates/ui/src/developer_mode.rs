//! Serein Mods: Discord's Developer Mode. While it is off, menus leave out their "Copy … ID"
//! entries, as Discord does. Kept in `%LOCALAPPDATA%\Serein\serein-mods\developer-mode.txt`.
use std::sync::atomic::{AtomicU8, Ordering};

/// 0 = not read from disk yet, 1 = off, 2 = on.
static STATE: AtomicU8 = AtomicU8::new(0);

fn settings_file() -> Option<std::path::PathBuf> {
	let base = std::env::var_os("LOCALAPPDATA")
		.map(std::path::PathBuf::from)
		.or_else(|| {
			std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".local/share"))
		})?;
	Some(
		base.join(crate::mods::APP_FOLDER)
			.join("serein-mods")
			.join("developer-mode.txt"),
	)
}

/// Whether Developer Mode is on. Unit tests always see it on, so every menu entry stays
/// reachable there.
pub(crate) fn on() -> bool {
	if cfg!(test) {
		return true;
	}
	match STATE.load(Ordering::Relaxed) {
		0 => {
			let on = settings_file()
				.and_then(|path| std::fs::read_to_string(path).ok())
				.is_some_and(|text| text.trim() == "1");
			STATE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
			on
		}
		value => value == 2,
	}
}

/// Turns Developer Mode on or off and remembers it.
pub(crate) fn set(on: bool) {
	STATE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
	if cfg!(test) {
		return;
	}
	let Some(path) = settings_file() else {
		return;
	};
	if let Some(parent) = path.parent() {
		let _ = std::fs::create_dir_all(parent);
	}
	let _ = std::fs::write(path, if on { "1\n" } else { "0\n" });
}

/// The settings switch, on Settings › General under "Advanced".
pub(crate) fn switch(ui: &mut egui::Ui) {
	let mut value = on();
	crate::design::switch(
		ui,
		"Developer Mode",
		Some(
			"Shows Copy ID entries in menus for messages, people, channels, servers and roles, \
			 as in Discord.",
		),
		&mut value,
	);
	if value != on() {
		set(value);
	}
}
