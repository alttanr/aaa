//! Serein Mods: Vencord-style features added on top of Serein by the local patcher.
//! Each one is an interface tweak, so the Vencord Tweaks plugin switches it on or off like
//! Serein's own tweaks. Everything lives in this file; the rest of the client only calls in.

use std::time::{Duration, Instant};

use egui::{Color32, Rect, Sense, pos2, vec2};
use extensions::InterfaceTweak;

/// Serein Mods: the folder under `%LOCALAPPDATA%` for the mods' own settings files. The `aaa`
/// build (made with `SEREIN_MODS_AAA` set) keeps everything apart from an installed Serein.
pub(crate) const APP_FOLDER: &str = if option_env!("SEREIN_MODS_AAA").is_some() {
	"aaa"
} else {
	"Serein"
};

const ICON: f32 = 14.0;
const ICON_GAP: f32 = 2.0;

#[derive(Clone, Copy)]
enum Platform {
	Desktop,
	Mobile,
	Web,
	Vr,
}

impl Platform {
	fn label(self) -> &'static str {
		match self {
			Self::Desktop => "Desktop",
			Self::Mobile => "Mobile",
			Self::Web => "Web",
			Self::Vr => "VR",
		}
	}
}

/// PlatformIndicators: the devices someone is online from, when the tweak is on.
fn platforms(
	ctx: &egui::Context,
	status: Option<&str>,
	clients: model::ClientPlatforms,
) -> Vec<Platform> {
	let shown = status.is_some_and(|status| !matches!(status, "offline" | "invisible"))
		&& crate::interface_tweaks::on(ctx, InterfaceTweak::PlatformIndicators);
	if !shown {
		return Vec::new();
	}
	[
		(clients.desktop, Platform::Desktop),
		(clients.mobile, Platform::Mobile),
		(clients.web, Platform::Web),
		(clients.vr, Platform::Vr),
	]
	.into_iter()
	.filter_map(|(on, platform)| on.then_some(platform))
	.collect()
}

/// Width the indicators take after a name, including the gap before them; 0 when hidden.
pub(crate) fn platform_width(
	ui: &egui::Ui,
	status: Option<&str>,
	clients: model::ClientPlatforms,
) -> f32 {
	let count = platforms(ui.ctx(), status, clients).len();
	if count == 0 {
		0.0
	} else {
		ui.spacing().item_spacing.x + count as f32 * ICON + (count - 1) as f32 * ICON_GAP
	}
}

/// Paints one small icon per platform, tinted with the member's status colour.
pub(crate) fn platform_indicators(
	ui: &mut egui::Ui,
	status: Option<&str>,
	clients: model::ClientPlatforms,
) {
	let shown = platforms(ui.ctx(), status, clients);
	let Some(status) = status.filter(|_| !shown.is_empty()) else {
		return;
	};
	let color = crate::profiles::presence_color(status);
	let width = shown.len() as f32 * ICON + (shown.len() - 1) as f32 * ICON_GAP;
	let (rect, _) = ui.allocate_exact_size(vec2(width, ICON), Sense::hover());
	for (index, platform) in shown.into_iter().enumerate() {
		let cell = Rect::from_min_size(
			pos2(rect.min.x + index as f32 * (ICON + ICON_GAP), rect.min.y),
			vec2(ICON, ICON),
		);
		paint_platform(ui.painter(), platform, cell, color);
		ui.interact(
			cell,
			ui.scope_id().with(("serein-mods-platform", index)),
			Sense::hover(),
		)
		.on_hover_text(platform.label());
	}
}

/// The same indicators for a direct-message row, looking the user's presence up first.
pub(crate) fn user_platform_width(
	ui: &egui::Ui,
	state: &client_core::State,
	user: model::Id,
) -> f32 {
	let (status, clients) = user_presence(state, user);
	platform_width(ui, status, clients)
}

pub(crate) fn user_platform_indicators(
	ui: &mut egui::Ui,
	state: &client_core::State,
	user: model::Id,
) {
	let (status, clients) = user_presence(state, user);
	platform_indicators(ui, status, clients);
}

fn user_presence(
	state: &client_core::State,
	user: model::Id,
) -> (Option<&str>, model::ClientPlatforms) {
	let (status, _, _, clients) = crate::profiles::presence(state, user, None);
	(crate::profiles::shown_status(state, user, status), clients)
}

fn paint_platform(painter: &egui::Painter, platform: Platform, cell: Rect, color: Color32) {
	match platform {
		Platform::Mobile => {
			crate::icons::paint(painter, crate::icons::Icon::DeviceMobile, cell, color)
		}
		Platform::Web => crate::icons::paint(painter, crate::icons::Icon::Globe, cell, color),
		Platform::Desktop => {
			// A monitor: screen, neck and foot.
			let screen = Rect::from_min_max(
				cell.min + vec2(1.0, 2.0),
				pos2(cell.max.x - 1.0, cell.min.y + cell.height() * 0.68),
			);
			painter.rect_filled(screen, 2.0, color);
			let neck =
				Rect::from_center_size(pos2(cell.center().x, screen.max.y + 1.5), vec2(2.0, 3.0));
			painter.rect_filled(neck, 0.0, color);
			let foot = Rect::from_center_size(
				pos2(cell.center().x, cell.max.y - 1.5),
				vec2(cell.width() * 0.55, 1.6),
			);
			painter.rect_filled(foot, 0.8, color);
		}
		Platform::Vr => {
			// A headset: a rounded visor with a strap line.
			let visor = Rect::from_center_size(
				cell.center(),
				vec2(cell.width() - 1.0, cell.height() * 0.55),
			);
			painter.rect_filled(visor, 3.0, color);
			painter.hline(
				cell.x_range(),
				visor.min.y + 1.0,
				egui::Stroke::new(1.0, color),
			);
		}
	}
}

/// CallTimer: "Voice Connected · 01:02:03" while connected, when the tweak is on.
pub(crate) fn call_title(
	ui: &egui::Ui,
	title: &str,
	connected: bool,
	connected_at: Option<Instant>,
) -> String {
	let Some(start) = connected_at
		.filter(|_| connected && crate::interface_tweaks::on(ui.ctx(), InterfaceTweak::CallTimer))
	else {
		return title.to_owned();
	};
	let elapsed = start.elapsed();
	// Repaint as the next second ticks over, not every frame.
	ui.ctx().request_repaint_after(Duration::from_millis(
		1000 - u64::from(elapsed.subsec_millis()),
	));
	let seconds = elapsed.as_secs();
	format!(
		"{title} · {:02}:{:02}:{:02}",
		seconds / 3600,
		seconds / 60 % 60,
		seconds % 60
	)
}

// ---- PlatformIndicators in chat ----------------------------------------------------------------

fn message_presence<'a>(
	state: &'a client_core::State,
	message: &model::Message,
) -> (Option<&'a str>, model::ClientPlatforms) {
	let guild = state.channel(message.channel).and_then(|channel| channel.guild);
	let (status, _, _, clients) = crate::profiles::presence(state, message.author.id, guild);
	(
		crate::profiles::shown_status(state, message.author.id, status),
		clients,
	)
}

/// Room to reserve after a message author's name for their platform icons.
pub(crate) fn message_platform_width(
	ui: &egui::Ui,
	state: &client_core::State,
	message: &model::Message,
) -> f32 {
	let (status, clients) = message_presence(state, message);
	platform_width(ui, status, clients)
}

/// Platform icons after a message author's name in the chat header.
pub(crate) fn message_platform_indicators(
	ui: &mut egui::Ui,
	state: &client_core::State,
	message: &model::Message,
) {
	let (status, clients) = message_presence(state, message);
	platform_indicators(ui, status, clients);
}

