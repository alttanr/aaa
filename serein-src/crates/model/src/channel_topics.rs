//! Channel topics shown in the channel header (Serein Mods).
//!
//! `Channel` is kept lean, so each channel's topic is held here instead: gateway channel
//! decoding records it, and the interface reads it while painting the header. Channel IDs are
//! global, so no guild key is needed. Session-only and bounded.
use crate::Id;
use std::{
	collections::BTreeMap,
	sync::{Arc, Mutex, PoisonError},
};

/// Past this many topics the oldest channel IDs are dropped.
pub const MAX_TOPICS: usize = 32_768;
/// Discord allows 1024 characters (4096 in forums); longer text is cut.
pub const MAX_TOPIC_CHARS: usize = 4096;

static TOPICS: Mutex<BTreeMap<Id, Arc<str>>> = Mutex::new(BTreeMap::new());

/// Remembers a channel's topic, or forgets it when the channel has none.
pub fn record(channel: Id, topic: Option<&str>) {
	if channel.0 == 0 {
		return;
	}
	let topic = topic
		.map(str::trim)
		.filter(|topic| !topic.is_empty())
		.map(|topic| {
			let cut: String = topic
				.chars()
				.map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
				.take(MAX_TOPIC_CHARS)
				.collect();
			Arc::<str>::from(cut)
		});
	let mut topics = TOPICS.lock().unwrap_or_else(PoisonError::into_inner);
	match topic {
		Some(topic) => {
			topics.insert(channel, topic);
			while topics.len() > MAX_TOPICS {
				topics.pop_first();
			}
		}
		None => {
			topics.remove(&channel);
		}
	}
}

/// The channel's topic, if Discord sent one.
pub fn get(channel: Id) -> Option<Arc<str>> {
	TOPICS
		.lock()
		.unwrap_or_else(PoisonError::into_inner)
		.get(&channel)
		.cloned()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn topics_are_trimmed_cleared_and_bounded() {
		let channel = Id(9_000_001);
		record(channel, Some("  Rules\tand news  "));
		assert_eq!(get(channel).as_deref(), Some("Rules and news"));
		record(channel, Some("   "));
		assert_eq!(get(channel), None);
		record(channel, Some(&"x".repeat(MAX_TOPIC_CHARS + 10)));
		assert_eq!(get(channel).unwrap().chars().count(), MAX_TOPIC_CHARS);
		record(channel, None);
		assert_eq!(get(channel), None);
	}
}
