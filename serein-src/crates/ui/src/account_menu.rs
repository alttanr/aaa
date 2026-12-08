//! Session-scoped account menu; the host owns presence publication.
use crate::{MessagingUi, design, dialog, icons, profiles};
use client_core::{Command, State};
use egui::{RichText, vec2};
use model::PresenceStatus;

#[derive(Default)]
pub(super) struct AccountMenu {
	open: bool,
	/// Set inside the popout: the popup owns `open` until its frame finishes.
	close: bool,
	generation: u64,
	draft: String,
	/// The draft's emoji as its fenced status prefix (see `model::StatusEmoji::encode`), or empty.
	emoji: String,
	/// The editor's own emoji popout, and whether it is open for the status emoji.
	picker: crate::emoji_picker::Picker,
	picking: bool,
	custom_open: bool,
	/// Chosen while the editor is open; only Apply commits it to a deadline.
	clear_after: ClearAfter,
}

/// Discord's own "Clear after" choices. The deadline is absolute once applied, so a status
/// set for an hour still clears an hour later even if the editor is reopened meanwhile.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ClearAfter {
	#[default]
	Never,
	Minutes30,
	Hour,
	Hours4,
	Today,
}

impl ClearAfter {
	const ALL: [Self; 5] = [
		Self::Never,
		Self::Minutes30,
		Self::Hour,
		Self::Hours4,
		Self::Today,
	];
	fn label(self) -> String {
		crate::i18n::translate_if_key(match self {
			Self::Never => "account-menu-label-don-t-clear",
			Self::Minutes30 => "account-menu-label-30-minutes",
			Self::Hour => "account-menu-label-1-hour",
			Self::Hours4 => "account-menu-label-4-hours",
			Self::Today => "account-menu-label-today",
		})
	}
	/// Absolute deadline in milliseconds since the Unix epoch; `None` never clears.
	fn deadline(self) -> Option<u64> {
		let now = crate::local_time::now();
		let seconds = match self {
			Self::Never => return None,
			Self::Minutes30 => now.unix_timestamp() + 30 * 60,
			Self::Hour => now.unix_timestamp() + 60 * 60,
			Self::Hours4 => now.unix_timestamp() + 4 * 60 * 60,
			// End of the local day, which is what Discord means by "Today".
			Self::Today => {
				let midnight = now.replace_time(time::Time::MIDNIGHT);
				(midnight + time::Duration::days(1)).unix_timestamp()
			}
		};
		u64::try_from(seconds).ok().map(|seconds| seconds * 1000)
	}
	/// Plain-language moment this choice lands on, for the line under the dropdown.
	fn clears_at(self) -> Option<String> {
		if self == Self::Never {
			return None;
		}
		let now = crate::local_time::now();
		let at = match self {
			Self::Never => return None,
			Self::Minutes30 => now + time::Duration::minutes(30),
			Self::Hour => now + time::Duration::hours(1),
			Self::Hours4 => now + time::Duration::hours(4),
			Self::Today => now.replace_time(time::Time::MIDNIGHT) + time::Duration::days(1),
		};
		let clock = crate::local_time::clock(at);
		Some(if at.date() == now.date() {
			format!(
				"{} {clock}",
				crate::i18n::translate("account-menu-clears-at-at")
			)
		} else {
			format!(
				"{} {clock} {}",
				crate::i18n::translate("account-menu-clears-at-at"),
				crate::i18n::translate("account-menu-clears-at-tomorrow")
			)
		})
	}
	/// Nearest choice for an existing deadline, so reopening the editor shows what is set.
	fn nearest(expires: Option<u64>) -> Self {
		let Some(expires) = expires else {
			return Self::Never;
		};
		Self::ALL
			.into_iter()
			.skip(1)
			.find(|choice| {
				choice
					.deadline()
					.is_some_and(|deadline| expires <= deadline)
			})
			.unwrap_or(Self::Today)
	}
}

impl AccountMenu {
	/// Fixture-only: show the popout on the first frame of a demo capture.
	#[cfg(any(test, feature = "demo"))]
	pub(super) fn preview(&mut self, generation: u64) {
		self.open = true;
		self.generation = generation;
	}
	/// Fixture-only: open the custom-status editor over the popout.
	#[cfg(any(test, feature = "demo"))]
	pub(super) fn preview_editor(&mut self, generation: u64, draft: String) {
		self.preview(generation);
		self.clear_after = ClearAfter::Hour;
		self.load_draft(&draft);
		self.custom_open = true;
	}
}

impl AccountMenu {
	/// Loads a custom status into the editor: its emoji and its text.
	fn load_draft(&mut self, status: &str) {
		let (emoji, text) = model::split_custom_status(status);
		self.emoji = emoji.map(|emoji| emoji.encode()).unwrap_or_default();
		self.draft = text.to_owned();
		self.picking = false;
	}
	/// The draft as a custom status: its emoji, then the trimmed text.
	fn draft_status(&self) -> String {
		let emoji = model::split_custom_status(&self.emoji).0;
		model::join_custom_status(emoji, self.draft.trim())
	}
}

/// A picked emoji as the editor's fenced prefix. Server emoji keep their animation flag.
fn chosen_emoji(state: &State, emoji: &model::ReactionEmoji) -> Option<String> {
	let name = emoji.name.as_deref()?;
	let animated = emoji
		.id
		.and_then(|id| state.custom_emoji(id))
		.is_some_and(|(_, custom)| custom.animated);
	let emoji = model::StatusEmoji {
		id: emoji.id,
		name,
		animated: emoji.id.is_some() && animated,
	};
	emoji.valid().then(|| emoji.encode())
}

impl MessagingUi {
	pub fn adopt_account_presence(&mut self, presence: model::OwnPresence) {
		if !presence.custom_status.is_empty() && !presence.valid() {
			return;
		}
		if self.account_menu.draft_status() == self.own_presence.custom_status {
			self.account_menu.load_draft(&presence.custom_status);
			self.account_menu.clear_after = ClearAfter::nearest(presence.expires_at_ms);
		}
		self.own_presence_expires = presence.expires_at_ms;
		self.own_presence.expires_at_ms = presence.expires_at_ms;
		self.own_presence.status = presence.status;
		self.own_presence.custom_status = presence.custom_status;
	}

	/// The status to show the owner: Idle while inactivity applies to an Online choice.
	pub fn shown_presence_status(&self) -> PresenceStatus {
		if self.auto_idle_active && self.own_presence.status == PresenceStatus::Online {
			PresenceStatus::Idle
		} else {
			self.own_presence.status
		}
	}

