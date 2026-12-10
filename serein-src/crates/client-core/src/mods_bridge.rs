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
}

use std::collections::VecDeque;

static REQUESTS: Mutex<VecDeque<Request>> = Mutex::new(VecDeque::new());
static RESPONSES: Mutex<VecDeque<Response>> = Mutex::new(VecDeque::new());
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