// ---- RelationshipNotifier ----------------------------------------------------------------------

/// What the account had last time the client's data changed, plus what the user removed
/// themselves (so their own actions don't raise an alert).
#[derive(Clone, Default)]
struct Relationships {
	account: Option<model::Id>,
	revision: u64,
	friends: std::collections::BTreeMap<model::Id, String>,
	guilds: std::collections::BTreeMap<model::Id, String>,
	groups: std::collections::BTreeMap<model::Id, String>,
	own: std::collections::BTreeMap<model::Id, Instant>,
}

const RELATIONSHIPS: &str = "serein-mods-relationships";
/// How long after your own remove/leave/block a matching removal is treated as yours.
const OWN_ACTION_WINDOW: Duration = Duration::from_secs(120);
/// More removals than this at once is a resync (reconnect, logout), not people leaving.
const MASS_CHANGE: usize = 3;

/// RelationshipNotifier: alerts when a friend removes you, or you are removed from a server
/// or group DM. Runs once per frame on the commands the frame produced and the current state.
fn relationships(
	ctx: &egui::Context,
	state: &client_core::State,
	commands: &[client_core::Command],
	toasts: &mut crate::toasts::Toasts,
) {
	use client_core::{Command, group_actions, server_actions, user_actions};
	let id = egui::Id::unique(RELATIONSHIPS);
	let mut seen: Relationships = ctx.data_mut(|data| data.get_temp(id)).unwrap_or_default();
	let now = Instant::now();
	for command in commands {
		let removed = match command {
			Command::UserAction {
				action: user_actions::Action::ProfileFriend {
					user,
					friend: false,
				},
				..
			}
			| Command::UserAction {
				action: user_actions::Action::Block {
					user,
					blocked: true,
				},
				..
			} => Some(*user),
			Command::ServerAction {
				action: server_actions::Action::Leave(guild) | server_actions::Action::Delete(guild),
				..
			} => Some(*guild),
			Command::GroupAction {
				action: group_actions::Action::Leave(channel),
				..
			} => Some(*channel),
			_ => None,
		};
		if let Some(removed) = removed {
			seen.own.insert(removed, now);
		}
	}
	seen.own
		.retain(|_, at| now.duration_since(*at) < OWN_ACTION_WINDOW);

	let account = state.user.as_ref().map(|user| user.id);
	let current = state.gateway_connected && !state.demo && account.is_some();
	if current && (seen.revision != state.revision || seen.account != account) {
		let friends = if state.friends_known() {
			state
				.friends()
				.map(|user| (user.id, user.name.clone()))
				.collect()
		} else {
			seen.friends.clone()
		};
		let guilds = state
			.guilds
			.iter()
			.map(|guild| (guild.id, guild.name.clone()))
			.collect();
		let groups = state
			.channels
			.iter()
			.filter(|channel| channel.guild.is_none() && channel.kind == 3)
			.map(|channel| (channel.id, state.conversation_name(channel).to_owned()))
			.collect();
		let alerts = crate::interface_tweaks::on(ctx, InterfaceTweak::RelationshipNotifier)
			&& seen.account == account;
		if alerts {
			let mut notes = Vec::new();
			for (before, after, text) in [
				(&seen.friends, &friends, "{} removed you as a friend"),
				(&seen.guilds, &guilds, "You are no longer in the server {}"),
				(&seen.groups, &groups, "You were removed from the group {}"),
			] {
				let gone: Vec<_> = before
					.iter()
					.filter(|(id, _)| !after.contains_key(*id) && !seen.own.contains_key(*id))
					.collect();
				if gone.len() <= MASS_CHANGE {
					notes.extend(gone.into_iter().map(|(_, name)| text.replace("{}", name)));
				}
			}
			for note in notes {
				toasts.push(crate::design::Level::Warning, note);
			}
		}
		seen.account = account;
		seen.revision = state.revision;
		seen.friends = friends;
		seen.guilds = guilds;
		seen.groups = groups;
	}
	ctx.data_mut(|data| data.insert_temp(id, seen));
}

// ---- Shared state for the network mods -----------------------------------------------------------

use client_core::mods_bridge::{
	self, AutoModRule, GuildBan, GuildBoostInfo, Playback, Repeat, Request, Response,
	ScheduledEvent, Session, SpotifyCommand,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, Mutex, MutexGuard};

#[derive(Default)]
enum Voice {
	#[default]
	Idle,
	Starting,
	Recording(Instant, model::Id),
	Sending,
}

#[derive(Default)]
struct Mods {
	window_open: bool,
	account: Option<model::Id>,
	// BetterSessions
	sessions: Option<Result<Vec<Session>, String>>,
	sessions_checked: Option<Instant>,
	known_sessions: Option<BTreeSet<String>>,
	session_names: BTreeMap<String, String>,
	renaming: Option<(String, String)>,
	// Spotify
	share_on: bool,
	spotify: Option<Playback>,
	spotify_at: Option<Instant>,
	spotify_polled: Option<Instant>,
	spotify_error: Option<String>,
	spotify_art: Option<(String, egui::TextureHandle)>,
	// Decor
	decor_users: BTreeMap<model::Id, (Option<String>, Instant)>,
	decor_wanted: BTreeSet<model::Id>,
	decor_inflight: Option<Instant>,
	decor_textures: BTreeMap<String, Option<egui::TextureHandle>>,
	// VoiceMessages
	voice: Voice,
	// Server Bans, AutoMod, Boosts, Events
	bans: BTreeMap<model::Id, Result<Vec<GuildBan>, String>>,
	bans_loading: BTreeSet<model::Id>,
	ban_search: String,
	automod: BTreeMap<model::Id, Result<Vec<AutoModRule>, String>>,
	automod_loading: BTreeSet<model::Id>,
	automod_name: String,
	automod_keywords: String,
	boosts: BTreeMap<model::Id, Result<GuildBoostInfo, String>>,
	boosts_loading: BTreeSet<model::Id>,
	events: BTreeMap<model::Id, Result<Vec<ScheduledEvent>, String>>,
	events_loading: BTreeSet<model::Id>,
	active_guild: Option<model::Id>,
	/// Whether this account may delete the active server's events.
	manage_events: bool,
	/// An action waiting for the owner to confirm it.
	confirm: Option<Confirm>,
}

/// A request sent only once its question is confirmed.
pub(crate) struct Confirm {
	pub title: &'static str,
	pub message: String,
	pub action: &'static str,
	pub request: Request,
}

/// Asks before sending `confirm`'s request.
pub(crate) fn ask(confirm: Confirm) {
	mods().confirm = Some(confirm);
}

fn show_confirm(mods: &mut Mods, ctx: &egui::Context) {
	let Some(confirm) = &mods.confirm else {
		return;
	};
	let choice = crate::dialog::Confirm::new(
		"pheme-mods-confirm",
		confirm.title,
		confirm.message.as_str(),
	)
	.danger()
	.confirm_label(confirm.action)
	.show(ctx);
	if let Some(choice) = choice
		&& let Some(confirm) = mods.confirm.take()
		&& choice == crate::dialog::Choice::Confirmed
	{
		mods_bridge::request(confirm.request);
	}
}

static MODS: LazyLock<Mutex<Mods>> = LazyLock::new(Default::default);

fn mods() -> MutexGuard<'static, Mods> {
	MODS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn tweak(ctx: &egui::Context, tweak: InterfaceTweak) -> bool {
	crate::interface_tweaks::on(ctx, tweak)
}

