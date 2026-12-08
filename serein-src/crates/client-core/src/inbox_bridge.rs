//! Serein Mods Inbox: recent-mention work the interface asks the desktop app to do, and the
//! replies. Bounded queues like `mods_bridge`, kept apart so neither side can take the other's
//! replies.
use model::Id;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
	/// One page of recent mentions, newest first. `guild` limits it to one server and `before`
	/// continues below an earlier page. `request` is echoed so stale replies can be dropped.
	Mentions {
		request: u64,
		guild: Option<Id>,
		before: Option<Id>,
	},
	/// Remove one message from recent mentions.
	RemoveMention(Id),
}

#[derive(Clone)]
pub struct Mention {
	/// The server the message was sent in, as Discord reports it; `None` for direct messages.
	pub guild: Option<Id>,
	pub message: model::Message,
}

#[derive(Clone)]
pub enum Response {
	Mentions {
		request: u64,
		before: Option<Id>,
		result: Result<Vec<Mention>, String>,
	},
	MentionRemoved {
		message: Id,
		result: Result<(), String>,
	},
}

static REQUESTS: Mutex<Vec<Request>> = Mutex::new(Vec::new());
static RESPONSES: Mutex<Vec<Response>> = Mutex::new(Vec::new());
/// Bounds both queues; a flood loses its oldest work, not memory.
const MAX_QUEUED: usize = 64;

fn push<T>(queue: &Mutex<Vec<T>>, item: T) {
	let mut queue = queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
	if queue.len() >= MAX_QUEUED {
		queue.remove(0);
	}
	queue.push(item);
}

fn take<T>(queue: &Mutex<Vec<T>>) -> Vec<T> {
	std::mem::take(&mut *queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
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
