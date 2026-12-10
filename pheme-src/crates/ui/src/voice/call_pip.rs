//! Serein Mods: Discord's picture-in-picture call preview and its pop-out window.
//!
//! While a call has video (a watched screen share or someone's camera) and the call screen
//! is not shown, a 16:9 preview floats over the app like Discord's. Drag it anywhere; on
//! release it snaps to the nearest corner. The grip on its inner corner resizes it. Hovering
//! shows the call's name (click to go back to the call), Pop Out, mute and disconnect.
//! Clicking the video also returns to the call.
//!
//! Pop Out moves the video into its own window, which can be moved to another monitor and
//! made fullscreen with a double-click. Closing that window puts the video back.

use super::{fit_camera, fit_rect, participant_user};
use crate::{MessagingUi, design};
use client_core::{Command, State, voice::Phase};
use egui::{Color32, Rect, Sense, pos2, vec2};
use model::Id;
use std::sync::atomic::{AtomicBool, Ordering};

const MIN_WIDTH: f32 = 240.0;
const DEFAULT_WIDTH: f32 = 320.0;
const MAX_WIDTH: f32 = 640.0;
const MARGIN: f32 = 16.0;
const BAND: f32 = 40.0;
const GRIP: f32 = 18.0;

/// Read by the desktop app: while a pop-out window is open, every new video picture needs a
/// full UI pass, because paint-only frames only redraw the main window.
static POPPED_OUT: AtomicBool = AtomicBool::new(false);

