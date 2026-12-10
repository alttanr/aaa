//! Serein Mods Inbox: Discord's inbox popout under a channel-header button. "Mentions" lists
//! recent mentions fetched through `client_core::inbox_bridge`; "Unreads" lists unread
//! channels from local read state, grouped by server. The rest of the client only calls in:
//! `sync` once per frame, `header_button` from the header and `popout` with the overlays.

use std::collections::{BTreeMap, BTreeSet};

use client_core::inbox_bridge::{self, Mention, Request, Response};
use client_core::{Command, State};
use egui::RichText;
use model::Id;

use crate::{design, icons};

/// Popout width, clamped to the window.
const WIDTH: f32 = 540.0;
/// Discord's page size for recent mentions; a shorter page is the last one.
const PAGE: usize = 25;
/// Most mentions kept across "Load more" pages.
const MAX_MENTIONS: usize = 250;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
	#[default]
	Mentions,
	Unreads,
}

enum Action {
	Close,
	Refresh,
	More,
	Jump {
		guild: Option<Id>,
		channel: Id,
		message: Id,
	},
	Remove(Id),
	Open(Id),
	MarkRead(Id),
	MarkServerRead(Id),
}

/// Unread channels by server, rebuilt only when read state or the session changes.
#[derive(Default)]
struct Unreads {
	key: Option<(u64, u64, bool, Option<Id>)>,
	groups: Vec<(Id, Vec<Id>)>,
}

#[derive(Default)]
pub(crate) struct Inbox {
	open: bool,
	/// The header button while the popout is open.
	anchor: Option<egui::Rect>,
	tab: Tab,
	/// Limit mentions to the server of the open channel.
	server_only: bool,
	account: Option<Id>,
	/// Last request number handed out; replies to anything else are dropped.
	request: u64,
	/// The request in flight, and whether it continues the list.
	pending: Option<(u64, bool)>,
	error: Option<String>,
	mentions: Vec<Mention>,
	/// Server filter the shown list was requested with.
	loaded_guild: Option<Id>,
	/// At least one page arrived for the shown list.
	loaded: bool,
	/// No older page exists, or the list reached its cap.
	exhausted: bool,
	/// Mentions whose removal is in flight.
	removing: BTreeSet<Id>,
	formats: crate::markdown::FormatCache,
	unreads: Unreads,
}

fn online(state: &State) -> bool {
	state.auth == client_core::auth::AuthState::Authenticated
		&& state.gateway_connected
		&& !state.demo
}

/// The server of the open channel, if any.
fn current_guild(state: &State) -> Option<Id> {
	state
		.selected
		.and_then(|id| state.channel(id))
		.and_then(|channel| channel.guild)
}

fn now_ms() -> i64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |elapsed| elapsed.as_millis() as i64)
}

fn channel_icon(kind: u8) -> icons::Icon {
	match kind {
		2 => icons::Icon::Speaker,
		5 | 13 => icons::Icon::Megaphone,
		15 | 16 => icons::Icon::Forum,
		10..=12 => icons::Icon::Thread,
		_ => icons::Icon::Hash,
	}
}

impl Inbox {
	/// Per-frame hook, before search takes Escape: account changes, worker replies, Escape.
	pub(crate) fn sync(&mut self, ctx: &egui::Context, state: &State, escape_available: bool) {
		let account = state.user.as_ref().map(|user| user.id);
		if self.account != account {
			self.account = account;
			self.open = false;
			self.pending = None;
			self.error = None;
			self.mentions.clear();
			self.loaded = false;
			self.exhausted = false;
			self.removing.clear();
			self.unreads = Unreads::default();
		}
		for response in inbox_bridge::take_responses() {
			self.apply(response);
		}
		if self.open
			&& escape_available
			&& !egui::Popup::is_any_open(ctx)
			&& ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
		{
			self.open = false;
		}
		if !self.open {
			self.anchor = None;
			self.formats.retain(|_| false);
		}
	}

