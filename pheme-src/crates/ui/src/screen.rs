//! Screen selection is a local intent; the desktop owns capture and stream credentials.
use client_core::{
	State,
	screen::{
		Resolution, Settings, Source, SourceId, offered_frame_rates, offered_resolutions, picture,
	},
	voice::Phase,
};
use model::Id;
use std::borrow::Cow;

pub enum Request {
	Start(Settings),
	Reconfigure(Settings),
	Stop,
}

/// The source and quality of this device's current share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LiveShare {
	/// `None` when the platform picker exposes only a placeholder source name.
	pub title: Option<String>,
	pub height: u32,
	pub fps: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ShareSelection {
	source: Option<SourceId>,
	resolution: Resolution,
	fps: u32,
}

pub struct ScreenUi {
	pub context: Option<(u64, Id, u64)>,
	pub open: bool,
	pub sources: Vec<Source>,
	pub selected: Option<SourceId>,
	pub refresh_requested: bool,
	pub request: Option<Request>,
	pub busy: bool,
	/// Capture has produced a frame for this device's live share.
	pub sharing: bool,
	/// Kept apart from the dialog so later picker changes do not relabel a running share.
	pub(crate) started: Option<LiveShare>,
	/// Owned when it carries a run-time detail such as a Windows error code.
	pub status: Cow<'static, str>,
	pub capture_status: Option<&'static str>,
	pub supported: bool,
	pub preview: Option<egui::TextureHandle>,
	/// The share is running and the local picture is intentionally not updating.
	pub preview_paused: bool,
	resolution: Resolution,
	/// Selection the current resolution was chosen for. `None` until sources arrive.
	quality_for: Option<SourceId>,
	/// The applied selections while the live dialog is open or its request is in flight.
	previous_selection: Option<ShareSelection>,
	fps: u32,
	cursor: bool,
	audio: bool,
	/// Serein Mods: whole-screen shares always use the fullscreen game capture.
	game_capture: bool,
	/// Serein Mods: the choices last written to disk, `None` until they are loaded (never in
	/// the offline preview or unit tests).
	remembered: Option<Remembered>,
}
impl Default for ScreenUi {
	fn default() -> Self {
		Self {
			context: None,
			open: false,
			sources: Vec::new(),
			selected: None,
			refresh_requested: false,
			request: None,
			busy: false,
			sharing: false,
			started: None,
			status: Cow::Borrowed(""),
			capture_status: None,
			supported: false,
			preview: None,
			preview_paused: false,
			resolution: Resolution::Source,
			quality_for: None,
			previous_selection: None,
			fps: 30,
			cursor: true,
			audio: cfg!(target_os = "macos"),
			game_capture: false,
			remembered: None,
		}
	}
}
impl ScreenUi {
	pub(crate) fn edit_settings(&mut self) {
		if self.sharing && self.started.is_some() && !self.open && self.previous_selection.is_none()
		{
			self.previous_selection = Some(self.selection());
			self.open = true;
			self.refresh_requested = true;
		}
	}

	pub(crate) fn applying_settings(&self) -> bool {
		self.previous_selection.is_some() && !self.open
	}

	fn selection(&self) -> ShareSelection {
		ShareSelection {
			source: self.selected,
			resolution: self.resolution,
			fps: self.fps,
		}
	}

	pub fn finish_settings_change(&mut self, applied: Option<Settings>) {
		let Some(previous) = self.previous_selection.take() else {
			return;
		};
		if let Some(settings) = applied {
			let title = self.selected_source().map(|source| source.name.clone());
			if let Some(share) = &mut self.started {
				if Some(settings.source) != previous.source {
					share.title = title;
				}
				share.height = settings.height;
				share.fps = settings.fps;
			}
		} else {
			self.selected = previous.source;
			self.quality_for = previous.source;
			self.resolution = previous.resolution;
			self.fps = previous.fps;
		}
	}

	pub(crate) fn launch(&mut self, state: &State) {
		let Some(call) = &state.voice.active else {
			return;
		};
		if self.busy {
			self.request = Some(Request::Stop);
			return;
		}
		self.context = Some((state.generation, call.channel, call.request));
		self.open = true;
		self.selected = None;
		self.quality_for = None;
		self.sources.clear();
		// Serein Mods: the last quality, frame rate, cursor, audio and screen come back.
		if !state.demo && !cfg!(test) && self.remembered.is_none() {
			let saved = Remembered::load();
			if let Some(saved) = &saved {
				self.fps = saved.fps;
				self.cursor = saved.cursor;
				self.audio = saved.audio;
				self.game_capture = saved.game_capture;
				client_core::screen::FULLSCREEN_GAME_CAPTURE
					.store(saved.game_capture, std::sync::atomic::Ordering::Relaxed);
			}
			self.remembered = Some(saved.unwrap_or_else(|| self.current_choices()));
		}
		if state.demo {
			self.sources = if cfg!(target_os = "macos") {
				vec![Source {
					id: SourceId::SystemPicker,
					name: "Choose with the macOS system picker".into(),
					width: 0,
					height: 0,
					refresh_hz: 0,
				}]
			} else {
				vec![
					Source {
						id: SourceId::Display(1),
						name: "Display 1 · Synthetic preview".into(),
						width: 2560,
						height: 1440,
						refresh_hz: 165,
					},
					Source {
						id: SourceId::Window(2),
						name: "Project notes · Synthetic window".into(),
						width: 1280,
						height: 720,
						refresh_hz: 60,
					},
				]
			};
			self.selected = self.sources.first().map(|source| source.id);
			self.status = "Offline preview · no screen is captured".into();
		} else {
			self.refresh_requested = true;
			self.status = "Looking for screens and windows…".into();
		}
	}
	fn selected_source(&self) -> Option<&Source> {
		self.sources
			.iter()
			.find(|source| Some(source.id) == self.selected)
	}