const SPOTIFY_PLAYING_POLL: Duration = Duration::from_secs(5);
const SPOTIFY_IDLE_POLL: Duration = Duration::from_secs(20);
/// Spotify unlinked or refusing: check rarely instead of every poll.
const SPOTIFY_ERROR_POLL: Duration = Duration::from_secs(5 * 60);
const SESSIONS_CHECK: Duration = Duration::from_secs(10 * 60);
const DECOR_REFRESH: Duration = Duration::from_secs(30 * 60);
const DECOR_BATCH: usize = 100;

/// Per-frame hook from `MessagingUi::show`: RelationshipNotifier, replies from the network
/// worker, background polling and the Serein Mods window (Ctrl+Shift+F9).
pub(crate) fn frame(
	ctx: &egui::Context,
	state: &client_core::State,
	commands: &[client_core::Command],
	toasts: &mut crate::toasts::Toasts,
) {
	crate::streamer_mode::frame(ctx, state, toasts);
	relationships(ctx, state, commands, toasts);
	let mut mods = mods();
	for response in mods_bridge::take_responses() {
		apply(&mut mods, ctx, response, toasts);
	}
	let now = Instant::now();
	let account = state.user.as_ref().map(|user| user.id);
	mods.active_guild = state
		.selected
		.and_then(|id| state.channel(id))
		.and_then(|c| c.guild);
	mods.manage_events = mods.active_guild.is_some_and(|guild| {
		state.guild_permission(guild, model::permissions::MANAGE_EVENTS)
	});
	if mods.account != account {
		mods.account = account;
		mods.confirm = None;
		mods.known_sessions = None;
		mods.sessions = None;
		mods.sessions_checked = None;
	}
	show_confirm(&mut mods, ctx);
	let online = state.gateway_connected && !state.demo;
	mods.share_on = tweak(ctx, InterfaceTweak::SpotifyShareCommands);
	let controls = tweak(ctx, InterfaceTweak::SpotifyControls);
	if online && (controls || mods.share_on) {
		let every = if mods.spotify_error.is_some() {
			SPOTIFY_ERROR_POLL
		} else if mods.spotify.as_ref().is_some_and(|p| p.playing) {
			SPOTIFY_PLAYING_POLL
		} else {
			SPOTIFY_IDLE_POLL
		};
		if mods.spotify_polled.is_none_or(|at| now.duration_since(at) >= every) {
			mods_bridge::request(Request::SpotifyState);
			mods.spotify_polled = Some(now);
		}
		ctx.request_repaint_after(every);
	}
	if online && tweak(ctx, InterfaceTweak::BetterSessions) {
		if mods.sessions_checked.is_none_or(|at| now.duration_since(at) >= SESSIONS_CHECK) {
			mods_bridge::request(Request::Sessions);
			mods.sessions_checked = Some(now);
		}
		ctx.request_repaint_after(SESSIONS_CHECK);
	}
	if tweak(ctx, InterfaceTweak::Decor) && !state.demo {
		if mods
			.decor_inflight
			.is_some_and(|at| now.duration_since(at) > Duration::from_secs(30))
		{
			mods.decor_inflight = None;
		}
		if mods.decor_inflight.is_none() && !mods.decor_wanted.is_empty() {
			let batch: Vec<_> = mods.decor_wanted.iter().copied().take(DECOR_BATCH).collect();
			for id in &batch {
				mods.decor_wanted.remove(id);
			}
			mods_bridge::request(Request::DecorUsers(batch));
			mods.decor_inflight = Some(now);
		}
	}
	if ctx.input_mut(|input| {
		input.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::F9)
	}) {
		mods.window_open = !mods.window_open;
		if mods.window_open && mods.sessions.is_none() {
			mods_bridge::request(Request::Sessions);
		}
	}
	if mods.window_open {
		window(&mut mods, ctx);
	}
}

fn texture(ctx: &egui::Context, name: &str, image: &mods_bridge::Image) -> Option<egui::TextureHandle> {
	if image.rgba.len() != image.width * image.height * 4 || image.width == 0 {
		return None;
	}
	Some(ctx.load_texture(
		name,
		egui::ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.rgba),
		egui::TextureOptions::LINEAR,
	))
}

fn apply(mods: &mut Mods, ctx: &egui::Context, response: Response, toasts: &mut crate::toasts::Toasts) {
	use crate::design::Level;
	match response {
		Response::Sessions(Ok(list)) => {
			if mods.known_sessions.is_none() {
				let (known, names) = load_sessions(mods.account);
				mods.known_sessions = Some(known);
				mods.session_names = names;
			}
			let Some(known) = mods.known_sessions.as_mut() else {
				return;
			};
			// The first check only learns the devices; later ones report new logins.
			if !known.is_empty() && tweak(ctx, InterfaceTweak::BetterSessions) {
				for session in list.iter().filter(|s| !known.contains(&s.id_hash)) {
					toasts.push(
						Level::Warning,
						format!("New login on your account: {}", describe_session(session)),
					);
				}
			}
			*known = list.iter().map(|s| s.id_hash.clone()).collect();
			save_sessions(mods.account, known, &mods.session_names);
			mods.sessions = Some(Ok(list));
		}
		Response::Sessions(Err(error)) => mods.sessions = Some(Err(error)),
		Response::LoggedOut(result) => {
			match result {
				Ok(()) => toasts.push(Level::Success, "Logged that device out"),
				Err(error) => toasts.push(Level::Error, format!("Could not log out: {error}")),
			}
			mods_bridge::request(Request::Sessions);
		}
		Response::Spotify(Ok(playback)) => {
			mods.spotify = playback;
			mods.spotify_at = Some(Instant::now());
			mods.spotify_error = None;
		}
		Response::Spotify(Err(error)) => {
			mods.spotify = None;
			mods.spotify_error = Some(error);
		}
		Response::SpotifyDone(Ok(())) => {
			// Read the new state in about a second.
			mods.spotify_polled = Instant::now().checked_sub(SPOTIFY_PLAYING_POLL - Duration::from_secs(1));
		}
		Response::SpotifyDone(Err(error)) => toasts.push(Level::Warning, error),
		Response::SpotifyArt(url, image) => {
			if let Some(handle) = texture(ctx, "serein-mods-spotify-art", &image) {
				mods.spotify_art = Some((url, handle));
			}
		}
		Response::DecorUsers(found) => {
			let now = Instant::now();
			for (user, hash) in found {
				mods.decor_users.insert(user, (hash, now));
			}
			mods.decor_inflight = None;
		}
		Response::DecorImage(hash, image) => {
			let handle = image.and_then(|image| texture(ctx, &format!("serein-mods-decor-{hash}"), &image));
			mods.decor_textures.insert(hash, handle);
		}
		Response::VoiceStarted(Ok(())) => {
			if let Voice::Starting = mods.voice {
				mods.voice = Voice::Recording(Instant::now(), mods_voice_channel(mods));
			}
		}
		Response::VoiceStarted(Err(error)) => {
			mods.voice = Voice::Idle;
			toasts.push(Level::Error, error);
		}
		Response::VoiceSent(result) => {
			mods.voice = Voice::Idle;
			match result {
				Ok(()) => toasts.push(Level::Success, "Voice message sent"),
				Err(error) => toasts.push(Level::Error, format!("Voice message not sent: {error}")),
			}
		}
		Response::GuildBans(guild, res) => {
			mods.bans_loading.remove(&guild);
			mods.bans.insert(guild, res);
		}
		Response::Unbanned(guild, user, res) => match res {
			Ok(()) => {
				if let Some(Ok(list)) = mods.bans.get_mut(&guild) {
					list.retain(|b| b.user_id != user);
				}
				toasts.push(Level::Success, "User unbanned");
			}
			Err(error) => toasts.push(Level::Error, format!("Could not unban: {error}")),
		},
		Response::AutoModRules(guild, res) => {
			mods.automod_loading.remove(&guild);
			mods.automod.insert(guild, res);
		}
		Response::AutoModDone(guild, res) => {
			match res {
				Ok(()) => toasts.push(Level::Success, "AutoMod updated"),
				Err(error) => toasts.push(Level::Error, format!("AutoMod failed: {error}")),
			}
			mods.automod_loading.insert(guild);
			mods_bridge::request(Request::AutoModRules(guild));
		}
		Response::GuildBoosts(guild, res) => {
			mods.boosts_loading.remove(&guild);
			mods.boosts.insert(guild, res);
		}
		Response::BoostDone(guild, res) => {
			match res {
				Ok(()) => toasts.push(Level::Success, "Server Boost updated"),
				Err(error) => toasts.push(Level::Error, format!("Boost failed: {error}")),
			}
			mods.boosts_loading.insert(guild);
			mods_bridge::request(Request::GuildBoosts(guild));
		}
		Response::ScheduledEvents(guild, res) => {
			mods.events_loading.remove(&guild);
			mods.events.insert(guild, res);
		}
		Response::EventDone(guild, res) => {
			match res {
				Ok(()) => toasts.push(Level::Success, "Event updated"),
				Err(error) => toasts.push(Level::Error, format!("Event failed: {error}")),
			}
			mods.events_loading.insert(guild);
			mods_bridge::request(Request::ScheduledEvents(guild));
		}
		Response::ProfileExtrasSaved(res) => match res {
			Ok(()) => toasts.push(Level::Success, "Profile banner / theme saved"),
			Err(error) => toasts.push(Level::Error, format!("Profile update failed: {error}")),
		},
	}
}

