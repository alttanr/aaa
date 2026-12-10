//! Serein Mods: work the interface asks the desktop app to do on the network or the
//! microphone, and the replies. Plain queues, so no other part of Serein has to change.
use model::Id;
use std::sync::Mutex;

#[derive(Clone, Debug)]
pub enum Request {
	/// BetterSessions: the devices logged into the account.
	Sessions,
	/// BetterSessions: log these sessions out.
	LogoutSessions(Vec<String>),
	/// SpotifyControls / SpotifyShareCommands: what is playing.
	SpotifyState,
	/// SpotifyControls: change playback.
	Spotify(SpotifyCommand),
	/// Decor: which Decor decoration each user wears.
	DecorUsers(Vec<Id>),
	/// Decor: one decoration image, by its hash.
	DecorImage(String),
	/// VoiceMessages: start recording from the default microphone.
	VoiceStart,
	/// VoiceMessages: stop; send the recording to `channel`, or discard it with `None`.
	VoiceStop { channel: Option<Id> },
	/// Server Bans: load banned members for `guild`.
	GuildBans(Id),
	/// Server Bans: unban `user` from `guild`.
	UnbanUser { guild: Id, user: Id },
	/// AutoMod: load auto-moderation rules for `guild`.
	AutoModRules(Id),
	/// AutoMod: toggle an auto-moderation rule on or off.
	ToggleAutoMod { guild: Id, rule: Id, enabled: bool },
	/// AutoMod: create a keyword block rule.
	CreateAutoMod { guild: Id, name: String, keywords: Vec<String> },
	/// AutoMod: delete an auto-moderation rule.
	DeleteAutoMod { guild: Id, rule: Id },
	/// Server Boosts: load boost tier, count, and user's boost slots.
	GuildBoosts(Id),
	/// Server Boosts: apply a boost slot to `guild`.
	ApplyBoost { guild: Id, slot: Id },
	/// Server Boosts: remove a boost slot from `guild`.
	RemoveBoost { guild: Id, slot: Id },
	/// Scheduled Events: load upcoming events for `guild`.
	ScheduledEvents(Id),
	/// Scheduled Events: RSVP interested/uninterested.
	RsvpEvent { guild: Id, event: Id, interested: bool },
	/// Scheduled Events: delete/cancel an event.
	DeleteEvent { guild: Id, event: Id },
	/// Profile: update banner (data URI or null) and/or Nitro two-color theme.
	SetProfileExtras {
		banner: Option<Option<String>>,
		theme_colors: Option<Option<[u32; 2]>>,
	},
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpotifyCommand {
	Play,
	Pause,
	Next,
	Previous,
	Seek(u64),
	Shuffle(bool),
	Repeat(Repeat),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
	#[default]
	Off,
	Context,
	Track,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
	pub id_hash: String,
	/// ISO 8601 time the service last saw the session.
	pub last_used: String,
	pub os: String,
	pub platform: String,
	pub location: String,
}

#[derive(Clone, Debug)]
pub struct Image {
	pub width: usize,
	pub height: usize,
	pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Playback {
	pub playing: bool,
	pub progress_ms: u64,
	pub duration_ms: u64,
	pub track: String,
	pub artists: String,
	pub album: String,
	pub device: String,
	pub track_url: Option<String>,
	pub album_url: Option<String>,
	pub artist_url: Option<String>,
	pub art_url: Option<String>,
	pub shuffle: bool,
	pub repeat: Repeat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildBan {
	pub user_id: Id,
	pub username: String,
	pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoModRule {
	pub id: Id,
	pub name: String,
	pub enabled: bool,
	pub trigger_type: u8,
	pub keywords: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildBoostInfo {
	pub tier: u8,
	pub count: u32,
	pub guild_slot_ids: Vec<Id>,
	pub free_slot_ids: Vec<Id>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledEvent {
	pub id: Id,
	pub name: String,
	pub description: String,
	pub start_time: String,
	pub location: String,
	pub user_count: u32,
	pub interested: bool,
}

#[derive(Clone, Debug)]
pub enum Response {
	Sessions(Result<Vec<Session>, String>),
	LoggedOut(Result<(), String>),
	Spotify(Result<Option<Playback>, String>),
	SpotifyDone(Result<(), String>),
	SpotifyArt(String, Image),
	DecorUsers(Vec<(Id, Option<String>)>),
	DecorImage(String, Option<Image>),
	VoiceStarted(Result<(), String>),
	VoiceSent(Result<(), String>),
	GuildBans(Id, Result<Vec<GuildBan>, String>),
	Unbanned(Id, Id, Result<(), String>),
	AutoModRules(Id, Result<Vec<AutoModRule>, String>),
	AutoModDone(Id, Result<(), String>),
	GuildBoosts(Id, Result<GuildBoostInfo, String>),
	BoostDone(Id, Result<(), String>),
	ScheduledEvents(Id, Result<Vec<ScheduledEvent>, String>),
	EventDone(Id, Result<(), String>),
	ProfileExtrasSaved(Result<(), String>),
}

use std::collections::VecDeque;

static REQUESTS: Mutex<VecDeque<Request>> = Mutex::new(VecDeque::new());
static RESPONSES: Mutex<VecDeque<Response>> = Mutex::new(VecDeque::new());
static VOICE_DEVICES: Mutex<(Option<String>, Option<String>)> = Mutex::new((None, None));

pub fn set_voice_devices(input: Option<String>, output: Option<String>) {
	let mut slot = VOICE_DEVICES
		.lock()
		.unwrap_or_else(|poisoned| poisoned.into_inner());
	if slot.0 != input || slot.1 != output {
		*slot = (input, output);
	}
}

pub fn voice_input() -> Option<String> {
	VOICE_DEVICES
		.lock()
		.unwrap_or_else(|poisoned| poisoned.into_inner())
		.0
		.clone()
}

pub fn voice_output() -> Option<String> {
	VOICE_DEVICES
		.lock()
		.unwrap_or_else(|poisoned| poisoned.into_inner())
		.1
		.clone()
}
/// Bounds both queues; a mod that floods them loses its oldest work, not memory.
const MAX_QUEUED: usize = 256;

fn push<T>(queue: &Mutex<VecDeque<T>>, item: T) {
	let mut queue = queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
	if queue.len() >= MAX_QUEUED {
		queue.pop_front();
	}
	queue.push_back(item);
}

fn take<T>(queue: &Mutex<VecDeque<T>>) -> Vec<T> {
	let mut queue = queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
	queue.drain(..).collect()
}

/// Interface side: ask for work.
pub fn request(request: Request) {
	push(&REQUESTS, request);
}

/// Desktop side: the work asked for since the last call.
pub fn take_requests() -> Vec<Request> {
	take(&REQUESTS)
}

/// Desktop side: hand a result back.
pub fn respond(response: Response) {
	push(&RESPONSES, response);
}

/// Interface side: results since the last call.
pub fn take_responses() -> Vec<Response> {
	take(&RESPONSES)
}