	fn geometry(&self) -> (u32, u32, u32) {
		self.selected_source().map_or((0, 0, 0), |source| {
			(source.width, source.height, source.refresh_hz)
		})
	}

	/// Whether the selected source is sized only after the system picker.
	fn sized_after_pick(&self) -> bool {
		self.selected_source()
			.is_some_and(|source| source.id.sized_after_pick())
	}

	fn align_quality(&mut self) {
		// Serein Mods: a fresh source list starts on the screen or window shared last time.
		if self.quality_for.is_none()
			&& self.previous_selection.is_none()
			&& let Some(name) = self
				.remembered
				.as_ref()
				.and_then(|saved| saved.source.as_deref())
			&& let Some(source) = self.sources.iter().find(|source| source.name == name)
		{
			self.selected = Some(source.id);
		}
		let (width, height, refresh) = self.geometry();
		let offered: Vec<_> = offered_resolutions(width, height, self.sized_after_pick()).collect();
		if offered.is_empty() {
			return;
		}
		if self.quality_for.is_none() && self.quality_for != self.selected {
			self.resolution = self
				.remembered
				.as_ref()
				.map(|saved| saved.resolution)
				.filter(|saved| offered.contains(saved))
				.unwrap_or_else(|| preferred_resolution(&offered));
		}
		self.quality_for = self.selected;
		if !offered.contains(&self.resolution) {
			self.resolution = preferred_resolution(&offered);
		}
		let rates: Vec<_> = offered_frame_rates(refresh).collect();
		if !rates.contains(&self.fps) {
			self.fps = rates
				.into_iter()
				.rev()
				.find(|fps| *fps <= self.fps)
				.unwrap_or(30);
		}
	}

	fn settings(&self) -> Option<Settings> {
		let source = self.selected_source()?;
		let (width, height) = picture(
			self.resolution,
			source.width,
			source.height,
			source.id.sized_after_pick(),
		)?;
		let settings = Settings {
			source: source.id,
			width,
			height,
			fps: self.fps,
			cursor: self.cursor,
			audio: self.audio,
		};
		settings.valid().then_some(settings)
	}
	/// Serein Mods: the choices to remember, as they stand now.
	fn current_choices(&self) -> Remembered {
		Remembered {
			resolution: self.resolution,
			fps: self.fps,
			cursor: self.cursor,
			audio: self.audio,
			game_capture: self.game_capture,
			source: self
				.selected_source()
				.filter(|source| matches!(source.id, SourceId::Display(_) | SourceId::Window(_)))
				.map(|source| source.name.clone())
				.or_else(|| {
					self.remembered
						.as_ref()
						.and_then(|saved| saved.source.clone())
				}),
		}
	}

	/// Serein Mods: writes changed choices to disk, once they have been loaded.
	fn remember_choices(&mut self) {
		if self.remembered.is_none() || (self.quality_for.is_none() && self.open) {
			// Not loaded, or the picker is still waiting for its sources.
			return;
		}
		let current = self.current_choices();
		if self.remembered.as_ref() != Some(&current) {
			current.save();
			self.remembered = Some(current);
		}
	}