	pub(super) fn account_menu(
		&mut self,
		anchor: &egui::Response,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		if self.account_menu.generation != state.generation {
			self.account_menu = AccountMenu {
				generation: state.generation,
				..Default::default()
			};
		}
		if anchor.clicked() {
			self.account_menu.open = !self.account_menu.open;
			if self.account_menu.open {
				self.account_menu
					.load_draft(&self.own_presence.custom_status);
				self.profile.hide();
				if state.own_profile.data.is_none()
					&& !state.own_profile.loading
					&& let Some(command) = state.load_own_profile()
				{
					commands.push(command);
				}
			}
		}
		let colors = design::palette_for(&anchor.ctx);
		let mut open = self.account_menu.open;
		let id = anchor.id.with("account-menu");
		let popup_anchor = egui::PopupAnchor::from(anchor);
		const GAP: f32 = 6.0;
		let available_height = popup_anchor.rect(id, &anchor.ctx).map_or(620.0, |rect| {
			(rect.top() - anchor.ctx.content_rect().top() - GAP - 8.0).max(180.0)
		});
		egui::Popup::from_response(anchor)
			.id(id)
			.anchor(popup_anchor)
			.gap(GAP)
			.open_bool(&mut open)
			.align(egui::RectAlign::TOP_START)
			.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
			.width(300.0)
			.frame(
				egui::Frame::popup(&anchor.ctx.style_of(anchor.ctx.theme()))
					.fill(colors.raised)
					.inner_margin(0)
					.corner_radius(10),
			)
			.show(|ui| {
				ui.set_width(300.0);
				let height = available_height;
				egui::ScrollArea::vertical()
					.min_scrolled_height(height)
					.max_height(height)
					.show(ui, |ui| self.account_menu_contents(ui, state, commands));
			});
		self.account_menu.open = open && !std::mem::take(&mut self.account_menu.close);
		if self.account_menu.custom_open {
			let ctx = anchor.ctx.clone();
			let response = crate::dialog::Dialog::new(
				"custom-status-editor",
				crate::i18n::translate("account-menu-account-menu-custom-status"),
			)
			.subtitle(crate::i18n::translate(
				"account-menu-account-menu-shown-next-to-your-name-across-discord",
			))
			.width(420.0)
			.show(&ctx, |d| {
				d.content(|ui| self.custom_status_editor(ui, &mut *state));
				d.footer(|ui| self.custom_status_actions(ui));
			});
			if response.close {
				self.account_menu.custom_open = false;
				self.account_menu.picking = false;
				self.account_menu.picker.dismiss(state, &mut Vec::new());
			}
		}
	}