// ---- BetterSessions ----------------------------------------------------------------------------

fn sessions_file(account: Option<model::Id>) -> Option<std::path::PathBuf> {
	let account = account?;
	let base = std::env::var_os("LOCALAPPDATA")
		.map(std::path::PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".local/share")))?;
	Some(base.join(crate::mods::APP_FOLDER).join("serein-mods").join(format!("sessions-{}.txt", account.0)))
}

/// Known device hashes and the names given to them, one per line.
fn load_sessions(account: Option<model::Id>) -> (BTreeSet<String>, BTreeMap<String, String>) {
	let mut known = BTreeSet::new();
	let mut names = BTreeMap::new();
	if let Some(text) = sessions_file(account).and_then(|path| std::fs::read_to_string(path).ok()) {
		for line in text.lines().take(1000) {
			let mut parts = line.splitn(3, '\t');
			match (parts.next(), parts.next(), parts.next()) {
				(Some("known"), Some(hash), None) => {
					known.insert(hash.to_owned());
				}
				(Some("name"), Some(hash), Some(name)) => {
					names.insert(hash.to_owned(), name.to_owned());
				}
				_ => {}
			}
		}
	}
	(known, names)
}

fn save_sessions(account: Option<model::Id>, known: &BTreeSet<String>, names: &BTreeMap<String, String>) {
	let Some(path) = sessions_file(account) else {
		return;
	};
	let mut text = String::new();
	for hash in known {
		text.push_str(&format!("known\t{hash}\n"));
	}
	for (hash, name) in names {
		let name: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
		text.push_str(&format!("name\t{hash}\t{name}\n"));
	}
	if let Ok(existing) = std::fs::read_to_string(&path) {
		for line in existing.lines() {
			if line.starts_with("last_voice\t") {
				text.push_str(line);
				text.push('\n');
				break;
			}
		}
	}
	if let Some(parent) = path.parent() {
		let _ = std::fs::create_dir_all(parent);
	}
	let _ = std::fs::write(path, text);
}

fn describe_session(session: &Session) -> String {
	[session.os.as_str(), session.platform.as_str(), session.location.as_str()]
		.into_iter()
		.filter(|part| !part.is_empty())
		.collect::<Vec<_>>()
		.join(" · ")
}

/// Discord's "2026-12-06T14:30:00.123+00:00" as "2026-12-06 14:30 UTC".
fn session_time(iso: &str) -> String {
	match (iso.get(..10), iso.get(11..16)) {
		(Some(date), Some(time)) => format!("{date} {time} UTC"),
		_ => iso.to_owned(),
	}
}

fn window(mods: &mut Mods, ctx: &egui::Context) {
	let mut open = true;
	egui::Window::new("Pheme Mods")
		.open(&mut open)
		.default_width(460.0)
		.collapsible(false)
		.show(ctx, |ui| {
			ui.label("Ctrl+Shift+F9 opens and closes this window.");
			ui.separator();
			crate::streamer_mode::settings_ui(ui);
			ui.separator();
			ui.horizontal(|ui| {
				ui.strong("Devices (BetterSessions)");
				if ui.button("Refresh").clicked() {
					mods_bridge::request(Request::Sessions);
				}
			});
			let sessions = match &mods.sessions {
				None => {
					ui.label("Loading…");
					return;
				}
				Some(Err(error)) => {
					ui.label(format!("Could not load devices: {error}"));
					return;
				}
				Some(Ok(list)) => list.clone(),
			};
			let mut save = false;
			egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
				for session in &sessions {
					ui.group(|ui| {
						ui.set_width(ui.available_width());
						let named = mods.session_names.get(&session.id_hash).cloned();
						ui.strong(named.clone().unwrap_or_else(|| describe_session(session)));
						if named.is_some() {
							ui.label(describe_session(session));
						}
						ui.label(format!("Last used {}", session_time(&session.last_used)));
						ui.horizontal(|ui| {
							match &mut mods.renaming {
								Some((hash, text)) if *hash == session.id_hash => {
									ui.text_edit_singleline(text);
									if ui.button("Save name").clicked() {
										let text = text.trim().to_owned();
										if text.is_empty() {
											mods.session_names.remove(&session.id_hash);
										} else {
											mods.session_names.insert(session.id_hash.clone(), text);
										}
										mods.renaming = None;
										save = true;
									}
								}
								_ => {
									if ui.button("Rename").clicked() {
										mods.renaming = Some((session.id_hash.clone(), named.unwrap_or_default()));
									}
								}
							}
						});
					});
				}
			});
			if save && let Some(known) = &mods.known_sessions {
				save_sessions(mods.account, known, &mods.session_names);
			}
			ui.label(
				"To log a device out, use Discord's own Devices settings: Discord can ask for 				 your password or 2FA code there, which Pheme can't answer.",
			);
			if let Some(guild) = mods.active_guild {
				ui.separator();
				let manage = mods.manage_events;
				show_events_section(ui, mods, guild, manage);
			}
		});
	mods.window_open = open;
}

// ---- SpotifyControls -----------------------------------------------------------------------------

