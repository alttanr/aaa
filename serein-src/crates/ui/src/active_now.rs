//! Serein Mods: Discord's "Active Now" column beside the Friends page. It lists friends in a
//! server voice channel or with a Rich Presence activity, using only state the client already
//! keeps (direct presences and the voice roster); it makes no requests of its own.
//!
//! The card list is cached and rebuilt only when a cheap fingerprint of the friends' presence
//! and voice entries changes; each frame then draws at most `MAX_CARDS` fixed-height cards.
use std::hash::{DefaultHasher, Hash, Hasher};

use client_core::{Command, State};
use egui::{Color32, Rect, RichText, Sense, UiBuilder, Vec2, pos2, vec2};
use model::Id;

use crate::{
	MessagingUi, design,
	icons::{self, Icon},
	profiles, user_menu,
};

/// Discord's column width.
const WIDTH: f32 = 360.0;
/// Narrowest the friends list may get before the column hides, like Discord on small windows.
const MIN_LIST: f32 = 500.0;
const MAX_CARDS: usize = 10;
const PAD: f32 = 12.0;
/// Header avatar and server icon size; also the voice card's friend faces.
const AVATAR: f32 = 32.0;
/// Activity artwork beside the game, track or stream text.
const ART: f32 = 48.0;
const GAP: f32 = 12.0;
const ACTIVITY_CARD: f32 = PAD + AVATAR + GAP + ART + PAD;
const VOICE_CARD: f32 = PAD + AVATAR + GAP + AVATAR + PAD;
const CARD_GAP: f32 = 8.0;
/// Faces drawn on a voice card; a larger group gives its last place to a "+N" count.
const VOICE_FACES: usize = 6;

/// Cached rows of the column, kept beside the friends list cache.
#[derive(Default)]
pub(super) struct ActiveNow {
	key: Option<u64>,
	voice: Vec<VoiceGroup>,
	/// Friends with an activity, by Discord's order (streaming, playing, listening, other).
	activities: Vec<(u8, Id)>,
}

/// Friends sharing one server voice channel.
struct VoiceGroup {
	guild: Id,
	channel: Id,
	friends: Vec<Id>,
	/// A friend there has Go Live on.
	live: bool,
}

/// Discord's order after voice: streaming, playing, listening, then anything else.
fn rank(activity: &model::RichActivity) -> u8 {
	match activity.kind {
		1 => 0,
		0 => 1,
		2 => 2,
		_ => 3,
	}
}

/// The activity a card shows: the highest ranked one, the first listed on ties.
fn best(activities: &[model::RichActivity]) -> Option<&model::RichActivity> {
	activities.iter().min_by_key(|activity| rank(activity))
}

fn display_name(state: &State, user: Id) -> &str {
	state
		.friend(user)
		.map_or("", |user| state.user_display_name(user))
}

/// Changes whenever a friend's status, leading activity or voice spot changes; allocation-free.
fn fingerprint(state: &State) -> u64 {
	let mut hasher = DefaultHasher::new();
	(
		state.generation,
		state.gateway_connected,
		state.cached_startup,
		state.relationship_view(),
		state.friends_known(),
		state.guilds.len(),
	)
		.hash(&mut hasher);
	for presence in &state.direct_presences {
		if state.friend(presence.user).is_some() {
			presence.user.hash(&mut hasher);
			presence.status.hash(&mut hasher);
			best(&presence.activities)
				.map(|activity| (activity.kind, activity.name.as_str()))
				.hash(&mut hasher);
		}
	}
	for entry in &state.voice.roster {
		if state.friend(entry.participant.user).is_some() {
			(
				entry.guild,
				entry.channel,
				entry.participant.user,
				entry.participant.streaming,
			)
				.hash(&mut hasher);
		}
	}
	hasher.finish()
}