	fn apply(&mut self, response: Response) {
		match response {
			Response::Mentions {
				request,
				before,
				result,
			} => {
				if self.pending.is_none_or(|(id, _)| id != request) {
					return;
				}
				self.pending = None;
				match result {
					Ok(page) => {
						let last_page = page.len() < PAGE;
						if before.is_none() {
							self.mentions.clear();
						}
						for mention in page {
							if self.mentions.len() >= MAX_MENTIONS {
								break;
							}
							if !self
								.mentions
								.iter()
								.any(|known| known.message.id == mention.message.id)
							{
								self.mentions.push(mention);
							}
						}
						self.loaded = true;
						self.exhausted = last_page || self.mentions.len() >= MAX_MENTIONS;
						let kept: BTreeSet<Id> =
							self.mentions.iter().map(|mention| mention.message.id).collect();
						self.formats.retain(|id| kept.contains(&id));
					}
					Err(error) => self.error = Some(error),
				}
			}
			Response::MentionRemoved { message, result } => {
				self.removing.remove(&message);
				match result {
					Ok(()) => self.mentions.retain(|mention| mention.message.id != message),
					Err(error) => self.error = Some(error),
				}
			}
		}
	}

	/// Asks for the first page, or with `more` the page below the last mention shown.
	fn request_page(&mut self, state: &State, more: bool) {
		if !online(state) {
			return;
		}
		let (guild, before) = if more {
			let Some(last) = self.mentions.last() else {
				return;
			};
			(self.loaded_guild, Some(last.message.id))
		} else {
			let guild = if self.server_only {
				current_guild(state)
			} else {
				None
			};
			if guild != self.loaded_guild {
				self.mentions.clear();
				self.loaded = false;
			}
			self.loaded_guild = guild;
			(guild, None)
		};
		self.request = self.request.wrapping_add(1);
		self.pending = Some((self.request, more));
		self.error = None;
		inbox_bridge::request(Request::Mentions {
			request: self.request,
			guild,
			before,
		});
	}

	/// Serein Mods: the Inbox shortcut, as the header button does.
	pub(crate) fn toggle(&mut self, state: &State) {
		self.open = !self.open;
		if self.open {
			self.request_page(state, false);
		}
	}

	/// Header hook: the Inbox toggle. Opening it refreshes recent mentions.
	pub(crate) fn header_button(&mut self, ui: &mut egui::Ui, state: &State) {
		let response = icons::toggle(ui, icons::Icon::Inbox, 32.0, self.open, "Inbox");
		if response.clicked() {
			self.open = !self.open;
			if self.open {
				self.request_page(state, false);
			}
		}
		if self.open {
			self.anchor = Some(response.rect);
		}
	}

	/// Overlay hook: the anchored popout, like the pinned-messages one.
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn popout(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		commands: &mut Vec<Command>,
		avatars: &mut crate::avatars::Avatars,
		profile: &mut crate::profiles::ProfileSession,
		opening: &mut Option<String>,
		channel_reference: &mut Option<Id>,
	) {
		if !self.open {
			return;
		}
		let Some(anchor) = self.anchor else {
			return;
		};
		// "This server only" follows the open channel's server.
		if self.server_only
			&& self.pending.is_none()
			&& self.error.is_none()
			&& self.loaded_guild != current_guild(state)
		{
			self.request_page(state, false);
		}
		let colors = design::palette_for(ctx);
		let bounds = ctx.content_rect().shrink(8.0);
		let width = WIDTH.min(bounds.width());
		let max_height = (bounds.height() * 0.8).clamp(240.0, 720.0);
		let x = (anchor.right() - width)
			.min(bounds.right() - width)
			.max(bounds.left());
		let y = (anchor.bottom() + 8.0).min(bounds.bottom() - 120.0);
		let mut action = None;
		let shared: &State = &*state;
		let area = egui::Area::new(egui::Id::unique("serein-mods-inbox"))
			.kind(egui::UiKind::Popup)
			.order(egui::Order::Foreground)
			.fixed_pos(egui::pos2(x, y))
			.constrain_to(bounds)
			.interactable(true)
			.show(ctx, |ui| {
				egui::Frame::new()
					.fill(colors.sidebar)
					.stroke(egui::Stroke::new(1.0, colors.border))
					.corner_radius(8)
					.shadow(egui::epaint::Shadow {
						offset: [0, 8],
						blur: 24,
						spread: 0,
						color: egui::Color32::from_black_alpha(96),
					})
					.show(ui, |ui| {
						ui.set_width(width);
						ui.set_max_height(max_height);
						ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
						self.header(ui, shared, &mut action);
						ui.painter().hline(
							ui.max_rect().x_range(),
							ui.cursor().top(),
							egui::Stroke::new(1.0, colors.border),
						);
						// Header plus tabs take about 100 points; the list scrolls in the rest.
						let list_height = (max_height - 110.0).max(120.0);
						match self.tab {
							Tab::Mentions => self.mentions_list(
								ui,
								shared,
								avatars,
								profile,
								(opening, channel_reference),
								list_height,
								&mut action,
							),
							Tab::Unreads => self.unreads_list(ui, shared, list_height, &mut action),
						}
					});
			});
		let pointer = ctx.input(|i| i.pointer.interact_pos());
		let clicked_outside = ctx.input(|i| i.pointer.any_pressed())
			&& !area
				.response
				.rect
				.contains(pointer.unwrap_or(area.response.rect.center()))
			&& !anchor.contains(pointer.unwrap_or(anchor.center()));
		// A menu opened from a mention may extend past the popout; using it must not close us.
		if clicked_outside && !egui::Popup::is_any_open(ctx) {
			self.open = false;
		}
		if let Some(action) = action {
			self.act(action, state, commands);
		}
	}