pub fn popped_out() -> bool {
	POPPED_OUT.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Source {
	Stream(Id),
	Camera(Id),
}

/// Corner bit 0: right side; bit 1: bottom. Bottom-right by default, like Discord.
#[derive(Clone, Copy)]
struct Placement {
	corner: u8,
	width: f32,
	drag: Option<egui::Pos2>,
	pos: Option<egui::Pos2>,
}

impl Default for Placement {
	fn default() -> Self {
		Self {
			corner: 3,
			width: DEFAULT_WIDTH,
			drag: None,
			pos: None,
		}
	}
}

fn placement_key() -> egui::Id {
	egui::Id::new("serein-mods-call-pip")
}

fn popout_key() -> egui::Id {
	egui::Id::new("serein-mods-call-popout")
}

/// Opens `source` in its own window on the next frame.
pub(crate) fn pop_out(ctx: &egui::Context, source: Source) {
	ctx.data_mut(|data| data.insert_temp(popout_key(), Some(source)));
	POPPED_OUT.store(true, Ordering::Relaxed);
	ctx.request_repaint();
}

fn pop_in(ctx: &egui::Context) {
	ctx.data_mut(|data| data.insert_temp::<Option<Source>>(popout_key(), None));
	POPPED_OUT.store(false, Ordering::Relaxed);
}

impl MessagingUi {
	fn pip_texture(&self, source: Source) -> Option<egui::load::SizedTexture> {
		match source {
			Source::Stream(user) => self
				.voice_streams
				.iter()
				.find(|stream| stream.streamer == Some(user))
				.and_then(|stream| stream.texture),
			Source::Camera(user) => self
				.voice_remote_video
				.iter()
				.find(|(id, _)| *id == user)
				.map(|(_, texture)| *texture),
		}
	}

	/// The stream is still being watched or the camera is still on, even if no picture has
	/// arrived yet.
	fn pip_source_alive(&self, source: Source) -> bool {
		match source {
			Source::Stream(user) => self
				.voice_streams
				.iter()
				.any(|stream| stream.streamer == Some(user)),
			Source::Camera(user) => self.voice_remote_video.iter().any(|(id, _)| *id == user),
		}
	}

	/// Discord features a watched stream first, then a camera.
	fn pip_source(&self) -> Option<Source> {
		self.voice_streams
			.iter()
			.find_map(|stream| {
				stream
					.streamer
					.filter(|_| stream.texture.is_some())
					.map(Source::Stream)
			})
			.or_else(|| {
				self.voice_remote_video
					.first()
					.map(|(user, _)| Source::Camera(*user))
			})
	}

	fn pip_return_to_call(
		&mut self,
		state: &mut State,
		commands: &mut Vec<Command>,
		channel: Id,
		guild: Option<Id>,
	) {
		match guild {
			Some(guild) => self.open_call_channel(state, Some(guild), channel, commands),
			None => {
				self.guild = None;
				if state.selected != Some(channel)
					&& let Some(command) = state.select(channel)
				{
					commands.push(command);
				}
			}
		}
	}

	/// Draws the floating preview and the pop-out window. Called once per frame after the
	/// rest of the client.
	pub(crate) fn call_pip(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		let call = state
			.voice
			.active
			.as_ref()
			.filter(|call| matches!(call.phase, Phase::Connected | Phase::Waiting))
			.map(|call| (call.channel, call.guild));
		let Some((channel, guild)) = call else {
			if popped_out() {
				pop_in(ctx);
			}
			return;
		};
		let popout = ctx
			.data(|data| data.get_temp::<Option<Source>>(popout_key()))
			.flatten();
		if let Some(source) = popout {
			if self.pip_source_alive(source) {
				self.show_popout(ctx, state, channel, source);
				return;
			}
			pop_in(ctx);
		}
		// Discord shows the preview only away from the call screen.
		if state.selected == Some(channel) || self.voice_fullscreen.is_some() {
			return;
		}
		let Some(source) = self.pip_source() else {
			return;
		};
		self.show_pip(ctx, state, commands, channel, guild, source);
	}

	fn show_popout(&mut self, ctx: &egui::Context, state: &State, channel: Id, source: Source) {
		let title = format!("{} - Pheme", source_name(state, channel, source));
		let texture = self.pip_texture(source);
		let builder = egui::ViewportBuilder::default()
			.with_title(title)
			.with_inner_size([960.0, 540.0])
			.with_min_inner_size([320.0, 180.0]);
		let close = ctx.show_viewport_immediate(
			egui::ViewportId::from_hash_of("serein-mods-call-popout"),
			builder,
			|ui, _class| {
				let rect = ui.max_rect();
				ui.painter().rect_filled(rect, 0, Color32::BLACK);
				let response = ui.allocate_rect(rect, Sense::click());
				match texture {
					Some(texture) => {
						let content = fit_rect(rect, texture.size);
						ui.put(
							content,
							egui::Image::from_texture((texture.id, content.size())),
						);
					}
					None => {
						ui.painter().text(
							rect.center(),
							egui::Align2::CENTER_CENTER,
							"Waiting for video…",
							egui::FontId::proportional(16.0),
							Color32::from_gray(200),
						);
					}
				}
				let fullscreen = ui.input(|input| input.viewport().fullscreen.unwrap_or(false));
				if response.double_clicked() {
					ui.ctx()
						.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
				}
				if fullscreen && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
					ui.ctx()
						.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
				}
				let mut back = false;
				if ui.rect_contains_pointer(rect) {
					let band = Rect::from_min_size(rect.min, vec2(rect.width(), BAND));
					ui.painter()
						.rect_filled(band, 0, Color32::from_black_alpha(150));
					let button = Rect::from_min_size(
						pos2(rect.right() - BAND, rect.top() + 4.0),
						vec2(32.0, 32.0),
					);
					back = ui
						.scope_builder(egui::UiBuilder::new().max_rect(button), |ui| {
							crate::icons::button(
								ui,
								crate::icons::Icon::Close,
								28.0,
								"Put the video back in Pheme",
							)
						})
						.inner
						.clicked();
				}
				back || ui.input(|input| input.viewport().close_requested())
			},
		);
		if close {
			pop_in(ctx);
		}
	}

	fn show_pip(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		commands: &mut Vec<Command>,
		channel: Id,
		guild: Option<Id>,
		source: Source,
	) {
		let screen = ctx.content_rect();
		let bounds = Rect::from_min_max(
			pos2(
				screen.left() + MARGIN,
				screen.top() + design::TITLE_BAR_HEIGHT + MARGIN,
			),
			pos2(screen.right() - MARGIN, screen.bottom() - MARGIN),
		);
		if bounds.width() < MIN_WIDTH || bounds.height() < MIN_WIDTH * 9.0 / 16.0 {
			return;
		}
		let mut placement: Placement = ctx.data(|data| data.get_temp(placement_key()).unwrap_or_default());
		placement.width = placement
			.width
			.clamp(MIN_WIDTH, MAX_WIDTH.min(bounds.width()))
			.min(bounds.height() * 16.0 / 9.0);
		let size = vec2(placement.width, placement.width * 9.0 / 16.0);
		let right = placement.corner & 1 != 0;
		let bottom = placement.corner & 2 != 0;
		let corner = pos2(
			if right {
				bounds.right() - size.x
			} else {
				bounds.left()
			},
			if bottom {
				bounds.bottom() - size.y
			} else {
				bounds.top()
			},
		);
		let position = if let Some(drag) = placement.drag {
			placement.pos = Some(drag);
			drag
		} else {
			let current = placement.pos.unwrap_or(corner);
			let delta = corner - current;
			if delta.length_sq() <= 0.25 {
				placement.pos = Some(corner);
				corner
			} else {
				let dt = ctx.input(|input| input.unstable_dt).clamp(0.001, 0.05);
				let factor = 1.0 - (-18.0 * dt).exp();
				let next = current + delta * factor;
				placement.pos = Some(next);
				ctx.request_repaint();
				next
			}
		};
		let texture = self.pip_texture(source);
		let name = source_name(state, channel, source);
		let title = state
			.channel(channel)
			.map(|found| state.conversation_name(found).to_owned())
			.unwrap_or_else(|| "Call".to_owned());
		let mut go_back = false;
		let mut pop = false;
		let mut leave = false;
		egui::Area::new(placement_key())
			.order(egui::Order::Middle)
			.fixed_pos(position)
			.constrain(false)
			.movable(false)
			.show(ctx, |ui| {
				let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
				ui.painter().rect_filled(rect, 8, rgb(0x111214));
				match (texture, source) {
					(Some(texture), Source::Stream(_)) => {
						let content = fit_rect(rect, texture.size);
						ui.put(
							content,
							egui::Image::from_texture((texture.id, content.size())).corner_radius(8),
						);
					}
					(Some(texture), Source::Camera(_)) => {
						fit_camera(ui, rect, texture.id, texture.size, false);
					}
					(None, _) => {}
				}
				// Moving: follow the pointer, then snap to the nearest corner like Discord.
				if response.drag_started() {
					placement.drag = Some(rect.min);
				}
				if response.dragged()
					&& let Some(drag) = &mut placement.drag
				{
					*drag += response.drag_delta();
					drag.x = drag.x.clamp(bounds.left(), bounds.right() - size.x);
					drag.y = drag.y.clamp(bounds.top(), bounds.bottom() - size.y);
				}
				if response.drag_stopped()
					&& let Some(drag) = placement.drag.take()
				{
					let center = drag + size * 0.5;
					placement.corner = u8::from(center.x >= bounds.center().x)
						| (u8::from(center.y >= bounds.center().y) << 1);
				}
				if response.clicked() {
					go_back = true;
				}
				let _ = response
					.on_hover_cursor(if placement.drag.is_some() {
						egui::CursorIcon::Grabbing
					} else {
						egui::CursorIcon::PointingHand
					});
				if !(ui.rect_contains_pointer(rect) || placement.drag.is_some()) {
					return;
				}
				let painter = ui.painter();
				let top = Rect::from_min_size(rect.min, vec2(rect.width(), BAND));
				let bottom_band =
					Rect::from_min_max(pos2(rect.left(), rect.bottom() - BAND), rect.max);
				let shade = Color32::from_black_alpha(150);
				painter.rect_filled(top, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, shade);
				painter.rect_filled(
					bottom_band,
					egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 },
					shade,
				);
				// Title: back arrow and the call's name, which returns to the call.
				let title_rect = Rect::from_min_max(
					pos2(top.left() + 8.0, top.top()),
					pos2(top.right() - 40.0, top.bottom()),
				);
				let title_response = ui
					.scope_builder(
						egui::UiBuilder::new()
							.max_rect(title_rect)
							.layout(egui::Layout::left_to_right(egui::Align::Center)),
						|ui| {
							ui.add(
								egui::Label::new(
									egui::RichText::new(format!("← {title}"))
										.color(Color32::WHITE)
										.size(14.0)
										.strong(),
								)
								.truncate()
								.sense(Sense::click()),
							)
						},
					)
					.inner;
				if title_response
					.on_hover_cursor(egui::CursorIcon::PointingHand)
					.on_hover_text("Return to the call")
					.clicked()
				{
					go_back = true;
				}
				let popout_rect = Rect::from_min_size(
					pos2(top.right() - 36.0, top.top() + 4.0),
					vec2(32.0, 32.0),
				);
				pop = ui
					.scope_builder(egui::UiBuilder::new().max_rect(popout_rect), |ui| {
						crate::icons::button(ui, crate::icons::Icon::External, 24.0, "Pop Out")
					})
					.inner
					.clicked();
				// Bottom: who is shown, then mute and disconnect.
				let name_rect = Rect::from_min_max(
					pos2(bottom_band.left() + 10.0, bottom_band.top()),
					pos2(bottom_band.right() - 84.0, bottom_band.bottom()),
				);
				ui.scope_builder(
					egui::UiBuilder::new()
						.max_rect(name_rect)
						.layout(egui::Layout::left_to_right(egui::Align::Center)),
					|ui| {
						ui.add(
							egui::Label::new(
								egui::RichText::new(&name)
									.color(Color32::WHITE)
									.size(13.0),
							)
							.truncate()
							.selectable(false),
						);
					},
				);
				let controls = Rect::from_min_max(
					pos2(bottom_band.right() - 80.0, bottom_band.top()),
					pos2(bottom_band.right() - 6.0, bottom_band.bottom()),
				);
				ui.scope_builder(
					egui::UiBuilder::new()
						.max_rect(controls)
						.layout(egui::Layout::right_to_left(egui::Align::Center)),
					|ui| {
						ui.spacing_mut().item_spacing.x = 4.0;
						leave = crate::icons::button(
							ui,
							crate::icons::Icon::HangUp,
							28.0,
							"Disconnect",
						)
						.clicked();
						self.mute_toggle(ui, state, commands, false, 28.0);
					},
				);
				// Resize grip on the corner facing into the window.
				let grip_corner = pos2(
					if right { rect.left() } else { rect.right() - GRIP },
					if bottom { rect.top() } else { rect.bottom() - GRIP },
				);
				let grip = Rect::from_min_size(grip_corner, vec2(GRIP, GRIP));
				let grip_response = ui
					.interact(grip, ui.id().with("pip-resize"), Sense::drag())
					.on_hover_cursor(if right == bottom {
						egui::CursorIcon::ResizeNwSe
					} else {
						egui::CursorIcon::ResizeNeSw
					});
				if grip_response.dragged() {
					let delta = grip_response.drag_delta().x;
					placement.width = (placement.width + if right { -delta } else { delta })
						.clamp(MIN_WIDTH, MAX_WIDTH.min(bounds.width()));
				}
			});
		ctx.data_mut(|data| data.insert_temp(placement_key(), placement));
		if pop {
			pop_out(ctx, source);
		} else if leave {
			if let Some(command) = state.leave_call() {
				commands.push(command);
			}
		} else if go_back {
			self.pip_return_to_call(state, commands, channel, guild);
		}
	}
}

fn rgb(value: u32) -> Color32 {
	Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

/// "Name's screen" for a stream, the participant's name for a camera.
fn source_name(state: &State, channel: Id, source: Source) -> String {
	let (user, suffix) = match source {
		Source::Stream(user) => (user, "'s screen"),
		Source::Camera(user) => (user, ""),
	};
	participant_user(state, channel, user).map_or_else(
		|| "Participant".to_owned(),
		|user| format!("{}{suffix}", user.name),
	)
}