	fn account_menu_contents(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		let colors = design::palette(ui);
		// Serein Mods: Discord's popout banner, 80 px avatar and status thought bubble.
		let (banner, _) =
			ui.allocate_exact_size(vec2(ui.available_width(), 90.0), egui::Sense::hover());
		let corner = egui::CornerRadius {
			nw: 10,
			ne: 10,
			sw: 0,
			se: 0,
		};
		if let Some(profile) = &state.own_profile.data {
			self.avatars
				.paint_banner(ui, profile, banner, corner, state.demo);
		} else {
			ui.painter().rect_filled(
				banner,
				corner,
				design::mix(colors.accent, colors.base, 0.55),
			);
		}
		if let Some(user) = &state.user {
			let avatar = egui::Rect::from_min_size(
				banner.left_bottom() + vec2(16.0, -44.0),
				vec2(80.0, 80.0),
			);
			// Thick popover-coloured ring, as Discord punches the avatar out of the banner.
			ui.painter()
				.circle_filled(avatar.center(), 46.0, colors.raised);
			ui.scope_builder(egui::UiBuilder::new().max_rect(avatar), |ui| {
				self.avatars.with_avatar_animation(true, |avatars| {
					avatars.show(ui, user, 80.0, state.demo)
				});
			});
			// Same 6 px ring as the avatar, so the dot is cut out of the banner alike.
			let dot = avatar.right_bottom() - egui::Vec2::splat(13.0);
			ui.painter().circle_filled(dot, 18.0, colors.raised);
			presence_dot(
				ui.painter(),
				dot,
				12.0,
				self.shown_presence_status(),
				colors.raised,
			);
			let bubble = self.account_status_bubble(ui, avatar, banner, state.demo);
			let bottom = bubble.map_or(avatar.bottom(), |rect| rect.bottom().max(avatar.bottom()));
			ui.add_space((bottom + 12.0 - ui.cursor().top()).max(0.0));
		} else {
			ui.add_space(12.0);
		}
		egui::Frame::new()
			.inner_margin(egui::Margin {
				left: 12,
				right: 12,
				top: 0,
				bottom: 12,
			})
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				self.account_identity_card(ui, state, commands);
				let mut join = None;
				if let Some(user) = &state.user {
					let guild = state
						.selected
						.and_then(|id| state.channel(id))
						.and_then(|c| c.guild);
					let (_, _, activities, _) = profiles::presence(state, user.id, guild);
					if !activities.is_empty() {
						ui.add_space(8.0);
						profiles::activity_list(
							ui,
							egui::Id::unique(("account-activity", user.id)),
							activities,
							&mut self.avatars,
							state.demo,
							(colors.base, colors.muted),
						);
					}
					// Serein Mods: Discord's "In voice" card, as on the account's own profile.
					let blocked = self.calls_unavailable(state);
					if let Some(spot) = profiles::voice_spot(state, user.id, blocked) {
						ui.add_space(8.0);
						let theme = profiles::Theme::new(&colors, None);
						join = profiles::voice_card(
							ui,
							state,
							user,
							&spot,
							&mut self.avatars,
							(&theme, colors.base),
						);
					}
				}
				if let Some(profiles::Action::JoinVoice { guild, channel }) = join {
					match self.join_from_profile(state, guild, channel, commands) {
						Ok(()) => self.account_menu.close = true,
						Err(reason) => self.toasts.push(design::Level::Error, reason),
					}
				}
				// Serein Mods: Discord's popout groups its rows on two rounded cards with
				// hairlines between rows; the custom status lives in the bubble instead.
				ui.add_space(12.0);
				menu_card(ui, colors.base, |ui| {
					ui.spacing_mut().item_spacing.y = 0.0;
					self.edit_profile_row(ui);
					row_divider(ui);
					self.account_status_row(ui);
				});
				ui.add_space(8.0);
				menu_card(ui, colors.base, |ui| {
					ui.spacing_mut().item_spacing.y = 0.0;
					self.account_switch_entry(ui, state);
					if state.user.is_some() && crate::developer_mode::on() {
						row_divider(ui);
					}
					self.copy_user_id_row(ui, state);
				});
			});
	}

	/// Other accounts remembered on this device, plus a row to remember one more.
	fn account_switcher(&mut self, ui: &mut egui::Ui, state: &State) {
		let colors = design::palette(ui);
		let current = state.user.as_ref().map(|user| user.id);
		// Bounded by MAX_SAVED_ACCOUNTS; cloned so the avatar cache stays mutably borrowable.
		let others: Vec<model::SavedAccount> = self
			.accounts
			.iter()
			.filter(|account| Some(account.id) != current)
			.cloned()
			.collect();
		ui.set_min_width(260.0);
		for account in &others {
			self.account_switcher_row(ui, account, state.demo);
		}
		let response = ui
			.scope(|ui| {
				let width = ui.available_width();
				ui.spacing_mut().button_padding = vec2(34.0, 10.0);
				ui.add(
					egui::Button::new(())
						.left_text(
							design::medium(
								ui,
								crate::i18n::translate(
									"account-menu-account-switcher-add-an-account",
								),
								14.0,
							)
							.color(colors.text_strong),
						)
						.frame_when_inactive(false)
						.corner_radius(6)
						.min_size(vec2(width, 40.0)),
				)
			})
			.inner;
		icons::paint(
			ui.painter(),
			icons::Icon::Plus,
			egui::Rect::from_center_size(
				egui::pos2(response.rect.left() + 17.0, response.rect.center().y),
				egui::Vec2::splat(17.0),
			),
			colors.muted,
		);
		if response.clicked() {
			self.add_account_requested = true;
			self.account_menu.close = true;
		}
	}

	/// Serein Mods: Discord's "Switch Accounts" row; its submenu lists saved accounts.
	fn account_switch_entry(&mut self, ui: &mut egui::Ui, state: &State) {
		let colors = design::palette(ui);
		let label = design::medium(ui, "Switch Accounts", 14.0).color(colors.text_strong);
		let response = ui
			.scope(|ui| {
				let width = ui.available_width();
				ui.spacing_mut().button_padding = vec2(34.0, 10.0);
				egui::containers::menu::MenuButton::from_button(
					egui::Button::new(())
						.left_text(label)
						.frame_when_inactive(false)
						.corner_radius(6)
						.min_size(vec2(width, 40.0)),
				)
				.ui(ui, |ui| self.account_switcher(ui, state))
				.0
			})
			.inner;
		let rect = response.rect;
		icons::paint(
			ui.painter(),
			icons::Icon::Profile,
			egui::Rect::from_center_size(
				egui::pos2(rect.left() + 17.0, rect.center().y),
				egui::Vec2::splat(16.0),
			),
			colors.muted,
		);
		icons::paint(
			ui.painter(),
			icons::Icon::ChevronRight,
			egui::Rect::from_center_size(
				egui::pos2(rect.right() - 18.0, rect.center().y),
				egui::Vec2::splat(16.0),
			),
			colors.muted,
		);
	}

	/// Serein Mods: Discord's "Copy User ID" row.
	fn copy_user_id_row(&mut self, ui: &mut egui::Ui, state: &State) {
		// Serein Mods: only in Developer Mode, as in Discord.
		let Some(user) = state.user.as_ref().filter(|_| crate::developer_mode::on()) else {
			return;
		};
		let colors = design::palette(ui);
		let response = ui
			.scope(|ui| {
				let width = ui.available_width();
				ui.spacing_mut().button_padding = vec2(34.0, 10.0);
				ui.add(
					egui::Button::new(())
						.left_text(
							design::medium(ui, "Copy User ID", 14.0).color(colors.text_strong),
						)
						.frame_when_inactive(false)
						.corner_radius(6)
						.min_size(vec2(width, 40.0)),
				)
			})
			.inner;
		icons::paint(
			ui.painter(),
			icons::Icon::Copy,
			egui::Rect::from_center_size(
				egui::pos2(response.rect.left() + 17.0, response.rect.center().y),
				egui::Vec2::splat(16.0),
			),
			colors.muted,
		);
		if response.clicked() {
			ui.ctx().copy_text(user.id.0.to_string());
			self.account_menu.close = true;
		}
	}

	/// One saved account: click to switch, trailing bin to forget it on this device.
	fn account_switcher_row(
		&mut self,
		ui: &mut egui::Ui,
		account: &model::SavedAccount,
		demo: bool,
	) {
		let colors = design::palette(ui);
		let (rect, _) =
			ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::hover());
		let bin = egui::Rect::from_center_size(
			egui::pos2(rect.right() - 20.0, rect.center().y),
			egui::Vec2::splat(28.0),
		);
		let user = account.user();
		let avatar = egui::Rect::from_center_size(
			egui::pos2(rect.left() + 22.0, rect.center().y),
			egui::Vec2::splat(32.0),
		);
		let text = egui::Rect::from_min_max(
			egui::pos2(rect.left() + 48.0, rect.top() + 3.0),
			egui::pos2(bin.left() - 8.0, rect.bottom() - 3.0),
		);
		let over_bin = ui.rect_contains_pointer(bin);
		if ui.rect_contains_pointer(rect) {
			ui.painter().rect_filled(rect, 6, colors.hover);
		}
		ui.scope_builder(egui::UiBuilder::new().max_rect(avatar), |ui| {
			self.avatars.show_plain(ui, &user, 32.0, demo);
		});
		ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
			ui.spacing_mut().item_spacing.y = 0.0;
			ui.add(
				egui::Label::new(
					design::medium(ui, account.label(), 14.0).color(colors.text_strong),
				)
				.truncate()
				.selectable(false),
			);
			// The handle sits under the display name; the blank line keeps the row height when an
			// entry does not know it yet, instead of naming the account twice.
			ui.add(
				egui::Label::new(
					RichText::new(crate::streamer_mode::personal(
						account.handle().unwrap_or_default(),
					))
					.size(12.0)
					.color(colors.muted),
				)
				.truncate()
				.selectable(false),
			);
		});
		// Same affordance as the sign-in screen's saved accounts.
		icons::paint(
			ui.painter(),
			icons::Icon::Close,
			bin.shrink(8.0),
			if over_bin {
				colors.danger
			} else {
				colors.muted
			},
		);
		// Registered after the contents so the row, not a label, receives the click.
		let row = ui.interact(
			rect,
			ui.scope_id().with(("switch-account", account.id.0)),
			egui::Sense::click(),
		);
		let forget = ui.interact(
			bin,
			ui.scope_id().with(("forget-account", account.id.0)),
			egui::Sense::click(),
		);
		if row.has_focus() || forget.has_focus() {
			ui.painter().rect_stroke(
				rect.shrink(1.0),
				6,
				egui::Stroke::new(1.0, colors.accent),
				egui::StrokeKind::Inside,
			);
		}
		row.widget_info(|| {
			egui::WidgetInfo::labeled(
				egui::Role::Button,
				true,
				format!(
					"{} {}",
					crate::i18n::translate("account-menu-account-switcher-row-switch-to"),
					account.label()
				),
			)
		});
		forget.widget_info(|| {
			egui::WidgetInfo::labeled(
				egui::Role::Button,
				true,
				format!(
					"{} {}",
					crate::i18n::translate("account-menu-account-switcher-row-forget"),
					account.label()
				),
			)
		});
		let forget = forget.on_hover_text(crate::i18n::translate(
			"account-menu-account-switcher-row-forget-this-account-on-this-device",
		));
		if forget.clicked() {
			self.forget_account_requested = Some(account.id);
			self.account_menu.close = true;
		} else if row.clicked() {
			self.switch_account_requested = Some(account.id);
			self.account_menu.close = true;
		}
	}

	/// Name, handle, badges, pronouns and the start of the bio, as Discord's popout shows them.
	fn account_identity_card(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		let colors = design::palette(ui);
		egui::Frame::new()
			.inner_margin(egui::Margin::symmetric(4, 0))
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				ui.spacing_mut().item_spacing.y = 2.0;
				let profile = state.own_profile.data.as_ref();
				let name = profile
					.and_then(|p| p.global_name.as_deref())
					.or_else(|| state.user.as_ref().map(|u| u.name.as_str()))
					.map(str::to_owned)
					.unwrap_or_else(|| crate::i18n::translate("your-account"));
				ui.add(
					egui::Label::new(design::semibold(ui, &name, 20.0).color(colors.text_strong))
						.wrap(),
				);
				if let Some(profile) = profile {
					// Serein Mods: Discord lists the badges on a bordered pill after the username.
					let catalog = profile.badge_catalog.as_deref();
					let badges: Vec<_> = model::badges::displayed_badges(&profile.badges, catalog)
						.into_iter()
						.filter(|badge| badge.icon_key().is_some())
						.collect();
					ui.horizontal_wrapped(|ui| {
						ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
						ui.add(
							egui::Label::new(
								design::medium(
									ui,
									crate::streamer_mode::personal(&profile.username),
									14.0,
								)
								.color(colors.text),
							)
							.wrap(),
						);
						if !badges.is_empty() {
							egui::Frame::new()
								.stroke(egui::Stroke::new(1.0, colors.border))
								.corner_radius(6)
								.inner_margin(egui::Margin::symmetric(4, 2))
								.show(ui, |ui| {
									ui.horizontal(|ui| {
										ui.spacing_mut().item_spacing.x = 2.0;
										for badge in &badges {
											crate::badges::badge_icon(
												ui,
												&mut self.avatars,
												badge,
												catalog,
												18.0,
												state.demo,
											);
										}
									});
								});
						}
					});
					if !profile.pronouns.is_empty() {
						ui.add(
							egui::Label::new(
								RichText::new(&profile.pronouns)
									.size(12.0)
									.color(colors.muted),
							)
							.wrap(),
						);
					}
					// Serein Mods: the start of "About Me", as Discord's popout shows it.
					let bio = profile.bio.trim();
					if !bio.is_empty() {
						ui.add_space(6.0);
						let mut job = egui::text::LayoutJob::single_section(
							bio.to_owned(),
							egui::TextFormat::simple(egui::FontId::proportional(14.0), colors.text),
						);
						job.wrap = egui::text::TextWrapping {
							max_width: ui.available_width(),
							max_rows: 4,
							break_anywhere: false,
							overflow_character: Some('…'),
						};
						ui.add(egui::Label::new(job).selectable(false));
					}
				} else if state.own_profile.loading {
					// The username line every loaded profile adds under the name. Only a first
					// load is sketched: a reload keeps the shown profile silently (owner decision).
					let font = egui::FontId::new(14.0, design::medium_family(ui.ctx()));
					let height = ui.fonts_mut(|fonts| fonts.row_height(&font).round());
					crate::skeleton::custom(
						ui,
						&crate::i18n::translate(
							"account-menu-account-identity-card-loading-profile",
						),
						vec2(ui.available_width(), height),
						|painter, rect, fill| {
							crate::skeleton::bar(
								painter,
								fill,
								egui::pos2(rect.left(), rect.center().y - 5.0),
								vec2(96.0_f32.min(rect.width()), 10.0),
							);
						},
					);
				}
				if let Some(error) = state.own_profile.error {
					ui.add_space(6.0);
					ui.add(
						egui::Label::new(RichText::new(error).size(12.0).color(colors.danger))
							.wrap(),
					);
					if ui
						.button(crate::i18n::translate(
							"account-menu-account-identity-card-reload-profile",
						))
						.clicked()
						&& let Some(command) = state.load_own_profile()
					{
						commands.push(command);
					}
				}
			});
	}

	/// Presence row: status dot, label and a chevron opening the status menu.
	fn account_status_row(&mut self, ui: &mut egui::Ui) {
		let colors = design::palette(ui);
		let status = self.own_presence.status;
		let label = design::medium(
			ui,
			crate::i18n::translate_if_key(presence_status_key(status)),
			14.0,
		)
		.color(colors.text_strong);
		let response = ui
			.scope(|ui| {
				let width = ui.available_width();
				ui.spacing_mut().button_padding = vec2(34.0, 10.0);
				egui::containers::menu::MenuButton::from_button(
					egui::Button::new(())
						.left_text(label)
						.frame_when_inactive(false)
						.corner_radius(6)
						.min_size(vec2(width, 40.0)),
				)
				.ui(ui, |ui| self.presence_menu(ui))
				.0
			})
			.inner;
		let rect = response.rect;
		let background = if response.hovered() || response.has_focus() {
			ui.visuals().widgets.hovered.weak_bg_fill
		} else {
			colors.base
		};
		presence_dot(
			ui.painter(),
			egui::pos2(rect.left() + 17.0, rect.center().y),
			5.0,
			status,
			background,
		);
		icons::paint(
			ui.painter(),
			icons::Icon::ChevronRight,
			egui::Rect::from_center_size(
				egui::pos2(rect.right() - 18.0, rect.center().y),
				egui::Vec2::splat(16.0),
			),
			colors.muted,
		);
	}

	fn presence_menu(&mut self, ui: &mut egui::Ui) {
		let colors = design::palette(ui);
		ui.set_width(260.0_f32.min(ui.ctx().content_rect().width() - 48.0));
		for status in PresenceStatus::ALL {
			let label = crate::i18n::translate_if_key(presence_status_key(status));
			let description = crate::i18n::translate_if_key(match status {
				PresenceStatus::DoNotDisturb => {
					"account-menu-presence-menu-you-will-not-receive-desktop-notifications"
				}
				PresenceStatus::Invisible => "account-menu-presence-menu-you-will-appear-offline",
				_ => "",
			});
			let height = if description.is_empty() { 40.0 } else { 62.0 };
			let response = ui.add_sized(
				[ui.available_width(), height],
				egui::Button::new("")
					.frame_when_inactive(false)
					.corner_radius(6),
			);
			response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
			let x = response.rect.left() + 34.0;
			let y = response.rect.top() + if description.is_empty() { 11.0 } else { 10.0 };
			let background = if response.hovered() || response.has_focus() {
				ui.visuals().widgets.hovered.weak_bg_fill
			} else {
				ui.visuals().window_fill
			};
			presence_dot(
				ui.painter(),
				egui::pos2(response.rect.left() + 17.0, response.rect.center().y),
				5.0,
				status,
				background,
			);
			ui.painter().text(
				egui::pos2(x, y),
				egui::Align2::LEFT_TOP,
				&label,
				egui::FontId::new(14.0, design::medium_family(ui.ctx())),
				colors.text_strong,
			);
			if !description.is_empty() {
				let galley = ui.painter().layout(
					description,
					egui::FontId::proportional(12.0),
					colors.muted,
					(response.rect.width() - 46.0).max(80.0),
				);
				ui.painter()
					.galley(egui::pos2(x, y + 22.0), galley, colors.muted);
			}
			if response.clicked() {
				if self.own_presence.status != status {
					self.own_presence.status = status;
					self.own_presence_changed = true;
				}
				ui.close();
			}
			if status == PresenceStatus::Online {
				ui.separator();
			}
		}
	}

	/// Serein Mods: Discord's thought bubble beside the avatar, showing the custom status or a
	/// prompt to set one. Clicking it opens the custom status editor. Returns its bounds.
	fn account_status_bubble(
		&mut self,
		ui: &mut egui::Ui,
		avatar: egui::Rect,
		banner: egui::Rect,
		demo: bool,
	) -> Option<egui::Rect> {
		let colors = design::palette(ui);
		let left = avatar.right() + 10.0;
		let right = banner.right() - 12.0;
		if right - left < 80.0 {
			return None;
		}
		let status = self.own_presence.custom_status.clone();
		let set = !status.trim().is_empty();
		let art = if set {
			crate::status_emoji::art(ui.ctx(), &mut self.avatars, &status, 16.0, demo)
		} else {
			None
		};
		let (emoji, rest) = model::split_custom_status(&status);
		let art = art.filter(|_| emoji.is_some());
		let plain = crate::status_emoji::plain(&status);
		let prompt =
			crate::i18n::translate("account-menu-custom-status-editor-what-s-on-your-mind");
		let (text, color, italics): (&str, egui::Color32, bool) = if !set {
			(prompt.as_str(), colors.muted, true)
		} else if art.is_some() {
			(rest, colors.text, false)
		} else {
			(&*plain, colors.text, false)
		};
		let lead = if art.is_some() || !set { 20.0 } else { 0.0 };
		let mut format = egui::TextFormat::simple(egui::FontId::proportional(13.0), color);
		format.italics = italics;
		let mut job = egui::text::LayoutJob::default();
		job.append(text, lead, format);
		job.wrap = egui::text::TextWrapping {
			max_width: right - left - 32.0,
			max_rows: 2,
			break_anywhere: false,
			overflow_character: Some('…'),
		};
		let galley = ui.painter().layout_job(job);
		let size = galley.size() + vec2(24.0, 16.0);
		let bubble = egui::Rect::from_min_size(
			egui::pos2(left + 8.0, banner.bottom() + 2.0),
			vec2(size.x.max(48.0), size.y.max(34.0)),
		);
		let label = crate::i18n::translate(if set {
			"account-menu-custom-status-edit"
		} else {
			"account-menu-custom-status-set"
		});
		let response = ui
			.interact(
				bubble,
				ui.id().with("account-status-bubble"),
				egui::Sense::click(),
			)
			.on_hover_cursor(egui::CursorIcon::PointingHand);
		response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
		let hot = response.hovered() || response.has_focus();
		let stroke = egui::Stroke::new(1.0, if hot { colors.muted } else { colors.border });
		let painter = ui.painter();
		painter.circle(
			egui::pos2(left + 1.0, bubble.top() + 1.0),
			4.0,
			colors.base,
			stroke,
		);
		painter.rect(bubble, 14, colors.base, stroke, egui::StrokeKind::Inside);
		let text_at = egui::pos2(
			bubble.left() + 12.0,
			bubble.center().y - galley.size().y * 0.5,
		);
		let first_row = egui::pos2(text_at.x + 8.0, text_at.y + 8.5);
		painter.galley(text_at, galley, color);
		if let Some(art) = art {
			art.paint_at(
				ui,
				egui::Rect::from_center_size(first_row, egui::Vec2::splat(16.0)),
			);
		} else if !set {
			painter.circle_filled(first_row, 8.0, colors.muted);
			icons::paint(
				painter,
				icons::Icon::Plus,
				egui::Rect::from_center_size(first_row, egui::Vec2::splat(12.0)),
				colors.base,
			);
		}
		let response = if set {
			response.on_hover_text(plain.into_owned())
		} else {
			response.on_hover_text(label)
		};
		if response.clicked() {
			self.open_custom_status_editor();
		}
		Some(bubble)
	}

	/// Serein Mods: Discord's "Edit Profile" row, opening the Profile settings page.
	fn edit_profile_row(&mut self, ui: &mut egui::Ui) {
		let colors = design::palette(ui);
		let response = ui
			.scope(|ui| {
				let width = ui.available_width();
				ui.spacing_mut().button_padding = vec2(34.0, 10.0);
				ui.add(
					egui::Button::new(())
						.left_text(
							design::medium(ui, "Edit Profile", 14.0).color(colors.text_strong),
						)
						.frame_when_inactive(false)
						.corner_radius(6)
						.min_size(vec2(width, 40.0)),
				)
			})
			.inner;
		icons::paint(
			ui.painter(),
			icons::Icon::Pencil,
			egui::Rect::from_center_size(
				egui::pos2(response.rect.left() + 17.0, response.rect.center().y),
				egui::Vec2::splat(16.0),
			),
			colors.muted,
		);
		if response.clicked() {
			self.account_menu.close = true;
			self.open_profile_settings(None);
		}
	}
	/// Opens the custom status dialog on the current status, as its pencil does.
	pub(super) fn open_custom_status_editor(&mut self) {
		self.account_menu
			.load_draft(&self.own_presence.custom_status);
		self.account_menu.clear_after = ClearAfter::nearest(self.own_presence_expires);
		self.account_menu.custom_open = true;
	}
	/// Clears the custom status and its deadline; the presence update follows.
	pub(super) fn clear_custom_status(&mut self) {
		self.account_menu.draft.clear();
		self.account_menu.emoji.clear();
		self.account_menu.clear_after = ClearAfter::Never;
		self.own_presence_expires = None;
		self.own_presence.expires_at_ms = None;
		if !self.own_presence.custom_status.is_empty() {
			self.own_presence.custom_status.clear();
			self.own_presence_changed = true;
		}
	}
	/// "Clear after" dropdown, matching the presence rows: value on the left, chevron right.
	fn clear_after_row(&mut self, ui: &mut egui::Ui) -> egui::Response {
		let colors = design::palette(ui);
		let chosen = self.account_menu.clear_after;
		let label = design::medium(ui, chosen.label(), 14.0).color(colors.text_strong);
		let response = ui
			.scope(|ui| {
				let width = ui.available_width();
				ui.spacing_mut().button_padding = vec2(14.0, 10.0);
				egui::containers::menu::MenuButton::from_button(
					egui::Button::new(())
						.left_text(label)
						.frame_when_inactive(false)
						.corner_radius(8)
						.min_size(vec2(width, 44.0)),
				)
				.ui(ui, |ui| {
					ui.set_width(220.0_f32.min(ui.ctx().content_rect().width() - 48.0));
					for choice in ClearAfter::ALL {
						let picked = choice == chosen;
						let response = ui.add_sized(
							[ui.available_width(), 36.0],
							egui::Button::new(())
								.left_text(
									design::medium(ui, choice.label(), 14.0)
										.color(colors.text_strong),
								)
								.frame_when_inactive(picked)
								.corner_radius(6),
						);
						if response.clicked() {
							self.account_menu.clear_after = choice;
							ui.close();
						}
					}
				})
				.0
			})
			.inner;
		let rect = response.rect;
		ui.painter().rect_stroke(
			rect,
			8,
			egui::Stroke::new(1.0, colors.border),
			egui::StrokeKind::Inside,
		);
		icons::paint(
			ui.painter(),
			icons::Icon::ChevronDown,
			egui::Rect::from_center_size(
				egui::pos2(rect.right() - 18.0, rect.center().y),
				egui::Vec2::splat(14.0),
			),
			colors.muted,
		);
		response
	}

	/// Live preview, bounded field and footer actions, styled like Discord's dialog.
	fn custom_status_editor(&mut self, ui: &mut egui::Ui, state: &mut State) {
		let colors = design::palette(ui);
		let draft = self.account_menu.draft_status();
		egui::Frame::new()
			.fill(colors.base)
			.corner_radius(8)
			.inner_margin(12)
			.show(ui, |ui| {
				ui.set_width(ui.available_width());
				ui.horizontal(|ui| {
					ui.spacing_mut().item_spacing.x = 10.0;
					let name = if let Some(user) = &state.user {
						self.avatars.show(ui, user, 40.0, state.demo);
						state
							.own_profile
							.data
							.as_ref()
							.and_then(|p| p.global_name.as_deref())
							.unwrap_or(user.name.as_str())
							.to_owned()
					} else {
						design::avatar(ui, &crate::i18n::translate("pending-show-you"), 40.0);
						crate::i18n::translate("your-account")
					};
					let width = ui.available_width();
					ui.vertical(|ui| {
						ui.set_width(width);
						ui.spacing_mut().item_spacing.y = 2.0;
						ui.add(
							egui::Label::new(
								design::semibold(ui, &name, 15.0).color(colors.text_strong),
							)
							.truncate(),
						);
						if draft.is_empty() {
							ui.add(
								egui::Label::new(
									RichText::new(crate::i18n::translate(
										"account-menu-custom-status-editor-no-custom-status",
									))
									.size(13.0)
									.color(colors.muted),
								)
								.truncate(),
							);
						} else {
							crate::status_emoji::line(
								ui,
								&mut self.avatars,
								&draft,
								13.0,
								colors.text,
								state.demo,
							);
						}
					});
				});
			});
		ui.add_space(16.0);
		let label = dialog::label(ui, "account-menu-custom-status-editor-status-text");
		// Discord's emoji button sits before the text; any emoji works, Discord decides
		// whether a server emoji needs Nitro.
		let channel = state.selected.unwrap_or(model::Id(0));
		if self.account_menu.picking && !self.account_menu.picker.choosing() {
			self.account_menu.picking = false;
		}
		let trigger = ui
			.horizontal(|ui| {
				ui.spacing_mut().item_spacing.x = 6.0;
				let emoji = model::split_custom_status(&self.account_menu.emoji).0;
				let button = crate::status_emoji::button(
					ui,
					&mut self.avatars,
					emoji,
					self.account_menu.picking,
					state.demo,
				);
				if button.clicked() {
					if self.account_menu.picking {
						self.account_menu.picker.dismiss(state, &mut Vec::new());
						self.account_menu.picking = false;
					} else {
						self.account_menu.picker.open_choice(
							state,
							channel,
							&button,
							emoji.is_some(),
						);
						self.account_menu.picking = true;
					}
				}
				if emoji.is_some()
					&& icons::button(
						ui,
						icons::Icon::Close,
						20.0,
						&crate::i18n::translate("emoji-picker-unicode-button-with-remove-emoji"),
					)
					.clicked()
				{
					self.account_menu.emoji.clear();
				}
				dialog::input(
					ui,
					egui::TextEdit::singleline(&mut self.account_menu.draft)
						.align(egui::Align2::LEFT_CENTER)
						.id_salt(("account-custom-status", state.generation))
						.hint_text(crate::i18n::translate(
							"account-menu-custom-status-editor-what-s-on-your-mind",
						))
						.char_limit(128),
				)
				.labelled_by(label.id);
				button
			})
			.inner;
		if self.account_menu.picking {
			if let Some(choice) = self.account_menu.picker.show_choice(
				ui,
				state,
				channel,
				&mut self.avatars,
				&trigger,
			) {
				match choice {
					None => self.account_menu.emoji.clear(),
					Some(emoji) => {
						if let Some(prefix) = chosen_emoji(state, &emoji) {
							self.account_menu.emoji = prefix;
						}
					}
				}
			}
			if !self.account_menu.picker.choosing() {
				self.account_menu.picking = false;
			}
		}
		let (_, valid, _) = self.custom_status_draft();
		ui.add_space(4.0);
		// A bounded row: a bare right-to-left layout here takes the dialog's whole remaining
		// height and the size never settles.
		ui.horizontal(|ui| {
			ui.set_height(14.0);
			ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
				let used = self.account_menu.draft.chars().count();
				ui.label(
					RichText::new(format!("{used}/128"))
						.size(12.0)
						.color(if used > 112 {
							colors.danger
						} else {
							colors.muted
						}),
				);
			});
		});
		ui.add_space(12.0);
		let label = dialog::label(ui, "account-menu-custom-status-editor-clear-after");
		self.clear_after_row(ui).labelled_by(label.id);
		// The deadline is local to this client, so name the moment rather than implying
		// Discord will clear it for you.
		if let Some(clears) = self.account_menu.clear_after.clears_at() {
			dialog::hint(
				ui,
				&format!(
					"{} {clears}.",
					crate::i18n::translate("account-menu-custom-status-editor-serein-clears-it")
				),
			);
		}
		if !valid {
			ui.add_space(8.0);
			dialog::notice(
				ui,
				dialog::Level::Error,
				"account-menu-custom-status-editor-use-up-to-128-characters-without-control-characters",
			);
		}
		if !self.own_presence_status.is_empty() {
			dialog::hint(ui, self.own_presence_status);
		}
	}

	/// Trimmed draft, whether it is publishable, and whether it differs from what is live.
	fn custom_status_draft(&self) -> (String, bool, bool) {
		let draft = self.account_menu.draft_status();
		let valid = model::OwnPresence {
			status: self.own_presence.status,
			custom_status: draft.clone(),
			expires_at_ms: None,
		}
		.valid();
		let changed = draft != self.own_presence.custom_status
			|| (!draft.is_empty()
				&& ClearAfter::nearest(self.own_presence_expires) != self.account_menu.clear_after);
		(draft, valid, changed)
	}

	/// Footer actions: Apply publishes the draft, Clear removes the live status.
	fn custom_status_actions(&mut self, ui: &mut egui::Ui) {
		let (draft, valid, changed) = self.custom_status_draft();
		if ui
			.add_enabled_ui(valid && changed, |ui| {
				dialog::action(
					ui,
					"account-menu-custom-status-actions-apply",
					dialog::Action::Primary,
				)
			})
			.inner
			.clicked()
		{
			self.own_presence.custom_status = draft.clone();
			self.account_menu
				.load_draft(&self.own_presence.custom_status);
			self.own_presence_expires = (!draft.is_empty())
				.then(|| self.account_menu.clear_after.deadline())
				.flatten();
			self.own_presence.expires_at_ms = self.own_presence_expires;
			self.own_presence_changed = true;
		}
		let clearable = !self.own_presence.custom_status.is_empty()
			|| !self.account_menu.draft.is_empty()
			|| !self.account_menu.emoji.is_empty();
		if ui
			.add_enabled_ui(clearable, |ui| {
				dialog::action(
					ui,
					"account-menu-custom-status-actions-clear",
					dialog::Action::Outline,
				)
			})
			.inner
			.clicked()
		{
			self.clear_custom_status();
		}
	}
}