	pub(super) fn show(&mut self, ctx: &egui::Context, state: &State) {
		self.remember_choices();
		let current = state
			.voice
			.active
			.as_ref()
			.filter(|c| c.phase != Phase::Failed)
			.map(|c| (state.generation, c.channel, c.request));
		if self.context.is_some() && current != self.context {
			self.previous_selection = None;
			self.preview = None;
			self.open = false;
			self.sources.clear();
			self.selected = None;
			self.quality_for = None;
			self.request = None;
			self.refresh_requested = false;
			self.sharing = false;
			self.started = None;
		}
		if self.previous_selection.is_some() && !self.sharing {
			self.finish_settings_change(None);
			self.open = false;
		}
		if !self.open {
			return;
		}
		if let Some(previous) = self.previous_selection {
			self.show_live_settings(ctx, state, previous);
			return;
		}
		let mut cancel = false;
		let mut share = false;
		let response = crate::dialog::Dialog::new(
			"screen-share-settings",
			crate::i18n::translate("screen-show-share-your-screen"),
		)
		.subtitle(crate::i18n::translate(
			"screen-show-choose-what-people-in-this-call-can-see",
		))
		.width(520.0)
		.show(ctx, |d| {
			d.scroll(260.0, |ui| self.body(ui, state));
			d.footer(|ui| {
				let allowed = !state.demo
					&& self.supported
					&& !self.busy
					&& self.settings().is_some()
					&& state.voice.active.as_ref().is_some_and(|call| {
						matches!(call.phase, Phase::Connected | Phase::Waiting)
							&& state.can_stream(call.channel)
					});
				ui.add_enabled_ui(allowed, |ui| {
					share = crate::dialog::action(
						ui,
						"screen-show-share-screen",
						crate::dialog::Action::Primary,
					)
					.clicked();
				});
				cancel |=
					crate::dialog::action(ui, "screen-show-cancel", crate::dialog::Action::Neutral)
						.clicked();
			});
		});
		cancel |= response.close;
		if share
			&& !cancel
			&& let Some(settings) = self.settings()
		{
			self.started = self.selected_source().map(|source| LiveShare {
				title: (!matches!(source.id, SourceId::SystemPicker | SourceId::Portal))
					.then(|| source.name.clone()),
				height: settings.height,
				fps: settings.fps,
			});
			self.request = Some(Request::Start(settings));
		}
		if cancel || share {
			self.open = false;
		}
	}

	fn show_live_settings(&mut self, ctx: &egui::Context, state: &State, previous: ShareSelection) {
		let mut cancel = false;
		let mut apply = false;
		let response = crate::dialog::Dialog::new(
			"live-screen-quality",
			crate::i18n::translate("screen-live-stream-settings"),
		)
		.width(520.0)
		.show(ctx, |dialog| {
			dialog.scroll(340.0, |ui| {
				self.source_controls(ui, state);
				self.quality_controls(ui);
			});
			dialog.footer(|ui| {
				let changed = previous != self.selection() && self.settings().is_some();
				ui.add_enabled_ui(changed, |ui| {
					apply = crate::dialog::action(
						ui,
						"screen-live-apply",
						crate::dialog::Action::Primary,
					)
					.clicked();
				});
				cancel =
					crate::dialog::action(ui, "screen-show-cancel", crate::dialog::Action::Neutral)
						.clicked();
			});
		});
		if cancel || response.close {
			self.finish_settings_change(None);
		} else if apply && let Some(settings) = self.settings() {
			self.request = Some(Request::Reconfigure(settings));
		} else {
			return;
		}
		self.open = false;
	}

	/// Source list, then the capture options Discord exposes without an entitlement.
	fn body(&mut self, ui: &mut egui::Ui, state: &State) {
		self.source_controls(ui, state);
		self.quality_controls(ui);
		self.capture_controls(ui);
	}