fn clock(ms: u64) -> String {
	let seconds = ms / 1000;
	format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlayerButton {
	Shuffle,
	Previous,
	PlayPause,
	Next,
	Repeat,
}

/// Player glyphs drawn from shapes, so they never depend on a font having media symbols.
fn paint_player_icon(
	painter: &egui::Painter,
	button: PlayerButton,
	r: Rect,
	color: Color32,
	playing: bool,
	repeat: Repeat,
) {
	let stroke = egui::Stroke::new(1.6, color);
	let triangle = |points: Vec<egui::Pos2>| {
		painter.add(egui::Shape::convex_polygon(points, color, egui::Stroke::NONE));
	};
	match button {
		PlayerButton::PlayPause if playing => {
			let w = r.width() * 0.3;
			painter.rect_filled(Rect::from_min_size(r.min, vec2(w, r.height())), 1, color);
			painter.rect_filled(
				Rect::from_min_size(pos2(r.right() - w, r.top()), vec2(w, r.height())),
				1,
				color,
			);
		}
		PlayerButton::PlayPause => {
			triangle(vec![r.left_top() + vec2(1.5, 0.0), r.left_bottom() + vec2(1.5, 0.0), r.right_center()]);
		}
		PlayerButton::Previous => {
			painter.rect_filled(Rect::from_min_size(r.min, vec2(2.0, r.height())), 0, color);
			triangle(vec![r.right_top(), r.right_bottom(), pos2(r.left() + 2.0, r.center().y)]);
		}
		PlayerButton::Next => {
			triangle(vec![r.left_top(), pos2(r.right() - 2.0, r.center().y), r.left_bottom()]);
			painter.rect_filled(Rect::from_min_size(pos2(r.right() - 2.0, r.top()), vec2(2.0, r.height())), 0, color);
		}
		PlayerButton::Shuffle => {
			painter.line_segment([r.left_bottom(), r.right_top()], stroke);
			painter.line_segment([r.left_top(), r.right_bottom()], stroke);
			for (tip, dy) in [(r.right_top(), 1.0), (r.right_bottom(), -1.0)] {
				painter.line_segment([tip, tip + vec2(-4.0, 0.0)], stroke);
				painter.line_segment([tip, tip + vec2(0.0, 4.0 * dy)], stroke);
			}
		}
		PlayerButton::Repeat => {
			let loop_rect = r.shrink2(vec2(0.0, 2.0));
			painter.rect_stroke(loop_rect, 3, stroke, egui::StrokeKind::Middle);
			let tip = loop_rect.right_top() + vec2(-3.0, 0.0);
			triangle(vec![tip + vec2(-3.5, -3.0), tip + vec2(-3.5, 3.0), tip + vec2(1.0, 0.0)]);
			if repeat == Repeat::Track {
				painter.text(
					loop_rect.center(),
					egui::Align2::CENTER_CENTER,
					"1",
					egui::FontId::proportional(8.0),
					color,
				);
			}
		}
	}
}

/// A small player above the account panel while something plays on the linked Spotify account.
pub(crate) fn spotify_player(ui: &mut egui::Ui) {
	if !tweak(ui.ctx(), InterfaceTweak::SpotifyControls) {
		return;
	}
	let mut mods = mods();
	let colors = crate::design::palette(ui);
	let Some(playback) = mods.spotify.clone() else {
		if let Some(error) = &mods.spotify_error {
			egui::Frame::new()
				.inner_margin(egui::Margin::symmetric(8, 4))
				.show(ui, |ui| {
					ui.add(
						egui::Label::new(egui::RichText::new(format!("Spotify: {error}")).size(11.0).color(colors.muted))
							.truncate(),
					);
				});
		}
		return;
	};
	let elapsed = mods
		.spotify_at
		.filter(|_| playback.playing)
		.map_or(0, |at| at.elapsed().as_millis() as u64);
	let position = (playback.progress_ms + elapsed).min(playback.duration_ms);
	let mut command = None;
	egui::Frame::new()
		.inner_margin(egui::Margin::symmetric(8, 6))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			ui.horizontal(|ui| {
				ui.spacing_mut().item_spacing.x = 8.0;
				let art = mods
					.spotify_art
					.as_ref()
					.filter(|(url, _)| Some(url) == playback.art_url.as_ref())
					.map(|(_, handle)| handle.id());
				let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
				match art {
					Some(id) => {
						ui.painter().image(
							id,
							rect,
							Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
							Color32::WHITE,
						);
					}
					None => {
						ui.painter().rect_filled(rect, 4, colors.base);
					}
				}
				ui.vertical(|ui| {
					ui.spacing_mut().item_spacing.y = 0.0;
					let title = ui.add(
						egui::Label::new(crate::design::semibold(ui, &playback.track, 13.0).color(colors.text))
							.truncate()
							.sense(Sense::click()),
					);
					if title.clicked()
						&& let Some(url) = &playback.track_url
					{
						ui.ctx().open_url(egui::OpenUrl::new_tab(url));
					}
					ui.add(
						egui::Label::new(egui::RichText::new(&playback.artists).size(12.0).color(colors.muted))
							.truncate(),
					);
				});
			});
			ui.add_space(4.0);
			let (bar, response) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::click());
			ui.painter().rect_filled(bar, 2, colors.base);
			let fraction = if playback.duration_ms == 0 {
				0.0
			} else {
				position as f32 / playback.duration_ms as f32
			};
			let mut filled = bar;
			filled.set_width(bar.width() * fraction.clamp(0.0, 1.0));
			ui.painter().rect_filled(filled, 2, colors.positive);
			if response.clicked()
				&& let Some(pointer) = response.interact_pointer_pos()
			{
				let at = ((pointer.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
				command = Some(SpotifyCommand::Seek((at * playback.duration_ms as f32) as u64));
			}
			// Discord/Vencord player: times under the seek bar, then five evenly spaced icons.
			// Fixed sizes, so the row never widens the account panel.
			let (times, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
			let painter = ui.painter().clone();
			let small = egui::FontId::proportional(11.0);
			painter.text(times.left_center(), egui::Align2::LEFT_CENTER, clock(position), small.clone(), colors.muted);
			painter.text(
				times.right_center(),
				egui::Align2::RIGHT_CENTER,
				clock(playback.duration_ms),
				small,
				colors.muted,
			);
			let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
			let slot = row.width() / 5.0;
			let buttons = [
				(PlayerButton::Shuffle, "Shuffle"),
				(PlayerButton::Previous, "Previous"),
				(PlayerButton::PlayPause, if playback.playing { "Pause" } else { "Play" }),
				(PlayerButton::Next, "Next"),
				(PlayerButton::Repeat, match playback.repeat {
					Repeat::Off => "Enable repeat",
					Repeat::Context => "Enable repeat one",
					Repeat::Track => "Disable repeat",
				}),
			];
			for (index, (button, label)) in buttons.into_iter().enumerate() {
				let center = pos2(row.left() + slot * (index as f32 + 0.5), row.center().y);
				let rect = Rect::from_center_size(center, vec2(28.0, 28.0));
				let response = ui
					.interact(rect, ui.id().with(("serein-mods-spotify", index)), Sense::click())
					.on_hover_text(label);
				if response.hovered() {
					painter.rect_filled(rect, 6, colors.hover);
				}
				let active = match button {
					PlayerButton::Shuffle => playback.shuffle,
					PlayerButton::Repeat => playback.repeat != Repeat::Off,
					_ => false,
				};
				let color = if active {
					colors.positive
				} else if response.hovered() || button == PlayerButton::PlayPause {
					colors.text_strong
				} else {
					colors.muted
				};
				paint_player_icon(&painter, button, rect.shrink(7.0), color, playback.playing, playback.repeat);
				if response.clicked() {
					command = Some(match button {
						PlayerButton::Shuffle => SpotifyCommand::Shuffle(!playback.shuffle),
						PlayerButton::Previous => SpotifyCommand::Previous,
						PlayerButton::PlayPause => {
							if playback.playing {
								SpotifyCommand::Pause
							} else {
								SpotifyCommand::Play
							}
						}
						PlayerButton::Next => SpotifyCommand::Next,
						PlayerButton::Repeat => SpotifyCommand::Repeat(match playback.repeat {
							Repeat::Off => Repeat::Context,
							Repeat::Context => Repeat::Track,
							Repeat::Track => Repeat::Off,
						}),
					});
				}
			}
		});
	let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
	ui.painter().rect_filled(line, 0, colors.border);
	if let Some(command) = command {
		mods_bridge::request(Request::Spotify(command));
		if let (Some(current), SpotifyCommand::Play | SpotifyCommand::Pause) = (mods.spotify.as_mut(), command) {
			current.playing = command == SpotifyCommand::Play;
			current.progress_ms = position;
			mods.spotify_at = Some(Instant::now());
		}
	}
	if playback.playing {
		ui.ctx().request_repaint_after(Duration::from_millis(1000));
	}
}

// ---- SpotifyShareCommands ------------------------------------------------------------------------

/// Whether `/track`, `/album` and `/artist` are Serein's (otherwise bots may own those names).
pub(crate) fn share_enabled() -> bool {
	mods().share_on
}

/// The link `/track`, `/album` or `/artist` sends.
pub(crate) fn spotify_link(kind: &str) -> Result<String, &'static str> {
	let mods = mods();
	if !mods.share_on {
		return Err("Turn on SpotifyShareCommands in Vencord Tweaks first.");
	}
	let Some(playback) = &mods.spotify else {
		return Err(if mods.spotify_error.is_some() {
			"Spotify isn't reachable; check it's linked in Discord's Connections settings."
		} else {
			"Nothing is playing on the Spotify account linked to Discord."
		});
	};
	match kind {
		"track" => playback.track_url.clone(),
		"album" => playback.album_url.clone(),
		_ => playback.artist_url.clone(),
	}
	.ok_or("Spotify gave no link for that.")
}