/// Serein Mods: a rounded group inside the account popout, like Discord's menu cards.
fn menu_card(ui: &mut egui::Ui, fill: egui::Color32, add: impl FnOnce(&mut egui::Ui)) {
	egui::Frame::new()
		.fill(fill)
		.corner_radius(8)
		.inner_margin(4)
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			add(ui);
		});
}

/// Serein Mods: the hairline Discord draws between rows on a popout card.
fn row_divider(ui: &mut egui::Ui) {
	let colors = design::palette(ui);
	let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
	let y = rect.center().y;
	ui.painter().line_segment(
		[
			egui::pos2(rect.left() + 10.0, y),
			egui::pos2(rect.right() - 10.0, y),
		],
		egui::Stroke::new(1.0, colors.border),
	);
}

pub(super) fn presence_status_key(status: PresenceStatus) -> &'static str {
	match status {
		PresenceStatus::Online => "status-online",
		PresenceStatus::Idle => "status-idle",
		PresenceStatus::DoNotDisturb => "status-dnd",
		PresenceStatus::Invisible => "account-menu-status-invisible",
	}
}

/// Presence dot with Discord's status glyphs punched out in the surface colour.
fn presence_dot(
	painter: &egui::Painter,
	center: egui::Pos2,
	radius: f32,
	status: PresenceStatus,
	background: egui::Color32,
) {
	profiles::paint_status(
		painter,
		center,
		radius,
		status.wire(),
		false,
		(background, 0.0),
	);
}