	fn source_controls(&mut self, ui: &mut egui::Ui, state: &State) {
		let colors = crate::design::palette(ui);
		ui.horizontal(|ui| {
			ui.label(crate::design::eyebrow(
				ui,
				crate::i18n::translate("screen-body-screen-or-window"),
				colors.muted,
			));
			ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
				if ui
					.add_enabled_ui(!state.demo && !cfg!(target_os = "linux"), |ui| {
						crate::design::text_action(
							ui,
							&crate::i18n::translate("screen-body-refresh"),
						)
					})
					.inner
					.clicked()
				{
					if self.previous_selection.is_none() {
						self.selected = None;
						self.quality_for = None;
						self.sources.clear();
					}
					self.refresh_requested = true;
					self.status = "Looking for screens and windows…".into();
				}
			});
		});
		ui.add_space(6.0);
		egui::ScrollArea::vertical()
			.id_salt("screen-sources")
			.max_height(196.0)
			.show(ui, |ui| self.source_list(ui));
		self.align_quality();
		ui.add_space(14.0);
	}

	fn quality_controls(&mut self, ui: &mut egui::Ui) {
		let colors = crate::design::palette(ui);
		let (width, height, refresh) = self.geometry();
		ui.label(crate::design::eyebrow(
			ui,
			crate::i18n::translate("screen-body-quality"),
			colors.muted,
		));
		ui.add_space(6.0);
		ui.horizontal_wrapped(|ui| {
			ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
			for resolution in offered_resolutions(width, height, self.sized_after_pick()) {
				let label = match resolution {
					Resolution::Source => "screen-body-source".to_owned(),
					Resolution::Preset { height, .. } => format!("{height}p"),
				};
				if segment(ui, &label, self.resolution == resolution).clicked() {
					self.resolution = resolution;
				}
			}
		});
		ui.add_space(8.0);
		ui.label(crate::design::eyebrow(
			ui,
			crate::i18n::translate("screen-body-frame-rate"),
			colors.muted,
		));
		ui.add_space(6.0);
		ui.horizontal_wrapped(|ui| {
			ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
			for fps in offered_frame_rates(refresh) {
				if segment(ui, &format!("{fps} fps"), self.fps == fps).clicked() {
					self.fps = fps;
				}
			}
		});
		ui.add_space(4.0);
		ui.add(
			egui::Label::new(
				egui::RichText::new(crate::i18n::translate(
					"screen-body-quality-selection-does-not-require-nitro",
				))
				.size(12.0)
				.color(colors.muted),
			)
			.wrap(),
		);
	}

	fn capture_controls(&mut self, ui: &mut egui::Ui) {
		let colors = crate::design::palette(ui);
		ui.add_space(10.0);
		crate::design::switch(
			ui,
			"screen-body-show-cursor",
			Some("screen-body-include-the-pointer-in-the-shared-video"),
			&mut self.cursor,
		);
		if self.supported {
			ui.add_space(6.0);
			crate::design::switch(
				ui,
				"screen-body-share-system-audio",
				Some(if cfg!(target_os = "macos") {
					"screen-body-send-what-your-mac-plays-along-with-the-screen-serein"
				} else if cfg!(target_os = "windows") {
					"screen-body-share-the-shared-apps-sound-or-other-apps-for-a-screen"
				} else {
					"screen-body-share-sound-from-other-apps-even-when-sharing-one-window"
				}),
				&mut self.audio,
			);
		}
		if cfg!(target_os = "windows") {
			ui.add_space(6.0);
			// Applies at once, also to a share that is already live.
			if crate::design::switch(
				ui,
				"Fullscreen game capture",
				Some("When sharing a whole screen, always use the capture made for fullscreen games. Off, Pheme uses it by itself while a fullscreen program is in front."),
				&mut self.game_capture,
			)
			.changed()
			{
				client_core::screen::FULLSCREEN_GAME_CAPTURE
					.store(self.game_capture, std::sync::atomic::Ordering::Relaxed);
			}
		}
		ui.add_space(4.0);
		ui.add(
			egui::Label::new(
				egui::RichText::new(crate::i18n::translate(
					"screen-body-your-call-microphone-keeps-its-current-settings",
				))
				.size(12.0)
				.color(colors.muted),
			)
			.wrap(),
		);
		if !self.status.is_empty() {
			ui.add_space(10.0);
			egui::Frame::new()
				.fill(colors.base)
				.corner_radius(8)
				.inner_margin(egui::Margin::symmetric(12, 10))
				.show(ui, |ui| {
					ui.set_width(ui.available_width());
					ui.add(
						egui::Label::new(
							egui::RichText::new(&*self.status)
								.size(12.0)
								.color(colors.muted),
						)
						.wrap(),
					);
				});
		}
	}

	/// Selectable source rows; the caller bounds the height so options stay visible.
	fn source_list(&mut self, ui: &mut egui::Ui) {
		let colors = crate::design::palette(ui);
		if self.sources.is_empty() {
			egui::Frame::new()
				.fill(colors.base)
				.corner_radius(8)
				.inner_margin(egui::Margin::symmetric(12, 14))
				.show(ui, |ui| {
					ui.set_width(ui.available_width());
					ui.add(
						egui::Label::new(
							egui::RichText::new(crate::i18n::translate(
								"screen-source-list-no-screens-or-windows-are-available-yet",
							))
							.size(13.0)
							.color(colors.muted),
						)
						.wrap(),
					);
				});
		}
		for source in &self.sources {
			let selected = self.selected == Some(source.id);
			let (rect, response) = ui
				.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
			let fill = if selected {
				colors.accent.gamma_multiply(0.18)
			} else if response.hovered() || response.has_focus() {
				colors.hover
			} else {
				colors.base
			};
			ui.painter().rect_filled(rect, 8, fill);
			if selected {
				ui.painter().rect_stroke(
					rect,
					8,
					egui::Stroke::new(1.0, colors.accent),
					egui::StrokeKind::Inside,
				);
			}
			let display = matches!(source.id, SourceId::Display(_) | SourceId::X11Desktop);
			crate::icons::paint(
				ui.painter(),
				if display {
					crate::icons::Icon::Television
				} else {
					crate::icons::Icon::ScreenShare
				},
				egui::Rect::from_center_size(
					egui::pos2(rect.left() + 26.0, rect.center().y),
					egui::Vec2::splat(20.0),
				),
				if selected {
					colors.accent
				} else {
					colors.muted
				},
			);
			let text_left = rect.left() + 46.0;
			let text_width = (rect.right() - 36.0 - text_left).max(40.0);
			let source_name = if source.id == SourceId::SystemPicker {
				crate::i18n::translate("screen-macos-system-picker")
			} else {
				source.name.clone()
			};
			let name = ui.painter().layout(
				source_name.clone(),
				egui::FontId::new(14.0, crate::design::medium_family(ui.ctx())),
				colors.text_strong,
				text_width,
			);
			let kind = ui.painter().layout_no_wrap(
				match source.id {
					SourceId::Display(_) | SourceId::X11Desktop => "Screen".to_owned(),
					SourceId::Window(_) => "Window".to_owned(),
					SourceId::SystemPicker => {
						crate::i18n::translate("screen-macos-system-picker-kind")
					}
					#[allow(unreachable_patterns)] // Portal may be absent outside Linux.
					_ => "System permission dialog".to_owned(),
				},
				egui::FontId::proportional(11.0),
				colors.muted,
			);
			let total = name.size().y + kind.size().y;
			let mut y = rect.center().y - total * 0.5;
			ui.painter()
				.galley(egui::pos2(text_left, y), name, colors.text_strong);
			y += total - kind.size().y;
			ui.painter()
				.galley(egui::pos2(text_left, y), kind, colors.muted);
			if selected {
				crate::icons::paint(
					ui.painter(),
					crate::icons::Icon::Check,
					egui::Rect::from_center_size(
						egui::pos2(rect.right() - 20.0, rect.center().y),
						egui::Vec2::splat(16.0),
					),
					colors.accent,
				);
			}
			response.widget_info(|| {
				egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, &source_name)
			});
			if response.clicked() {
				self.selected = Some(source.id);
			}
			ui.add_space(4.0);
		}
	}
}