// ---- Decor ---------------------------------------------------------------------------------------

/// Draws a user's Decor decoration when they have no Discord one. `size` is the decoration's side.
pub(crate) fn decor_paint(ui: &egui::Ui, user: model::Id, avatar: Rect, size: f32) {
	if !tweak(ui.ctx(), InterfaceTweak::Decor) {
		return;
	}
	let mut mods = mods();
	let hash = match mods.decor_users.get(&user) {
		None => {
			mods.decor_wanted.insert(user);
			return;
		}
		Some((hash, at)) => {
			if at.elapsed() > DECOR_REFRESH {
				mods.decor_users.remove(&user);
				mods.decor_wanted.insert(user);
				return;
			}
			match hash {
				Some(hash) => hash.clone(),
				None => return,
			}
		}
	};
	match mods.decor_textures.get(&hash) {
		Some(Some(handle)) => {
			ui.painter().image(
				handle.id(),
				Rect::from_center_size(avatar.center(), vec2(size, size)),
				Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
				Color32::WHITE,
			);
		}
		Some(None) => {}
		None => {
			mods.decor_textures.insert(hash.clone(), None);
			mods_bridge::request(Request::DecorImage(hash));
		}
	}
}

// ---- VoiceMessages -------------------------------------------------------------------------------

static VOICE_CHANNEL: Mutex<Option<model::Id>> = Mutex::new(None);

fn mods_voice_channel(_mods: &Mods) -> model::Id {
	VOICE_CHANNEL
		.lock()
		.ok()
		.and_then(|channel| *channel)
		.unwrap_or(model::Id(0))
}

/// The microphone button beside the attach button: click to record, click again to send,
/// right-click to discard.
pub(crate) fn voice_button(ui: &mut egui::Ui, state: &client_core::State) {
	if !tweak(ui.ctx(), InterfaceTweak::VoiceMessages) || state.demo {
		return;
	}
	let Some(channel) = state.selected.filter(|channel| state.can_compose(*channel)) else {
		return;
	};
	let mut mods = mods();
	match mods.voice {
		Voice::Idle => {
			if crate::icons::button(ui, crate::icons::Icon::Microphone, 28.0, "Record a voice message").clicked() {
				if let Ok(mut slot) = VOICE_CHANNEL.lock() {
					*slot = Some(channel);
				}
				mods.voice = Voice::Starting;
				mods_bridge::request(Request::VoiceStart);
			}
		}
		Voice::Starting => {
			ui.spinner();
		}
		Voice::Recording(since, target) => {
			let colors = crate::design::palette(ui);
			let button = crate::icons::button(
				ui,
				crate::icons::Icon::Microphone,
				28.0,
				"Recording: click to send, right-click to discard",
			);
			ui.label(
				egui::RichText::new(format!("● {}", clock(since.elapsed().as_millis() as u64)))
					.color(colors.danger)
					.size(12.0),
			);
			ui.ctx().request_repaint_after(Duration::from_millis(500));
			if button.clicked() {
				mods.voice = Voice::Sending;
				mods_bridge::request(Request::VoiceStop { channel: Some(target) });
			} else if button.secondary_clicked() {
				mods.voice = Voice::Idle;
				mods_bridge::request(Request::VoiceStop { channel: None });
			}
		}
		Voice::Sending => {
			ui.spinner();
		}
	}
}

// ---- Last voice channel (reconnect after crash or restart) --------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LastVoiceEntry {
	pub(crate) channel: model::Id,
	pub(crate) guild: Option<model::Id>,
	pub(crate) channel_name: String,
	pub(crate) guild_name: Option<String>,
}

#[derive(Default)]
struct LastVoiceState {
	account: Option<model::Id>,
	loaded: bool,
	was_in_call: bool,
	saved: Option<LastVoiceEntry>,
}

static LAST_VOICE: LazyLock<Mutex<LastVoiceState>> = LazyLock::new(Default::default);

fn last_voice_lock() -> MutexGuard<'static, LastVoiceState> {
	LAST_VOICE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn sanitize_voice_label(text: &str, max_bytes: usize) -> String {
	let cleaned: String = text
		.chars()
		.map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c })
		.collect();
	let trimmed = cleaned.trim();
	if trimmed.len() <= max_bytes {
		return trimmed.to_owned();
	}
	let mut end = max_bytes;
	while end > 0 && !trimmed.is_char_boundary(end) {
		end -= 1;
	}
	trimmed[..end].to_owned()
}

fn format_last_voice(entry: &LastVoiceEntry) -> String {
	let guild = entry.guild.map_or_else(String::new, |id| id.0.to_string());
	let channel_name = sanitize_voice_label(&entry.channel_name, 128);
	let guild_name = entry
		.guild_name
		.as_deref()
		.map(|name| sanitize_voice_label(name, 128))
		.unwrap_or_default();
	format!(
		"last_voice\t{}\t{}\t{}\t{}\n",
		entry.channel.0, guild, channel_name, guild_name
	)
}

fn parse_last_voice(text: &str) -> Option<LastVoiceEntry> {
	let line = text.lines().find(|line| line.starts_with("last_voice\t"))?;
	let mut parts = line.splitn(5, '\t');
	let _tag = parts.next()?;
	let channel = parts.next()?.trim().parse::<u64>().ok().filter(|&id| id != 0)?;
	let guild = parts
		.next()
		.unwrap_or_default()
		.trim()
		.parse::<u64>()
		.ok()
		.filter(|&id| id != 0)
		.map(model::Id);
	let mut channel_name = sanitize_voice_label(parts.next().unwrap_or_default(), 128);
	if channel_name.is_empty() {
		channel_name = if guild.is_some() {
			"Voice channel".to_owned()
		} else {
			"Direct message".to_owned()
		};
	}
	let guild_raw = sanitize_voice_label(parts.next().unwrap_or_default(), 128);
	let guild_name = (!guild_raw.is_empty()).then_some(guild_raw);
	Some(LastVoiceEntry {
		channel: model::Id(channel),
		guild,
		channel_name,
		guild_name,
	})
}