	fn act(&mut self, action: Action, state: &mut State, commands: &mut Vec<Command>) {
		match action {
			Action::Close => self.open = false,
			Action::Refresh => self.request_page(state, false),
			Action::More => self.request_page(state, true),
			Action::Jump {
				guild,
				channel,
				message,
			} => match state.open_chat_link(guild, channel, Some(message)) {
				Ok(command) => {
					commands.extend(command);
					self.open = false;
				}
				Err(status) => state.status = status,
			},
			Action::Remove(message) => {
				if online(state) && self.removing.insert(message) {
					self.error = None;
					inbox_bridge::request(Request::RemoveMention(message));
				}
			}
			Action::Open(channel) => {
				commands.extend(state.select(channel));
				self.open = false;
			}
			Action::MarkRead(channel) => commands.extend(state.prepare_mark_channel_read(channel)),
			Action::MarkServerRead(guild) => commands.extend(state.prepare_mark_guild_read(guild)),
		}
	}

	fn header(&mut self, ui: &mut egui::Ui, state: &State, action: &mut Option<Action>) {
		let colors = design::palette(ui);
		egui::Frame::new()
			.fill(colors.base)
			.corner_radius(egui::CornerRadius {
				nw: 8,
				ne: 8,
				..Default::default()
			})
			.inner_margin(egui::Margin {
				left: 16,
				right: 12,
				top: 10,
				bottom: 8,
			})
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				ui.allocate_ui_with_layout(
					egui::vec2(ui.available_width(), 32.0),
					egui::Layout::left_to_right(egui::Align::Center),
					|ui| {
						ui.spacing_mut().item_spacing.x = 8.0;
						icons::inline(ui, icons::Icon::Inbox, 20.0, colors.muted);
						ui.label(design::semibold(ui, "Inbox", 16.0).color(colors.text_strong));
						ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
							if icons::button(ui, icons::Icon::Close, 28.0, "Close").clicked() {
								*action = Some(Action::Close);
							}
							if self.tab == Tab::Mentions {
								let reload = ui
									.add_enabled_ui(online(state) && self.pending.is_none(), |ui| {
										icons::button(
											ui,
											icons::Icon::Reload,
											28.0,
											"Reload mentions",
										)
									})
									.inner;
								if reload.clicked() {
									*action = Some(Action::Refresh);
								}
							}
						});
					},
				);
				ui.add_space(6.0);
				ui.horizontal(|ui| {
					ui.spacing_mut().item_spacing.x = 4.0;
					for (tab, label) in [(Tab::Mentions, "Mentions"), (Tab::Unreads, "Unreads")] {
						if ui.selectable_label(self.tab == tab, label).clicked() {
							self.tab = tab;
						}
					}
					if self.tab == Tab::Mentions {
						ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
							let mut server_only = self.server_only;
							let changed = ui
								.add_enabled_ui(current_guild(state).is_some(), |ui| {
									ui.checkbox(&mut server_only, "This server only")
								})
								.inner
								.changed();
							if changed {
								self.server_only = server_only;
								*action = Some(Action::Refresh);
							}
						});
					}
				});
			});
	}

	#[allow(clippy::too_many_arguments)]
	fn mentions_list(
		&mut self,
		ui: &mut egui::Ui,
		state: &State,
		avatars: &mut crate::avatars::Avatars,
		profile: &mut crate::profiles::ProfileSession,
		links: (&mut Option<String>, &mut Option<Id>),
		list_height: f32,
		action: &mut Option<Action>,
	) {
		let colors = design::palette(ui);
		let (opening, channel_reference) = links;
		let Self {
			pending,
			error,
			mentions,
			loaded,
			exhausted,
			removing,
			formats,
			..
		} = self;
		egui::Frame::new()
			.inner_margin(egui::Margin::same(12))
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
				if !online(state) {
					ui.label(
						RichText::new("Recent mentions are unavailable while disconnected")
							.small()
							.color(colors.muted),
					);
				}
				if let Some(message) = &*error {
					ui.label(RichText::new(message.as_str()).color(colors.danger));
				}
				let reloading = pending.is_some_and(|(_, more)| !more);
				if mentions.is_empty() {
					if reloading {
						ui.vertical_centered(|ui| {
							ui.add_space(32.0);
							ui.spinner();
							ui.add_space(32.0);
						});
					} else if *loaded && error.is_none() {
						empty_state(
							ui,
							"You're all caught up!",
							"Messages that mention you, your roles or @everyone show up here.",
						);
					}
					return;
				}
				egui::ScrollArea::vertical()
					.id_salt("serein-mods-inbox-mentions")
					.auto_shrink([false, true])
					.max_height(list_height)
					.show(ui, |ui| {
						ui.spacing_mut().item_spacing.y = 8.0;
						if reloading {
							ui.vertical_centered(|ui| {
								ui.spinner();
							});
						}
						for mention in mentions.iter() {
							ui.push_id(mention.message.id, |ui| {
								mention_card(
									ui,
									state,
									mention,
									&mut *formats,
									removing.contains(&mention.message.id),
									&mut *avatars,
									&mut *profile,
									(&mut *opening, &mut *channel_reference),
									&mut *action,
								);
							});
						}
						if pending.is_some_and(|(_, more)| more) {
							ui.vertical_centered(|ui| {
								ui.spinner();
							});
						} else if !*exhausted {
							ui.vertical_centered(|ui| {
								if ui
									.add_enabled(
										online(state) && pending.is_none(),
										egui::Button::new("Load more"),
									)
									.clicked()
								{
									*action = Some(Action::More);
								}
							});
						}
					});
			});
	}

	fn unreads_list(
		&mut self,
		ui: &mut egui::Ui,
		state: &State,
		list_height: f32,
		action: &mut Option<Action>,
	) {
		let colors = design::palette(ui);
		let key = (
			state.generation,
			state.rail_revision(),
			state.gateway_connected,
			state.selected,
		);
		if self.unreads.key != Some(key) {
			self.unreads.groups = unread_groups(state);
			self.unreads.key = Some(key);
		}
		let groups = &self.unreads.groups;
		egui::Frame::new()
			.inner_margin(egui::Margin::same(12))
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
				if !(state.gateway_connected || state.demo) {
					ui.label(
						RichText::new("Unread state is unavailable while disconnected")
							.small()
							.color(colors.muted),
					);
				}
				if groups.is_empty() {
					empty_state(
						ui,
						"You're all caught up!",
						"Channels with unread messages show up here.",
					);
					return;
				}
				egui::ScrollArea::vertical()
					.id_salt("serein-mods-inbox-unreads")
					.auto_shrink([false, true])
					.max_height(list_height)
					.show(ui, |ui| {
						for (guild, channels) in groups {
							ui.push_id(*guild, |ui| {
								unread_group(ui, state, *guild, channels, &mut *action);
							});
							ui.add_space(6.0);
						}
					});
			});
	}
}