fn preferred_resolution(offered: &[Resolution]) -> Resolution {
	if cfg!(target_os = "linux") {
		offered
			.iter()
			.copied()
			.find(|item| matches!(item, Resolution::Preset { height: 720, .. }))
			.unwrap_or(offered[offered.len() - 1])
	} else {
		// Source when the size is known, otherwise the largest preset (listed last).
		offered[offered.len() - 1]
	}
}

/// Compact segmented choice used by the quality and frame-rate rows.
fn segment(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	let colors = crate::design::palette(ui);
	// The galley keeps the colour it is laid out in, so it must be the one painted.
	let color = if selected {
		colors.accent_text
	} else {
		colors.text_strong
	};
	let galley = ui.painter().layout_no_wrap(
		label.to_owned(),
		egui::FontId::new(
			13.0,
			if selected {
				crate::design::ink_family(
					ui,
					crate::design::Weight::Medium,
					colors.accent_text,
					colors.accent,
				)
			} else {
				crate::design::medium_family(ui.ctx())
			},
		),
		color,
	);
	let (rect, response) = ui.allocate_exact_size(
		egui::vec2(galley.size().x + 24.0, 32.0),
		egui::Sense::click(),
	);
	let fill = if selected {
		colors.accent
	} else if response.hovered() || response.has_focus() {
		colors.hover
	} else {
		colors.base
	};
	ui.painter().rect_filled(rect, 8, fill);
	ui.painter().galley(
		egui::pos2(
			rect.center().x - galley.size().x * 0.5,
			rect.center().y - galley.size().y * 0.5,
		),
		galley,
		color,
	);
	response.widget_info(|| {
		egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, &label)
	});
	response
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn remembered_choices_round_trip_and_ignore_bad_lines() {
		let saved = Remembered {
			resolution: Resolution::Preset {
				width: 1920,
				height: 1080,
			},
			fps: 60,
			cursor: false,
			audio: true,
			game_capture: true,
			source: Some("Display 1".into()),
		};
		assert_eq!(Remembered::parse(&saved.text()), saved);
		let source = Remembered {
			resolution: Resolution::Source,
			source: None,
			..saved.clone()
		};
		assert_eq!(Remembered::parse(&source.text()), source);
		let junk = Remembered::parse("resolution=99999x1\nfps=0\nnonsense\nsource=\n");
		let defaults = ScreenUi::default();
		assert_eq!(junk.resolution, defaults.resolution);
		assert_eq!(junk.fps, defaults.fps);
		assert_eq!(junk.source, None);
		assert!(!junk.game_capture, "The fullscreen game capture stays automatic");
	}

	#[test]
	fn live_source_selection_commits_only_after_capture_accepts_it() {
		let display = SourceId::Display(1);
		let window = SourceId::Window(2);
		let sources = [
			(display, "Display", 1920, 1080),
			(window, "Window", 1280, 720),
		]
		.into_iter()
		.map(|(id, name, width, height)| Source {
			id,
			name: name.into(),
			width,
			height,
			refresh_hz: 60,
		})
		.collect();
		let mut picker = ScreenUi {
			sources,
			selected: Some(display),
			sharing: true,
			started: Some(LiveShare {
				title: Some("Display".into()),
				height: 1080,
				fps: 30,
			}),
			..Default::default()
		};
		picker.edit_settings();
		picker.selected = Some(window);
		picker.fps = 60;
		picker.open = false;
		assert!(picker.applying_settings());
		assert_eq!(
			picker.started.as_ref().unwrap().title.as_deref(),
			Some("Display")
		);
		picker.finish_settings_change(None);
		assert_eq!(picker.selected, Some(display));
		assert_eq!(picker.fps, 30);

		picker.edit_settings();
		picker.selected = Some(window);
		picker.fps = 60;
		let settings = picker.settings().unwrap();
		picker.open = false;
		picker.finish_settings_change(Some(settings));
		let share = picker.started.unwrap();
		assert_eq!(share.title.as_deref(), Some("Window"));
		assert_eq!((share.height, share.fps), (720, 60));
	}

	#[test]
	fn stale_source_cannot_start_capture() {
		let mut picker = ScreenUi {
			selected: Some(SourceId::Window(7)),
			..Default::default()
		};
		assert!(picker.settings().is_none());
		picker.sources.push(Source {
			id: SourceId::Window(7),
			name: "Synthetic window".into(),
			width: 1920,
			height: 1080,
			refresh_hz: 60,
		});
		assert!(picker.settings().is_some());
		picker.sources.clear();
		assert!(picker.settings().is_none());
	}

	#[test]
	fn quality_row_runs_from_480p_to_source_for_any_source_size() {
		let heights = |offered: &[Resolution]| -> Vec<u32> {
			offered
				.iter()
				.map(|resolution| match resolution {
					Resolution::Source => 0,
					Resolution::Preset { height, .. } => *height,
				})
				.collect()
		};
		// Like Discord, every choice is offered even for a smaller source.
		let offered: Vec<_> = offered_resolutions(1280, 720, false).collect();
		assert_eq!(heights(&offered), [480, 720, 1080, 1440, 2160, 0]);
		assert_eq!(
			preferred_resolution(&offered),
			if cfg!(target_os = "linux") {
				Resolution::Preset {
					width: 1280,
					height: 720,
				}
			} else {
				Resolution::Source
			}
		);
		// The Linux portal is sized after the pick, so it offers them all too.
		let portal: Vec<_> = offered_resolutions(0, 0, true).collect();
		assert_eq!(heights(&portal), [480, 720, 1080, 1440, 2160, 0]);
		// Other unknown sizes (macOS picker, whole X11 desktop) keep the 1080p cap.
		let unknown: Vec<_> = offered_resolutions(0, 0, false).collect();
		assert_eq!(heights(&unknown), [480, 720, 1080]);
	}

	#[test]
	fn presets_bound_the_picture_without_upscaling() {
		let preset = |width, height| Resolution::Preset { width, height };
		// A 1080p window shared at 1440p or 2160p keeps its native size.
		assert_eq!(
			picture(preset(2560, 1440), 1920, 1080, false),
			Some((1920, 1080))
		);
		assert_eq!(
			picture(preset(3840, 2160), 1919, 1081, false),
			Some((1918, 1080))
		);
		// A larger source is scaled into the preset at its own aspect ratio, so neither an
		// ultrawide display nor a portrait window is letterboxed into 16:9 (issue #1050).
		assert_eq!(
			picture(preset(1920, 1080), 2560, 1440, false),
			Some((1920, 1080))
		);
		assert_eq!(
			picture(preset(1920, 1080), 5120, 1440, false),
			Some((1920, 540))
		);
		assert_eq!(
			picture(preset(1920, 1080), 1080, 2400, false),
			Some((486, 1080))
		);
		// Scaled edges round to the nearest even pixel, and a sliver stays encodable.
		assert_eq!(
			picture(preset(854, 480), 1920, 1080, false),
			Some((854, 480))
		);
		assert_eq!(picture(preset(854, 480), 1024, 16, false), Some((854, 16)));
		assert_eq!(
			picture(Resolution::Source, 2560, 1440, false),
			Some((2560, 1440))
		);
		// The portal sends the bound; the worker narrows it to the picked display.
		assert_eq!(picture(Resolution::Source, 0, 0, true), Some((3840, 2160)));
		assert_eq!(picture(preset(2560, 1440), 0, 0, true), Some((2560, 1440)));
		assert_eq!(picture(preset(2560, 1440), 0, 0, false), None);
		assert_eq!(picture(Resolution::Source, 0, 0, false), None);
		let bound = Settings {
			source: SourceId::Portal,
			width: 3840,
			height: 2160,
			fps: 30,
			cursor: true,
			audio: false,
		};
		let picked = bound.fitted_to(2560, 1440);
		assert_eq!((picked.width, picked.height), (2560, 1440));
		assert!(picked.bit_rate() < bound.bit_rate());
		// A picked display larger than the bound keeps its shape; an unknown one keeps the bound.
		let ultrawide = bound.fitted_to(5120, 1440);
		assert_eq!((ultrawide.width, ultrawide.height), (3840, 1080));
		let full_hd = Settings {
			width: 1920,
			height: 1080,
			..bound
		};
		let fitted = full_hd.fitted_to(3440, 1440);
		assert_eq!((fitted.width, fitted.height), (1920, 804));
		assert_eq!(bound.fitted_to(0, 0).width, 3840);
	}

	#[test]
	fn system_picker_offers_every_choice_and_starts_with_the_bound() {
		let mut picker = ScreenUi {
			selected: Some(SourceId::Portal),
			sources: vec![Source {
				id: SourceId::Portal,
				name: "Choose in the system picker".into(),
				width: 0,
				height: 0,
				refresh_hz: 0,
			}],
			..Default::default()
		};
		picker.align_quality();
		picker.resolution = Resolution::Source;
		let settings = picker.settings().unwrap();
		assert_eq!((settings.width, settings.height), (3840, 2160));
		picker.resolution = Resolution::Preset {
			width: 2560,
			height: 1440,
		};
		let settings = picker.settings().unwrap();
		assert_eq!((settings.width, settings.height), (2560, 1440));
	}
}