impl ActiveNow {
	fn rebuild(&mut self, state: &State) {
		self.voice.clear();
		self.activities.clear();
		// Same visibility rules as the voice badge: known servers and viewable channels only.
		if state.gateway_connected {
			for entry in &state.voice.roster {
				let user = entry.participant.user;
				if state.friend(user).is_none()
					|| !state.guilds.iter().any(|guild| guild.id == entry.guild)
					|| !state.can_view(entry.channel)
				{
					continue;
				}
				match self
					.voice
					.iter_mut()
					.find(|group| group.channel == entry.channel)
				{
					Some(group) => {
						if !group.friends.contains(&user) {
							group.friends.push(user);
						}
						group.live |= entry.participant.streaming;
					}
					None => self.voice.push(VoiceGroup {
						guild: entry.guild,
						channel: entry.channel,
						friends: vec![user],
						live: entry.participant.streaming,
					}),
				}
			}
		}
		for group in &mut self.voice {
			group.friends.sort_unstable_by(|a, b| {
				display_name(state, *a)
					.cmp(display_name(state, *b))
					.then(a.cmp(b))
			});
		}
		self.voice.sort_unstable_by(|a, b| {
			b.friends
				.len()
				.cmp(&a.friends.len())
				.then(a.channel.cmp(&b.channel))
		});
		self.voice.truncate(MAX_CARDS);
		for presence in &state.direct_presences {
			let Some(user) = state.friend(presence.user) else {
				continue;
			};
			// Read through the shared accessor so its connection and relationship gates apply.
			let (status, _, activities, _) = profiles::presence(state, user.id, None);
			if matches!(status, Some("offline" | "invisible")) {
				continue;
			}
			if let Some(activity) = best(activities)
				&& !self.activities.iter().any(|(_, id)| *id == user.id)
			{
				self.activities.push((rank(activity), user.id));
			}
		}
		self.activities.sort_unstable_by(|a, b| {
			a.0.cmp(&b.0)
				.then_with(|| display_name(state, a.1).cmp(display_name(state, b.1)))
				.then(a.1.cmp(&b.1))
		});
		self.activities
			.truncate(MAX_CARDS.saturating_sub(self.voice.len()));
	}
}

/// What a card needs to open profiles and the shared user menu.
struct People<'a> {
	avatars: &'a mut crate::avatars::Avatars,
	profile: &'a mut profiles::ProfileSession,
	action: &'a mut Option<user_menu::Action>,
}
impl People<'_> {
	/// Click opens the profile popout and right-click the user menu, like the friend rows.
	fn bind(
		&mut self,
		ui: &egui::Ui,
		state: &State,
		response: &egui::Response,
		user: &model::User,
	) {
		self.profile.person_click(ui, response, None, user);
		user_menu::show(
			response,
			state,
			user,
			user_menu::Place::Nowhere,
			self.profile,
			self.action,
		);
	}
}

impl MessagingUi {
	/// The right-hand Active Now column, shown only while the Friends page is wide enough.
	pub(super) fn active_now_column(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		commands: &mut Vec<Command>,
	) {
		if ui.available_width() < WIDTH + MIN_LIST {
			return;
		}
		let colors = design::palette(ui);
		let mut open = None;
		let panel = egui::Panel::right("friends-active-now")
			.resizable(false)
			.show_separator_line(false)
			.exact_size(WIDTH)
			.frame(egui::Frame::new().inner_margin(egui::Margin {
				left: 16,
				right: 16,
				top: 16,
				bottom: 8,
			}))
			.show(ui, |ui| {
				open = self.active_now_contents(ui, state);
			});
		ui.painter().vline(
			panel.response.rect.left(),
			panel.response.rect.y_range(),
			egui::Stroke::new(1.0, colors.border),
		);
		// Like a single click on the channel in the sidebar: open the channel, do not join.
		if let Some((guild, channel)) = open
			&& self.server_settings.navigate_away(state)
		{
			self.guild = Some(guild);
			if let Some(command) = state.select(channel) {
				commands.push(command);
			}
		}
	}

	/// Heading, then the cards or Discord's empty state. Returns a voice card's channel to open.
	fn active_now_contents(&mut self, ui: &mut egui::Ui, state: &State) -> Option<(Id, Id)> {
		let colors = design::palette(ui);
		ui.label(design::semibold(ui, "Active Now", 20.0).color(colors.text_strong));
		ui.add_space(16.0);
		let key = fingerprint(state);
		if self.friends.active_now.key != Some(key) {
			self.friends.active_now.rebuild(state);
			self.friends.active_now.key = Some(key);
		}
		let cards = &self.friends.active_now;
		if cards.voice.is_empty() && cards.activities.is_empty() {
			empty(ui);
			return None;
		}
		let now = std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.unwrap_or_default()
			.as_millis() as u64;
		let mut people = People {
			avatars: &mut self.avatars,
			profile: &mut self.profile,
			action: &mut self.user_action,
		};
		let mut open = None;
		let mut repaint: Option<u64> = None;
		egui::ScrollArea::vertical()
			.id_salt("friends-active-now-scroll")
			.auto_shrink([false, false])
			.show(ui, |ui| {
				ui.spacing_mut().item_spacing.y = CARD_GAP;
				for group in &cards.voice {
					let clicked = ui
						.push_id(("active-now-voice", group.channel), |ui| {
							voice_card(ui, state, group, &mut people)
						})
						.inner;
					if clicked {
						open = Some((group.guild, group.channel));
					}
				}
				for (_, user) in &cards.activities {
					let wait = ui
						.push_id(("active-now-activity", *user), |ui| {
							activity_card(ui, state, *user, now, &mut people)
						})
						.inner;
					if let Some(wait) = wait {
						repaint = Some(repaint.map_or(wait, |least| least.min(wait)));
					}
				}
			});
		// Elapsed times read in minutes, so one repaint as the next minute turns is enough.
		if let Some(wait) = repaint {
			ui.ctx()
				.request_repaint_after(std::time::Duration::from_millis(wait.max(1_000)));
		}
		open
	}
}