/// Unread server channels the way the server rail counts them (mutes and opt-in lists
/// respected), plus any channel holding a mention, in server order.
fn unread_groups(state: &State) -> Vec<(Id, Vec<Id>)> {
	let now = now_ms();
	let order: BTreeMap<Id, usize> = state
		.guilds
		.iter()
		.enumerate()
		.map(|(index, guild)| (guild.id, index))
		.collect();
	let mut groups: BTreeMap<usize, (Id, Vec<(i32, Id)>)> = BTreeMap::new();
	for channel in state.channels.iter().take(client_core::MAX_NAV) {
		let Some(guild) = channel.guild else {
			continue;
		};
		let Some(index) = order.get(&guild) else {
			continue;
		};
		if !(state.lights_guild_rail(channel, now) || state.mention_count(channel.id) > 0) {
			continue;
		}
		groups
			.entry(*index)
			.or_insert_with(|| (guild, Vec::new()))
			.1
			.push((channel.position, channel.id));
	}
	groups
		.into_values()
		.map(|(guild, mut channels)| {
			channels.sort_unstable();
			(guild, channels.into_iter().map(|(_, id)| id).collect())
		})
		.collect()
}

fn unread_group(
	ui: &mut egui::Ui,
	state: &State,
	guild: Id,
	channels: &[Id],
	action: &mut Option<Action>,
) {
	let colors = design::palette(ui);
	let name = state
		.guild(guild)
		.map_or_else(|| "Unknown server".to_owned(), |guild| guild.name.clone());
	egui::Frame::new()
		.fill(colors.base)
		.stroke(egui::Stroke::new(1.0, colors.border))
		.corner_radius(8)
		.inner_margin(egui::Margin::symmetric(12, 8))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
			ui.allocate_ui_with_layout(
				egui::vec2(ui.available_width(), 24.0),
				egui::Layout::left_to_right(egui::Align::Center),
				|ui| {
					ui.add(
						egui::Label::new(design::semibold(ui, name, 14.0).color(colors.text_strong))
							.truncate(),
					);
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
						if ui
							.add_enabled(
								state.can_mark_guild_read(guild),
								egui::Button::new("Mark all read").small(),
							)
							.clicked()
						{
							*action = Some(Action::MarkServerRead(guild));
						}
					});
				},
			);
			for channel in channels {
				let Some(found) = state.channel(*channel) else {
					continue;
				};
				ui.push_id(*channel, |ui| {
					ui.allocate_ui_with_layout(
						egui::vec2(ui.available_width(), 24.0),
						egui::Layout::left_to_right(egui::Align::Center),
						|ui| {
							ui.spacing_mut().item_spacing.x = 6.0;
							icons::inline(ui, channel_icon(found.kind), 16.0, colors.muted);
							let open = ui
								.add(
									egui::Button::new(
										RichText::new(state.conversation_name(found))
											.size(14.0)
											.color(colors.text),
									)
									.frame(false),
								)
								.on_hover_text("Open channel");
							if open.clicked() {
								*action = Some(Action::Open(*channel));
							}
							let mentions = state.mention_count(*channel);
							if mentions > 0 {
								count_badge(ui, mentions);
							}
							ui.with_layout(
								egui::Layout::right_to_left(egui::Align::Center),
								|ui| {
									if ui
										.add_enabled(
											state.can_mark_channel_read(*channel),
											egui::Button::new("Mark as read").small(),
										)
										.clicked()
									{
										*action = Some(Action::MarkRead(*channel));
									}
								},
							);
						},
					);
				});
			}
		});
}