// ---- Serein Mods: remembered screen-share choices ------------------------------------------------

/// The share choices kept between calls and restarts, in
/// `%LOCALAPPDATA%\Serein\serein-mods\screen-share.txt`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Remembered {
	resolution: Resolution,
	fps: u32,
	cursor: bool,
	audio: bool,
	game_capture: bool,
	/// Name of the screen or window shared last; picked again when it is still there.
	source: Option<String>,
}

impl Remembered {
	const MAX_SOURCE_BYTES: usize = 256;

	fn file() -> Option<std::path::PathBuf> {
		let base = std::env::var_os("LOCALAPPDATA")
			.map(std::path::PathBuf::from)
			.or_else(|| {
				std::env::var_os("HOME")
					.map(|home| std::path::Path::new(&home).join(".local/share"))
			})?;
		Some(
			base.join(crate::mods::APP_FOLDER)
				.join("serein-mods")
				.join("screen-share.txt"),
		)
	}

	/// `key=value` per line; a missing file gives `None`, unknown or bad values keep defaults.
	fn load() -> Option<Self> {
		let text = std::fs::read_to_string(Self::file()?).ok()?;
		Some(Self::parse(&text))
	}

	fn parse(text: &str) -> Self {
		let defaults = ScreenUi::default();
		let mut saved = Self {
			resolution: defaults.resolution,
			fps: defaults.fps,
			cursor: defaults.cursor,
			audio: defaults.audio,
			game_capture: defaults.game_capture,
			source: None,
		};
		for line in text.lines().take(16) {
			let Some((key, value)) = line.split_once('=') else {
				continue;
			};
			let value = value.trim();
			match key.trim() {
				"resolution" if value == "source" => saved.resolution = Resolution::Source,
				"resolution" => {
					if let Some((width, height)) = value.split_once('x')
						&& let (Ok(width), Ok(height)) = (width.parse(), height.parse())
						&& width > 0
						&& height > 0
						&& width <= client_core::screen::MAX_SHARE_WIDTH
						&& height <= client_core::screen::MAX_SHARE_HEIGHT
					{
						saved.resolution = Resolution::Preset { width, height };
					}
				}
				"fps" => {
					if let Ok(fps) = value.parse::<u32>()
						&& (1..=240).contains(&fps)
					{
						saved.fps = fps;
					}
				}
				"cursor" => saved.cursor = value == "1",
				"audio" => saved.audio = value == "1",
				"game_capture" => saved.game_capture = value == "1",
				"source" if !value.is_empty() && value.len() <= Self::MAX_SOURCE_BYTES => {
					saved.source = Some(value.to_owned());
				}
				_ => {}
			}
		}
		saved
	}