#[cfg(test)]
mod tests {
	use super::*;
	use egui::{Event, Pos2, Rect};

	fn frame(
		ctx: &egui::Context,
		view: &mut MessagingUi,
		state: &mut State,
		size: egui::Vec2,
		events: Vec<Event>,
	) -> Vec<(String, Rect)> {
		let mut text = vec![];
		let output = ctx.run_ui(
			egui::RawInput {
				screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
				events,
				..Default::default()
			},
			|ui| {
				egui::Panel::bottom("test-account-footer").show(ui, |ui| {
					let mut commands = vec![];
					view.account_card(ui, state, &mut commands);
					assert!(commands.is_empty());
				});
			},
		);
		fn collect(shape: &egui::Shape, labels: &mut Vec<(String, Rect)>) {
			match shape {
				egui::Shape::Text(t) => labels.push((
					t.galley.job.text.clone(),
					Rect::from_min_size(t.pos, t.galley.size()),
				)),
				egui::Shape::Vec(shapes) => {
					for shape in shapes {
						collect(shape, labels);
					}
				}
				_ => {}
			}
		}
		for shape in &output.shapes {
			collect(&shape.shape, &mut text);
		}
		assert!(output.platform_output.commands.is_empty());
		output.drop_without_applying_deltas();
		text
	}
	fn click(
		ctx: &egui::Context,
		view: &mut MessagingUi,
		state: &mut State,
		size: egui::Vec2,
		position: Pos2,
	) {
		for pressed in [true, false] {
			frame(
				ctx,
				view,
				state,
				size,
				vec![
					Event::PointerMoved(position),
					Event::PointerButton {
						pos: position,
						button: egui::PointerButton::Primary,
						pressed,
						modifiers: egui::Modifiers::NONE,
					},
				],
			);
		}
	}
	fn locate(text: &[(String, Rect)], label: &str) -> Pos2 {
		text.iter()
			.find(|(text, _)| text == label)
			.unwrap_or_else(|| panic!("Missing {label}: {text:?}"))
			.1
			.center()
	}
	fn alt_account() -> model::SavedAccount {
		model::SavedAccount {
			id: model::Id(424_242),
			name: "synthetic-alt".into(),
			display: Some("Synthetic Alt".into()),
			avatar: None,
			discriminator: 0,
			has_token: true,
		}
	}