fn write_last_voice_to_sessions(account: Option<model::Id>, entry: Option<&LastVoiceEntry>) {
	let Some(path) = sessions_file(account) else {
		return;
	};
	let mut kept: Vec<String> = std::fs::read_to_string(&path)
		.ok()
		.map(|text| {
			text.lines()
				.filter(|line| !line.starts_with("last_voice\t"))
				.map(str::to_owned)
				.collect()
		})
		.unwrap_or_default();
	if let Some(entry) = entry {
		kept.push(format_last_voice(entry).trim_end_matches('\n').to_owned());
	}
	if kept.is_empty() && !path.exists() {
		return;
	}
	if let Some(parent) = path.parent() {
		let _ = std::fs::create_dir_all(parent);
	}
	let body = if kept.is_empty() {
		String::new()
	} else {
		kept.join("\n") + "\n"
	};
	let _ = std::fs::write(path, body);
}

/// Tracks the active voice channel inside the existing per-account `sessions-<id>.txt` file so a
/// crash or restart offers a one-click reconnect without creating extra files, while a normal
/// disconnect clears it.
pub(crate) fn sync_last_voice(state: &client_core::State) {
	if state.demo {
		return;
	}
	let account = state.user.as_ref().map(|user| user.id);
	let mut tracker = last_voice_lock();
	if tracker.account != account {
		tracker.account = account;
		tracker.loaded = false;
		tracker.was_in_call = false;
		tracker.saved = None;
	}
	if let Some(call) = state.voice.active.as_ref() {
		if call.phase != client_core::voice::Phase::Failed {
			tracker.was_in_call = true;
			let entry = LastVoiceEntry {
				channel: call.channel,
				guild: call.guild,
				channel_name: state
					.channel(call.channel)
					.map_or("Direct message", |c| c.name.as_str())
					.to_owned(),
				guild_name: call
					.guild
					.and_then(|id| state.guild(id))
					.map(|g| g.name.clone()),
			};
			if tracker.saved.as_ref() != Some(&entry) {
				tracker.saved = Some(entry.clone());
				write_last_voice_to_sessions(account, Some(&entry));
			}
		}
	} else if tracker.was_in_call {
		tracker.was_in_call = false;
		tracker.saved = None;
		write_last_voice_to_sessions(account, None);
	} else if !tracker.loaded
		&& let Some(account) = account
	{
		tracker.loaded = true;
		tracker.saved = sessions_file(Some(account))
			.and_then(|path| std::fs::read_to_string(path).ok())
			.and_then(|text| parse_last_voice(&text));
	}
}

pub(crate) fn last_voice_candidate(state: &client_core::State) -> Option<LastVoiceEntry> {
	let tracker = last_voice_lock();
	let saved = tracker.saved.as_ref()?;
	let channel_name = state
		.channel(saved.channel)
		.map(|c| c.name.clone())
		.unwrap_or_else(|| saved.channel_name.clone());
	let guild_name = saved
		.guild
		.and_then(|id| state.guild(id).map(|g| g.name.clone()))
		.or_else(|| saved.guild_name.clone());
	Some(LastVoiceEntry {
		channel: saved.channel,
		guild: saved.guild,
		channel_name,
		guild_name,
	})
}

pub(crate) fn dismiss_last_voice() {
	let mut tracker = last_voice_lock();
	let account = tracker.account;
	tracker.saved = None;
	write_last_voice_to_sessions(account, None);
}

// ---- Server Settings & Scheduled Events UI --------------------------------------------------------

fn show_events_section(ui: &mut egui::Ui, mods: &mut Mods, guild: model::Id, can_manage: bool) {
	ui.horizontal(|ui| {
		ui.heading("Scheduled Events");
		if ui.button("Refresh").clicked() && !mods.events_loading.contains(&guild) {
			mods.events_loading.insert(guild);
			mods_bridge::request(Request::ScheduledEvents(guild));
		}
	});
	if !mods.events.contains_key(&guild) && !mods.events_loading.contains(&guild) {
		mods.events_loading.insert(guild);
		mods_bridge::request(Request::ScheduledEvents(guild));
	}
	if mods.events_loading.contains(&guild) && !mods.events.contains_key(&guild) {
		ui.label("Loading scheduled events...");
		return;
	}
	let mut ask = None;
	match mods.events.get(&guild) {
		Some(Ok(list)) if list.is_empty() => {
			ui.label("No upcoming scheduled events in this server.");
		}
		Some(Ok(list)) => {
			for ev in list {
				ui.group(|ui| {
					ui.strong(&ev.name);
					if !ev.start_time.is_empty() {
						ui.small(format!("Starts: {}", ev.start_time));
					}
					if !ev.location.is_empty() {
						ui.small(format!("Where: {}", ev.location));
					}
					if !ev.description.is_empty() {
						ui.label(&ev.description);
					}
					ui.horizontal(|ui| {
						ui.small(format!("{} interested", ev.user_count));
						if ui.button("Interested").clicked() {
							mods_bridge::request(Request::RsvpEvent {
								guild,
								event: ev.id,
								interested: true,
							});
						}
						if ui.button("Uninterested").clicked() {
							mods_bridge::request(Request::RsvpEvent {
								guild,
								event: ev.id,
								interested: false,
							});
						}
						if can_manage && ui.button("Delete").clicked() {
							ask = Some(Confirm {
								title: "Delete event?",
								message: format!("\"{}\" will be deleted for everyone. This can't be undone.", ev.name),
								action: "Delete Event",
								request: Request::DeleteEvent {
									guild,
									event: ev.id,
								},
							});
						}
					});
				});
			}
		}
		Some(Err(err)) => {
			ui.colored_label(Color32::from_rgb(240, 100, 100), err);
		}
		None => {}
	}
	if ask.is_some() {
		mods.confirm = ask;
	}
}

pub(crate) fn show_guild_bans(ui: &mut egui::Ui, guild: model::Id) {
	let mut mods = mods();
	ui.horizontal(|ui| {
		ui.heading("Server Bans");
		if ui.button("Refresh").clicked() && !mods.bans_loading.contains(&guild) {
			mods.bans_loading.insert(guild);
			mods_bridge::request(Request::GuildBans(guild));
		}
	});
	ui.horizontal(|ui| {
		ui.label("Filter:");
		ui.text_edit_singleline(&mut mods.ban_search);
	});
	if !mods.bans.contains_key(&guild) && !mods.bans_loading.contains(&guild) {
		mods.bans_loading.insert(guild);
		mods_bridge::request(Request::GuildBans(guild));
	}
	if mods.bans_loading.contains(&guild) && !mods.bans.contains_key(&guild) {
		ui.label("Loading bans...");
		return;
	}
	let query = mods.ban_search.trim().to_ascii_lowercase();
	match mods.bans.get(&guild) {
		Some(Ok(list)) if list.is_empty() => {
			ui.label("No banned users.");
		}
		Some(Ok(list)) => {
			let mut unban_target = None;
			egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
				for ban in list {
					if !query.is_empty()
						&& !ban.username.to_ascii_lowercase().contains(&query)
						&& !ban.reason.to_ascii_lowercase().contains(&query)
					{
						continue;
					}
					ui.group(|ui| {
						ui.horizontal(|ui| {
							ui.vertical(|ui| {
								ui.strong(&ban.username);
								if !ban.reason.is_empty() {
									ui.small(format!("Reason: {}", ban.reason));
								}
							});
							if ui.button("Unban").clicked() {
								unban_target = Some((ban.user_id, ban.username.clone()));
							}
						});
					});
				}
			});
			if let Some((user, name)) = unban_target {
				mods.confirm = Some(Confirm {
					title: "Unban user?",
					message: format!("{name} will be able to join this server again."),
					action: "Unban",
					request: Request::UnbanUser { guild, user },
				});
			}
		}
		Some(Err(err)) => {
			ui.colored_label(Color32::from_rgb(240, 100, 100), err);
		}
		None => {}
	}
}

