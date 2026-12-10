//! Serein Mods: Streamer Mode's automatic switch. When game detection has not listed the
//! running programs lately (sharing game activity is off, or signed out of the gateway), lists
//! them on a short-lived thread with the same enumeration game detection uses and hands the
//! result to the UI crate, at most once per `ui::streamer_mode::SCAN_INTERVAL`.

pub fn poll(ctx: &eframe::egui::Context) {
	if !ui::streamer_mode::process_scan_due() {
		return;
	}
	let wake = ctx.clone();
	std::thread::spawn(move || {
		match platform::processes::running() {
			Ok(paths) => ui::streamer_mode::observe_processes(&paths),
			Err(_) => ui::streamer_mode::scan_failed(),
		}
		wake.request_repaint();
	});
}