	fn text(&self) -> String {
		let resolution = match self.resolution {
			Resolution::Source => "source".to_owned(),
			Resolution::Preset { width, height } => format!("{width}x{height}"),
		};
		let source = self
			.source
			.as_deref()
			.filter(|name| name.len() <= Self::MAX_SOURCE_BYTES)
			.map(|name| name.replace(['\r', '\n'], " "))
			.unwrap_or_default();
		format!(
			"resolution={resolution}\nfps={}\ncursor={}\naudio={}\ngame_capture={}\nsource={source}\n",
			self.fps,
			u8::from(self.cursor),
			u8::from(self.audio),
			u8::from(self.game_capture),
		)
	}

	fn save(&self) {
		if cfg!(test) {
			return;
		}
		let Some(path) = Self::file() else {
			return;
		};
		if let Some(parent) = path.parent() {
			let _ = std::fs::create_dir_all(parent);
		}
		let _ = std::fs::write(path, self.text());
	}
}

// ---- Serein Mods: Discord's stream menu (Change Stream, Stream Quality, Share Stream Audio) ----

/// A share to start again once the current one has closed, and when that was asked for.
static RESTART: std::sync::Mutex<Option<(Settings, std::time::Instant)>> = std::sync::Mutex::new(None);

impl ScreenUi {
	/// Resolutions and frame rates the current source offers, and the ones in use.
	pub(crate) fn live_quality(&self) -> (Vec<Resolution>, Vec<u32>, Resolution, u32) {
		let (width, height, refresh) = self.geometry();
		(
			offered_resolutions(width, height, self.sized_after_pick()).collect(),
			offered_frame_rates(refresh).collect(),
			self.resolution,
			self.fps,
		)
	}

	pub(crate) fn live_audio(&self) -> bool {
		self.audio
	}

	/// Whether the running share can switch source or quality without restarting.
	pub(crate) fn can_change_live(&self) -> bool {
		cfg!(target_os = "windows")
			&& self.sharing
			&& self.started.is_some()
			&& !self.open
			&& !self.applying_settings()
	}