	#[test]
	fn switcher_lists_other_accounts_without_the_signed_in_one() {
		let size = vec2(340.0, 900.0);
		for demo in [true, false] {
			let ctx = egui::Context::default();
			design::apply(&ctx);
			let mut state = test_support::demo_state();
			state.demo = demo;
			let own = state.user.as_ref().unwrap().clone();
			state.own_profile.data = Some(profiles::synthetic(&own, None));
			// The signed-in account is remembered too, and never offered as a switch target.
			let mut view = MessagingUi {
				accounts: vec![
					model::SavedAccount {
						id: own.id,
						name: own.name.clone(),
						display: Some("Signed in already".into()),
						avatar: None,
						discriminator: own.discriminator,
						has_token: true,
					},
					alt_account(),
					// Recorded before the handle was kept: the display name must not repeat.
					model::SavedAccount {
						id: model::Id(424_243),
						name: "Synthetic Stale".into(),
						display: Some("Synthetic Stale".into()),
						..alt_account()
					},
				],
				..Default::default()
			};
			view.preview_account_menu(state.generation);
			for _ in 0..3 {
				frame(&ctx, &mut view, &mut state, size, vec![]);
			}
			let card = frame(&ctx, &mut view, &mut state, size, vec![]);
			// Discord's popout: accounts sit behind "Switch Accounts", beside "Copy User ID".
			let on_card = |label: &str| card.iter().any(|(value, _)| value == label);
			assert!(on_card("Switch Accounts"));
			assert!(on_card("Copy User ID"));
			assert!(!on_card("Synthetic Alt"));
			click(
				&ctx,
				&mut view,
				&mut state,
				size,
				locate(&card, "Switch Accounts"),
			);
			let text = frame(&ctx, &mut view, &mut state, size, vec![]);
			let listed = |label: &str| text.iter().any(|(value, _)| value == label);
			assert!(listed("Synthetic Alt"));
			assert!(listed("synthetic-alt"));
			assert!(listed("Add an account"));
			assert_eq!(
				text.iter()
					.filter(|(value, _)| value == "Synthetic Stale")
					.count(),
				1,
				"an entry without a known handle must not name the account twice"
			);
			// The signed-in account is remembered but never listed as a switch target.
			assert!(!listed("Signed in already"));
			click(
				&ctx,
				&mut view,
				&mut state,
				size,
				locate(&text, "Add an account"),
			);
			assert!(view.add_account_requested);
			assert!(!view.account_menu.open);
			assert_eq!(view.switch_account_requested, None);
		}
	}