fn count_badge(ui: &mut egui::Ui, count: u32) {
	let colors = design::palette(ui);
	let text = if count > 99 {
		"99+".to_owned()
	} else {
		count.to_string()
	};
	egui::Frame::new()
		.fill(colors.badge_fill())
		.corner_radius(8)
		.inner_margin(egui::Margin::symmetric(5, 0))
		.show(ui, |ui| {
			ui.label(
				RichText::new(text)
					.size(11.0)
					.strong()
					.color(egui::Color32::WHITE),
			);
		});
}

#[allow(clippy::too_many_arguments)]
fn mention_card(
	ui: &mut egui::Ui,
	state: &State,
	mention: &Mention,
	formats: &mut crate::markdown::FormatCache,
	removing: bool,
	avatars: &mut crate::avatars::Avatars,
	profile: &mut crate::profiles::ProfileSession,
	links: (&mut Option<String>, &mut Option<Id>),
	action: &mut Option<Action>,
) {
	let colors = design::palette(ui);
	let (opening, channel_reference) = links;
	let message = &mention.message;
	let channel = state.channel(message.channel);
	// A loaded channel knows its server; otherwise trust what Discord sent with the message.
	let guild = channel.map_or(mention.guild, |channel| channel.guild);
	let place = channel.map_or_else(
		|| "Unknown channel".to_owned(),
		|channel| state.conversation_name(channel).to_owned(),
	);
	let server = match guild {
		Some(id) => state
			.guild(id)
			.map_or_else(|| "Unknown server".to_owned(), |guild| guild.name.clone()),
		None => "Direct Messages".to_owned(),
	};
	egui::Frame::new()
		.fill(colors.base)
		.stroke(egui::Stroke::new(1.0, colors.border))
		.corner_radius(8)
		.inner_margin(egui::Margin::symmetric(12, 10))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
			// Where it was said, with Jump and remove on the right.
			ui.allocate_ui_with_layout(
				egui::vec2(ui.available_width(), 24.0),
				egui::Layout::left_to_right(egui::Align::Center),
				|ui| {
					ui.spacing_mut().item_spacing.x = 6.0;
					let buttons = 110.0;
					ui.allocate_ui_with_layout(
						egui::vec2((ui.available_width() - buttons).max(60.0), 24.0),
						egui::Layout::left_to_right(egui::Align::Center),
						|ui| {
							ui.spacing_mut().item_spacing.x = 6.0;
							if guild.is_some() {
								icons::inline(
									ui,
									channel_icon(channel.map_or(0, |channel| channel.kind)),
									16.0,
									colors.muted,
								);
							}
							ui.label(design::semibold(ui, place, 14.0).color(colors.text_strong));
							ui.add(
								egui::Label::new(
									RichText::new(server).size(12.0).color(colors.muted),
								)
								.truncate(),
							);
						},
					);
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
						ui.spacing_mut().item_spacing.x = 4.0;
						let remove = ui
							.add_enabled_ui(online(state) && !removing, |ui| {
								icons::button(
									ui,
									icons::Icon::Close,
									24.0,
									"Remove from recent mentions",
								)
							})
							.inner;
						if remove.clicked() {
							*action = Some(Action::Remove(message.id));
						}
						if ui.add(egui::Button::new("Jump").small()).clicked() {
							*action = Some(Action::Jump {
								guild,
								channel: message.channel,
								message: message.id,
							});
						}
					});
				},
			);
			ui.horizontal_top(|ui| {
				ui.spacing_mut().item_spacing.x = 10.0;
				avatars.show_plain(ui, &message.author, 32.0, state.demo);
				ui.vertical(|ui| {
					ui.set_width(ui.available_width());
					ui.spacing_mut().item_spacing.y = 2.0;
					ui.horizontal(|ui| {
						ui.spacing_mut().item_spacing.x = 8.0;
						let name = message
							.author_nick
							.as_deref()
							.unwrap_or_else(|| state.user_display_name(&message.author));
						ui.label(design::semibold(ui, name, 14.0).color(colors.text_strong));
						// Snowflakes carry their creation time.
						if message.id.0 >= (1 << 22) {
							let seconds = ((message.id.0 >> 22) + 1_420_070_400_000) / 1000;
							if let Ok(utc) = time::OffsetDateTime::from_unix_timestamp(seconds as i64)
							{
								ui.label(
									RichText::new(crate::local_time::calendar(utc))
										.size(11.0)
										.color(colors.muted),
								);
							}
						}
					});
					if !message.content.is_empty() {
						let id = ui
							.scope_id()
							.with(("serein-mods-inbox-spoilers", message.id));
						let mut revealed = ui.data(|data| data.get_temp::<u32>(id).unwrap_or(0));
						let mut surface = crate::select::Surface::new(ui, "serein-mods-inbox");
						let source = crate::mentions::MentionSource {
							state,
							channel: message.channel,
						};
						let formatted = formats.get(message.id, &message.content);
						formatted.show_search(
							ui,
							&mut *opening,
							&message.mentions,
							Some(&source),
							&mut *profile,
							(
								&state.channels,
								&mut *channel_reference,
								&state.guilds,
								crate::mentions::known_roles(state, message.channel),
							),
							(&mut *avatars, state.demo, &mut revealed),
							&mut surface,
							"",
							crate::design::MessageCardSurface::Opaque,
						);
						if revealed != 0 {
							ui.data_mut(|data| data.insert_temp(id, revealed));
						}
						surface.finish(ui);
					}
					let media = message.attachments.len() + message.embeds.len();
					if media > 0 || message.content.is_empty() {
						let note = match (message.attachments.len(), message.embeds.len()) {
							(0, 0) => "No text".to_owned(),
							(0, embeds) => format!("{embeds} embed(s)"),
							(files, 0) => format!("{files} attachment(s)"),
							(files, embeds) => format!("{files} attachment(s), {embeds} embed(s)"),
						};
						ui.label(RichText::new(note).size(12.0).italics().color(colors.muted));
					}
				});
			});
		});
}

fn empty_state(ui: &mut egui::Ui, title: &str, detail: &str) {
	let colors = design::palette(ui);
	egui::Frame::new()
		.inner_margin(egui::Margin::symmetric(24, 32))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			ui.vertical_centered(|ui| {
				let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(64.0), egui::Sense::hover());
				ui.painter()
					.circle_filled(rect.center(), 32.0, colors.muted.gamma_multiply(0.35));
				icons::paint(ui.painter(), icons::Icon::Inbox, rect.shrink(16.0), colors.text);
				ui.add_space(16.0);
				ui.label(design::medium(ui, title, 15.0).color(colors.text_strong));
				ui.add_space(4.0);
				ui.label(RichText::new(detail).size(13.0).color(colors.muted));
			});
		});
}