	/// Switches the live share to another resolution or frame rate in place.
	pub(crate) fn set_live_quality(&mut self, resolution: Resolution, fps: u32) {
		if !self.can_change_live() {
			return;
		}
		let previous = self.selection();
		self.resolution = resolution;
		self.fps = fps;
		match self.settings() {
			Some(settings) if self.selection() != previous => {
				self.previous_selection = Some(previous);
				self.request = Some(Request::Reconfigure(settings));
			}
			_ => {
				self.resolution = previous.resolution;
				self.fps = previous.fps;
			}
		}
	}

	/// A live share's audio is fixed, so turning it on or off restarts the share with the same
	/// source and quality.
	pub(crate) fn restart_with_audio(&mut self, audio: bool) {
		if !self.busy || !self.sharing || self.request.is_some() {
			return;
		}
		let previous = self.audio;
		self.audio = audio;
		let Some(settings) = self.settings() else {
			self.audio = previous;
			return;
		};
		if let Ok(mut slot) = RESTART.lock() {
			*slot = Some((settings, std::time::Instant::now()));
		}
		self.request = Some(Request::Stop);
	}

	/// Starts a restarted share once the previous one has fully closed. Called every frame.
	pub(crate) fn poll_restart(&mut self, state: &State) {
		let Ok(mut slot) = RESTART.lock() else {
			return;
		};
		let Some((settings, since)) = *slot else {
			return;
		};
		let waited = since.elapsed();
		if waited > std::time::Duration::from_secs(20) {
			*slot = None;
			return;
		}
		if self.busy || self.request.is_some() || waited < std::time::Duration::from_millis(1500) {
			return;
		}
		*slot = None;
		let Some(call) = &state.voice.active else {
			return;
		};
		self.context = Some((state.generation, call.channel, call.request));
		self.started = self.selected_source().map(|source| LiveShare {
			title: (!matches!(source.id, SourceId::SystemPicker | SourceId::Portal))
				.then(|| source.name.clone()),
			height: settings.height,
			fps: settings.fps,
		});
		self.request = Some(Request::Start(settings));
	}

	/// While a restart is waiting for the old share to close.
	pub(crate) fn restarting(&self) -> bool {
		RESTART.lock().is_ok_and(|slot| slot.is_some())
	}
}

// ---- Stream menu (like Discord's caret on the screen-share button) -----------------------------

const SEREIN_BUG_REPORTS: &str = "https://github.com/ViceVerse-cz/Serein/issues/new/choose";

/// Stop Streaming, Change Stream, Stream Quality, Share Stream Audio and Report Problem.
pub(crate) fn stream_menu(
	ui: &mut egui::Ui,
	screen: &mut crate::screen::ScreenUi,
	state: &client_core::State,
) {
	let colors = crate::design::palette(ui);
	let _ = state;
	ui.set_min_width(190.0);
	if ui
		.add(egui::Button::new(egui::RichText::new("Stop Streaming").color(colors.danger)))
		.clicked()
	{
		screen.request = Some(crate::screen::Request::Stop);
		ui.close();
	}
	let live = screen.can_change_live();
	if ui.add_enabled(live, egui::Button::new("Change Stream")).clicked() {
		screen.edit_settings();
		ui.close();
	}
	ui.add_enabled_ui(live, |ui| {
		ui.menu_button("Stream Quality", |ui| {
			let (resolutions, rates, resolution, fps) = screen.live_quality();
			ui.label(egui::RichText::new("Resolution").size(11.0).color(colors.muted));
			for option in resolutions {
				let label = match option {
					client_core::screen::Resolution::Source => "Source".to_owned(),
					client_core::screen::Resolution::Preset { height, .. } => format!("{height}p"),
				};
				if ui.selectable_label(option == resolution, label).clicked() {
					screen.set_live_quality(option, fps);
					ui.close();
				}
			}
			ui.separator();
			ui.label(egui::RichText::new("Frame rate").size(11.0).color(colors.muted));
			for rate in rates {
				if ui.selectable_label(rate == fps, format!("{rate} FPS")).clicked() {
					screen.set_live_quality(resolution, rate);
					ui.close();
				}
			}
		});
	});
	let mut audio = screen.live_audio();
	let restarting = screen.restarting();
	let toggle = ui
		.add_enabled(!restarting, egui::Checkbox::new(&mut audio, "Share Stream Audio"))
		.on_hover_text("Turning this on or off restarts the stream for a moment.");
	if toggle.changed() {
		screen.restart_with_audio(audio);
		ui.close();
	}
	if !live && cfg!(not(target_os = "windows")) {
		ui.label(
			egui::RichText::new("Changing a live stream works on Windows only.")
				.size(11.0)
				.color(colors.muted),
		);
	}
	ui.separator();
	if ui
		.add(egui::Button::new(egui::RichText::new("Report Problem").color(colors.danger)))
		.on_hover_text("Opens Pheme's bug report page in your browser")
		.clicked()
	{
		ui.ctx().open_url(egui::OpenUrl::new_tab(SEREIN_BUG_REPORTS));
		ui.close();
	}
}