const EMPTY_BODY: &str = "When a friend starts an activity\u{2014}like playing a game or hanging out on voice\u{2014}we'll show it here!";

/// Discord's empty column.
fn empty(ui: &mut egui::Ui) {
	let colors = design::palette(ui);
	ui.add_space(8.0);
	ui.vertical_centered(|ui| {
		ui.spacing_mut().item_spacing.y = 6.0;
		ui.add(
			egui::Label::new(
				design::semibold(ui, "It's quiet for now...", 16.0).color(colors.text_strong),
			)
			.wrap(),
		);
		ui.add(
			egui::Label::new(
				RichText::new(EMPTY_BODY).size(14.0).color(colors.muted),
			)
			.wrap(),
		);
	});
}

/// Rounded card surface with hover and focus feedback. Returns the card's rect, its click
/// response and the fill drawn, so badges can ring themselves in the card colour.
fn card(ui: &mut egui::Ui, height: f32, label: &str) -> (Rect, egui::Response, Color32) {
	let colors = design::palette(ui);
	let (rect, response) =
		ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
	// The whole card stays lit while the pointer rests on a face or the artwork inside it.
	let hot = response.contains_pointer() || response.has_focus();
	let fill = if hot {
		design::mix(colors.raised, colors.text, 0.06)
	} else {
		colors.raised
	};
	if ui.is_rect_visible(rect) {
		ui.painter().rect_filled(rect, 8, fill);
		if response.has_focus() {
			ui.painter().rect_stroke(
				rect,
				8,
				egui::Stroke::new(2.0, colors.accent),
				egui::StrokeKind::Inside,
			);
		}
	}
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
	let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
	(rect, response, fill)
}

/// Text column laid out top-down inside `rect`, with tight rows like the friend list.
fn text_column(ui: &mut egui::Ui, rect: Rect) -> egui::Ui {
	let mut text = ui.new_child(
		UiBuilder::new()
			.max_rect(rect)
			.layout(egui::Layout::top_down(egui::Align::Min)),
	);
	text.spacing_mut().item_spacing.y = 0.0;
	text.spacing_mut().interact_size.y = 0.0;
	text
}

fn line(ui: &mut egui::Ui, text: RichText) {
	ui.add(egui::Label::new(text).truncate().selectable(false));
}