pub(crate) fn show_guild_automod(ui: &mut egui::Ui, guild: model::Id) {
	let mut mods = mods();
	ui.horizontal(|ui| {
		ui.heading("AutoMod Rules");
		if ui.button("Refresh").clicked() && !mods.automod_loading.contains(&guild) {
			mods.automod_loading.insert(guild);
			mods_bridge::request(Request::AutoModRules(guild));
		}
	});
	ui.group(|ui| {
		ui.strong("Create Keyword Rule");
		ui.horizontal(|ui| {
			ui.label("Name:");
			ui.text_edit_singleline(&mut mods.automod_name);
		});
		ui.horizontal(|ui| {
			ui.label("Keywords (comma-separated):");
			ui.text_edit_singleline(&mut mods.automod_keywords);
		});
		let can_create =
			!mods.automod_name.trim().is_empty() && !mods.automod_keywords.trim().is_empty();
		if ui.add_enabled(can_create, egui::Button::new("Create Rule")).clicked() {
			let name = mods.automod_name.trim().to_owned();
			let keywords: Vec<String> = mods
				.automod_keywords
				.split(',')
				.map(str::trim)
				.filter(|s| !s.is_empty())
				.map(str::to_owned)
				.collect();
			if !keywords.is_empty() {
				mods_bridge::request(Request::CreateAutoMod {
					guild,
					name,
					keywords,
				});
				mods.automod_name.clear();
				mods.automod_keywords.clear();
			}
		}
	});
	if !mods.automod.contains_key(&guild) && !mods.automod_loading.contains(&guild) {
		mods.automod_loading.insert(guild);
		mods_bridge::request(Request::AutoModRules(guild));
	}
	if mods.automod_loading.contains(&guild) && !mods.automod.contains_key(&guild) {
		ui.label("Loading AutoMod rules...");
		return;
	}
	let mut ask = None;
	match mods.automod.get(&guild) {
		Some(Ok(list)) if list.is_empty() => {
			ui.label("No AutoMod rules configured.");
		}
		Some(Ok(list)) => {
			egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
				for rule in list {
					ui.group(|ui| {
						ui.horizontal(|ui| {
							ui.strong(&rule.name);
							let toggle_label = if rule.enabled { "Disable" } else { "Enable" };
							if ui.button(toggle_label).clicked() {
								mods_bridge::request(Request::ToggleAutoMod {
									guild,
									rule: rule.id,
									enabled: !rule.enabled,
								});
							}
							if ui.button("Delete").clicked() {
								ask = Some(Confirm {
									title: "Delete AutoMod rule?",
									message: format!("\"{}\" will be deleted. This can't be undone.", rule.name),
									action: "Delete Rule",
									request: Request::DeleteAutoMod {
										guild,
										rule: rule.id,
									},
								});
							}
						});
						if !rule.keywords.is_empty() {
							ui.small(format!("Keywords: {}", rule.keywords.join(", ")));
						}
					});
				}
			});
		}
		Some(Err(err)) => {
			ui.colored_label(Color32::from_rgb(240, 100, 100), err);
		}
		None => {}
	}
	if ask.is_some() {
		mods.confirm = ask;
	}
}

pub(crate) fn show_guild_boosts(ui: &mut egui::Ui, guild: model::Id) {
	let mut mods = mods();
	ui.horizontal(|ui| {
		ui.heading("Server Boosts");
		if ui.button("Refresh").clicked() && !mods.boosts_loading.contains(&guild) {
			mods.boosts_loading.insert(guild);
			mods_bridge::request(Request::GuildBoosts(guild));
		}
	});
	if !mods.boosts.contains_key(&guild) && !mods.boosts_loading.contains(&guild) {
		mods.boosts_loading.insert(guild);
		mods_bridge::request(Request::GuildBoosts(guild));
	}
	if mods.boosts_loading.contains(&guild) && !mods.boosts.contains_key(&guild) {
		ui.label("Loading boost status...");
		return;
	}
	let mut ask = None;
	match mods.boosts.get(&guild) {
		Some(Ok(info)) => {
			ui.label(format!("Current Level: Tier {} ({} boosts)", info.tier, info.count));
			ui.small("Tier 1 (2 boosts): 100 emoji, 128 kbps audio, custom invite background");
			ui.small("Tier 2 (7 boosts): 150 emoji, 256 kbps audio, 50 MB uploads, server banner");
			ui.small("Tier 3 (14 boosts): 250 emoji, 384 kbps audio, 100 MB uploads, vanity URL");
			ui.add_space(6.0);
			ui.horizontal(|ui| {
				if let Some(&slot) = info.free_slot_ids.first()
					&& ui.button(format!("Boost This Server ({} free)", info.free_slot_ids.len())).clicked()
				{
					ask = Some(Confirm {
						title: "Boost this server?",
						message: "This uses one of your boosts. Discord may make you wait before you can move it to another server.".into(),
						action: "Boost Server",
						request: Request::ApplyBoost { guild, slot },
					});
				}
				if let Some(&sub_id) = info.guild_slot_ids.first()
					&& ui.button(format!("Remove My Boost ({} active)", info.guild_slot_ids.len())).clicked()
				{
					ask = Some(Confirm {
						title: "Remove your boost?",
						message: "This server loses your boost and may lose perks.".into(),
						action: "Remove Boost",
						request: Request::RemoveBoost { guild, slot: sub_id },
					});
				}
			});
		}
		Some(Err(err)) => {
			ui.colored_label(Color32::from_rgb(240, 100, 100), err);
		}
		None => {}
	}
	if ask.is_some() {
		mods.confirm = ask;
	}
}

#[cfg(test)]
mod last_voice_tests {
	use super::*;

	#[test]
	fn last_voice_roundtrip_preserves_guild_and_names() {
		let entry = LastVoiceEntry {
			channel: model::Id(12345),
			guild: Some(model::Id(67890)),
			channel_name: "General\nVoice".to_owned(),
			guild_name: Some("My Server".to_owned()),
		};
		let formatted = format!("known\tabc\n{}", format_last_voice(&entry));
		let parsed = parse_last_voice(&formatted).expect("valid last-voice entry");
		assert_eq!(parsed.channel, model::Id(12345));
		assert_eq!(parsed.guild, Some(model::Id(67890)));
		assert_eq!(parsed.channel_name, "General Voice");
		assert_eq!(parsed.guild_name.as_deref(), Some("My Server"));
	}

	#[test]
	fn last_voice_dm_defaults_without_names() {
		let parsed = parse_last_voice("last_voice\t42\t\t\t\n").expect("dm entry");
		assert_eq!(parsed.channel, model::Id(42));
		assert_eq!(parsed.guild, None);
		assert_eq!(parsed.channel_name, "Direct message");
		assert_eq!(parsed.guild_name, None);
	}

	#[test]
	fn last_voice_rejects_missing_or_zero_channel() {
		assert!(parse_last_voice("").is_none());
		assert!(parse_last_voice("last_voice\t0\t\t\t\n").is_none());
		assert!(parse_last_voice("known\tabc\n").is_none());
	}
}