	#[test]
	fn switcher_row_separates_switching_from_forgetting() {
		let account = alt_account();
		let row = |view: &mut MessagingUi, ctx: &egui::Context, events: Vec<Event>| {
			let output = ctx.run_ui(
				egui::RawInput {
					screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 120.0))),
					events,
					..Default::default()
				},
				|ui| {
					ui.scope_builder(
						egui::UiBuilder::new()
							.max_rect(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 44.0))),
						|ui| view.account_switcher_row(ui, &account, false),
					);
				},
			);
			output.drop_without_applying_deltas();
		};
		// The row spans the full width; the trailing bin owns only its own corner.
		for (position, switches) in [
			(Pos2::new(120.0, 22.0), true),
			(Pos2::new(280.0, 22.0), false),
		] {
			let ctx = egui::Context::default();
			design::apply(&ctx);
			let mut view = MessagingUi::default();
			// The pointer lands on widgets registered by an earlier frame.
			row(&mut view, &ctx, vec![]);
			for pressed in [true, false] {
				row(
					&mut view,
					&ctx,
					vec![
						Event::PointerMoved(position),
						Event::PointerButton {
							pos: position,
							button: egui::PointerButton::Primary,
							pressed,
							modifiers: egui::Modifiers::NONE,
						},
					],
				);
			}
			assert_eq!(
				view.switch_account_requested,
				switches.then_some(account.id)
			);
			assert_eq!(
				view.forget_account_requested,
				(!switches).then_some(account.id)
			);
			// The popout owns `open`; rows only ask it to close.
			assert!(view.account_menu.close);
		}
	}

	#[test]
	fn account_menu_opens_applies_clears_and_closes_across_themes_and_sizes() {
		for light in [false, true] {
			for size in [vec2(340.0, 760.0), vec2(760.0, 520.0)] {
				let ctx = egui::Context::default();
				ctx.set_theme(if light {
					egui::ThemePreference::Light
				} else {
					egui::ThemePreference::Dark
				});
				design::apply(&ctx);
				let mut state = test_support::demo_state();
				let own = state.user.as_ref().unwrap().clone();
				state.own_profile.data = Some(profiles::synthetic(&own, None));
				let mut view = MessagingUi::default();
				frame(&ctx, &mut view, &mut state, size, vec![]);
				let text = frame(&ctx, &mut view, &mut state, size, vec![]);
				if light {
					for key in [egui::Key::Tab, egui::Key::Enter] {
						frame(
							&ctx,
							&mut view,
							&mut state,
							size,
							vec![Event::Key {
								key,
								physical_key: None,
								pressed: true,
								repeat: false,
								modifiers: egui::Modifiers::NONE,
							}],
						);
					}
				} else {
					click(&ctx, &mut view, &mut state, size, locate(&text, &own.name));
				}
				for _ in 0..3 {
					frame(&ctx, &mut view, &mut state, size, vec![]);
				}
				assert!(view.account_menu.open);
				let text = frame(&ctx, &mut view, &mut state, size, vec![]);
				click(&ctx, &mut view, &mut state, size, locate(&text, "Online"));
				for _ in 0..3 {
					frame(&ctx, &mut view, &mut state, size, vec![]);
				}
				let text = frame(&ctx, &mut view, &mut state, size, vec![]);
				for status in PresenceStatus::ALL {
					let p = locate(&text, status.label());
					assert!(Rect::from_min_size(Pos2::ZERO, size).contains(p));
				}
				click(
					&ctx,
					&mut view,
					&mut state,
					size,
					locate(&text, "Invisible"),
				);
				assert_eq!(view.own_presence.status, PresenceStatus::Invisible);
				assert!(std::mem::take(&mut view.own_presence_changed));
				view.account_menu.open = true;
				for _ in 0..3 {
					frame(&ctx, &mut view, &mut state, size, vec![]);
				}
				let text = frame(&ctx, &mut view, &mut state, size, vec![]);
				click(
					&ctx,
					&mut view,
					&mut state,
					size,
					locate(&text, "What's on your mind?"),
				);
				assert!(view.account_menu.custom_open);
				// A bounded draft is separate from the value published by the host.
				view.account_menu.draft = "  Synthetic status 🌙  ".into();
				assert!(view.own_presence.custom_status.is_empty());
				// Tall viewport keeps the editor in view; narrow/short mode additionally checks scrolling above.
				let size = vec2(size.x, 900.0);
				for _ in 0..3 {
					frame(&ctx, &mut view, &mut state, size, vec![]);
				}
				let text = frame(&ctx, &mut view, &mut state, size, vec![]);
				click(&ctx, &mut view, &mut state, size, locate(&text, "Apply"));
				assert_eq!(view.own_presence.custom_status, "Synthetic status 🌙");
				assert!(std::mem::take(&mut view.own_presence_changed));
				let text = frame(&ctx, &mut view, &mut state, size, vec![]);
				click(&ctx, &mut view, &mut state, size, locate(&text, "Clear"));
				assert!(view.own_presence.custom_status.is_empty());
				assert!(view.own_presence_changed);
				frame(
					&ctx,
					&mut view,
					&mut state,
					size,
					vec![Event::Key {
						key: egui::Key::Escape,
						physical_key: None,
						pressed: true,
						repeat: false,
						modifiers: egui::Modifiers::NONE,
					}],
				);
				assert!(!view.account_menu.custom_open);
				view.account_menu.open = true;
				view.account_menu.draft = "Old account draft".into();
				state.generation += 1;
				frame(&ctx, &mut view, &mut state, size, vec![]);
				assert!(!view.account_menu.open && view.account_menu.draft.is_empty());
				assert!(view.take_avatar_requests().is_empty());
			}
		}
	}
}