/// One server voice channel: its server icon, channel and server names, and the friends there.
/// Returns whether the card itself (not a face) was clicked.
fn voice_card(
	ui: &mut egui::Ui,
	state: &State,
	group: &VoiceGroup,
	people: &mut People<'_>,
) -> bool {
	let Some(guild) = state.guild(group.guild) else {
		return false;
	};
	let Some(channel) = state
		.channel(group.channel)
		.filter(|channel| channel.guild == Some(guild.id) && state.can_view(channel.id))
	else {
		return false;
	};
	let colors = design::palette(ui);
	let (rect, response, fill) = card(
		ui,
		VOICE_CARD,
		&format!("Open voice channel {}", channel.name),
	);
	if !ui.is_rect_visible(rect) {
		return response.clicked();
	}
	let icon = Rect::from_min_size(rect.min + Vec2::splat(PAD), Vec2::splat(AVATAR));
	people
		.avatars
		.paint_guild(ui, guild, icon, state.demo, 8);
	let mut right = rect.right() - PAD;
	if group.live {
		let galley = ui.painter().layout_no_wrap(
			"LIVE".to_owned(),
			egui::FontId::new(11.0, design::semibold_family(ui.ctx())),
			Color32::WHITE,
		);
		let pill = Rect::from_min_max(
			pos2(right - galley.size().x - 12.0, icon.center().y - 8.0),
			pos2(right, icon.center().y + 8.0),
		);
		ui.painter().rect_filled(pill, 8, colors.badge_fill());
		ui.painter().galley_with_override_text_color(
			pill.center() - galley.size() / 2.0,
			galley,
			Color32::WHITE,
		);
		right = pill.left() - 8.0;
	}
	let mut text = text_column(
		ui,
		Rect::from_min_max(
			pos2(icon.right() + 10.0, icon.top() - 1.0),
			pos2(right.max(icon.right() + 11.0), icon.bottom() + 1.0),
		),
	);
	text.horizontal(|ui| {
		ui.spacing_mut().item_spacing.x = 4.0;
		icons::inline(ui, Icon::Speaker, 14.0, colors.muted);
		let name = design::semibold(ui, &channel.name, 15.0).color(colors.text_strong);
		line(ui, name);
	});
	line(
		&mut text,
		RichText::new(&guild.name).size(13.0).color(colors.muted),
	);
	let total = group.friends.len();
	let faces = if total > VOICE_FACES {
		VOICE_FACES - 1
	} else {
		total
	};
	let top = icon.bottom() + GAP;
	let mut x = rect.left() + PAD;
	for user in group
		.friends
		.iter()
		.take(faces)
		.filter_map(|id| state.friend(*id))
	{
		let face = Rect::from_min_size(pos2(x, top), Vec2::splat(AVATAR));
		x += AVATAR + 6.0;
		let response = ui
			.interact(face, ui.id().with(("face", user.id)), Sense::click())
			.on_hover_text(state.user_display_name(user))
			.on_hover_cursor(egui::CursorIcon::PointingHand);
		response.widget_info(|| {
			egui::WidgetInfo::labeled(
				egui::Role::Button,
				true,
				format!("View profile for {}", user.name),
			)
		});
		people.avatars.paint_user(ui, user, AVATAR, face, state.demo);
		people.bind(ui, state, &response, user);
	}
	if total > faces {
		let center = pos2(x + AVATAR / 2.0, top + AVATAR / 2.0);
		ui.painter()
			.circle_filled(center, AVATAR / 2.0, design::mix(fill, colors.text, 0.12));
		ui.painter().text(
			center,
			egui::Align2::CENTER_CENTER,
			format!("+{}", total - faces),
			egui::FontId::new(12.0, design::semibold_family(ui.ctx())),
			colors.text,
		);
		x += AVATAR + 6.0;
	}
	// With room beside the faces, name who is there.
	let names = Rect::from_min_max(
		pos2(x + 4.0, top),
		pos2(rect.right() - PAD, top + AVATAR),
	);
	if names.width() >= 48.0 {
		let mut text = String::new();
		for user in group.friends.iter().filter_map(|id| state.friend(*id)).take(3) {
			if !text.is_empty() {
				text.push_str(", ");
			}
			text.push_str(state.user_display_name(user));
		}
		let mut row = ui.new_child(
			UiBuilder::new()
				.max_rect(names)
				.layout(egui::Layout::left_to_right(egui::Align::Center)),
		);
		line(&mut row, RichText::new(text).size(13.0).color(colors.muted));
	}
	response.clicked()
}

/// Header line for an activity, like the profile card: "Playing Minecraft".
fn summary(activity: &model::RichActivity) -> String {
	let verb = crate::i18n::translate_if_key(match activity.kind {
		0 => "profiles-activity-verb-playing",
		1 => "profiles-activity-verb-streaming",
		2 => "profiles-activity-verb-listening-to",
		3 => "profiles-activity-verb-watching",
		5 => "profiles-activity-verb-competing-in",
		_ => "profiles-activity-verb-activity",
	});
	format!("{verb} {}", activity.name)
}

/// Discord-style elapsed time in whole minutes, and the milliseconds until it next changes.
fn elapsed(start: u64, now: u64) -> Option<(String, u64)> {
	let ms = now.checked_sub(start)?;
	let minutes = ms / 60_000;
	let text = match minutes {
		0 => "Just started".to_owned(),
		1..60 => format!("for {minutes}m"),
		_ => format!("for {}h {}m", minutes / 60, minutes % 60),
	};
	Some((text, 60_000 - ms % 60_000))
}

/// Glyph standing in for missing activity artwork.
fn glyph(activity: &model::RichActivity) -> Icon {
	match activity.kind {
		_ if profiles::is_spotify(activity) => Icon::Spotify,
		1 if activity.name.eq_ignore_ascii_case("Twitch") => Icon::Twitch,
		1 if activity.name.eq_ignore_ascii_case("YouTube") => Icon::YouTube,
		1 => Icon::ScreenShare,
		2 => Icon::Headphones,
		3 => Icon::Television,
		_ => Icon::GameController,
	}
}

/// One friend and their leading activity. Returns how long until its elapsed time changes,
/// or `None` when it shows no elapsed time (or nothing was drawn).
fn activity_card(
	ui: &mut egui::Ui,
	state: &State,
	user: Id,
	now: u64,
	people: &mut People<'_>,
) -> Option<u64> {
	let user = state.friend(user)?;
	let (status, _, activities, clients) = profiles::presence(state, user.id, None);
	let activity = best(activities)?;
	let colors = design::palette(ui);
	let name = state.user_display_name(user);
	let heading = summary(activity);
	let (rect, response, fill) = card(ui, ACTIVITY_CARD, &format!("{name}, {heading}"));
	people.bind(ui, state, &response, user);
	let media = matches!(activity.kind, 2 | 3);
	let timer = (!media)
		.then(|| activity.started_at.and_then(|start| elapsed(start, now)))
		.flatten();
	let wait = timer.as_ref().map(|(_, wait)| *wait);
	if !ui.is_rect_visible(rect) {
		return None;
	}
	// Header: avatar with status, name, and what they are doing.
	let avatar = Rect::from_min_size(rect.min + Vec2::splat(PAD), Vec2::splat(AVATAR));
	people.avatars.paint_user(ui, user, AVATAR, avatar, state.demo);
	if let Some(status) = profiles::shown_status(state, user.id, status) {
		profiles::presence_badge(ui, avatar, status, clients, fill);
	}
	let mut text = text_column(
		ui,
		Rect::from_min_max(
			pos2(avatar.right() + 10.0, avatar.top() - 1.0),
			pos2(rect.right() - PAD, avatar.bottom() + 1.0),
		),
	);
	line(
		&mut text,
		design::semibold(ui, name, 15.0).color(colors.text_strong),
	);
	line(
		&mut text,
		RichText::new(&heading).size(13.0).color(colors.muted),
	);
	// Body: artwork, then the game, track or stream and its details.
	let art = Rect::from_min_size(
		pos2(rect.left() + PAD, avatar.bottom() + GAP),
		Vec2::splat(ART),
	);
	match &activity.image {
		Some(image) => {
			let mut art_ui = ui.new_child(UiBuilder::new().max_rect(art));
			let artwork = people.avatars.show_icon(
				&mut art_ui,
				Some(image.key()),
				ART,
				state.demo,
				&activity.name,
			);
			if let Some(caption) = &activity.large_text {
				let _ = artwork.on_hover_text(caption);
			}
		}
		None => {
			ui.painter()
				.rect_filled(art, 8, design::mix(fill, colors.text, 0.08));
			icons::paint(
				ui.painter(),
				glyph(activity),
				art.shrink(12.0),
				if profiles::is_spotify(activity) {
					colors.positive
				} else {
					colors.muted
				},
			);
		}
	}
	// Media and streams lead with the track or stream title; games with the game itself.
	let title = if media || activity.kind == 1 {
		activity.details.as_deref().unwrap_or(&activity.name)
	} else {
		activity.name.as_str()
	};
	let details: [Option<&str>; 2] = if media {
		[activity.state.as_deref(), activity.large_text.as_deref()]
	} else if activity.kind == 1 {
		[activity.state.as_deref(), None]
	} else {
		[activity.details.as_deref(), activity.state.as_deref()]
	};
	let mut body = text_column(
		ui,
		Rect::from_min_max(
			pos2(art.right() + 10.0, art.top()),
			pos2(rect.right() - PAD, art.bottom()),
		),
	);
	line(
		&mut body,
		design::semibold(ui, title, 14.0).color(colors.text),
	);
	// Three rows fit beside the artwork: the timer takes the last one when there is one.
	let rows = if timer.is_some() { 1 } else { 2 };
	for detail in details.into_iter().flatten().take(rows) {
		line(
			&mut body,
			RichText::new(detail).size(12.0).color(colors.muted),
		);
	}
	if let Some((time, _)) = &timer {
		line(
			&mut body,
			RichText::new(time).size(12.0).color(colors.positive),
		);
	}
	wait
}
