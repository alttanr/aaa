//! Custom status emoji. It rides at the front of the bounded custom status string, so every
//! existing presence row, cache and comparison carries it without a new field.
use crate::Id;
use std::borrow::Cow;

/// Fences the emoji prefix of a custom status. Private use; never kept in status text.
pub const STATUS_EMOJI_MARK: char = '\u{F8FF}';
/// Whole encoded status, emoji prefix included. The local account row stores at most this.
pub const MAX_CUSTOM_STATUS_BYTES: usize = 512;

/// A custom status emoji: Unicode when `id` is `None`, otherwise a server emoji.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusEmoji<'a> {
	pub id: Option<Id>,
	pub name: &'a str,
	pub animated: bool,
}

impl StatusEmoji<'_> {
	pub fn valid(&self) -> bool {
		match self.id {
			Some(id) => {
				id.0 != 0
					&& (1..=32).contains(&self.name.len())
					&& self
						.name
						.bytes()
						.all(|b| b.is_ascii_alphanumeric() || b == b'_')
			}
			None => {
				!self.animated
					&& !self.name.is_empty()
					&& self.name.len() <= 64
					&& self.name.chars().count() <= 16
					&& !self.name.is_ascii()
					&& !self.name.chars().any(|c| {
						c.is_control()
							|| c.is_whitespace()
							|| matches!(c, ':' | '<' | '>' | STATUS_EMOJI_MARK)
					})
			}
		}
	}
	/// The fenced prefix that carries this emoji in a custom status string.
	pub fn encode(&self) -> String {
		let mark = STATUS_EMOJI_MARK;
		match self.id {
			Some(id) => {
				let animated = if self.animated { "a" } else { "" };
				format!("{mark}{animated}:{}:{id}{mark}", self.name)
			}
			None => format!("{mark}{}{mark}", self.name),
		}
	}
	/// Text form: the Unicode emoji itself, or `:name:` for a server emoji.
	pub fn label(&self) -> String {
		match self.id {
			Some(_) => format!(":{}:", self.name),
			None => self.name.to_owned(),
		}
	}
}

fn parse_custom(rest: &str, animated: bool) -> Option<StatusEmoji<'_>> {
	let (name, id) = rest.rsplit_once(':')?;
	let id = id.parse::<Id>().ok()?;
	Some(StatusEmoji {
		id: Some(id),
		name,
		animated,
	})
}

fn parse_token(token: &str) -> Option<StatusEmoji<'_>> {
	let emoji = if let Some(rest) = token.strip_prefix("a:") {
		parse_custom(rest, true)?
	} else if let Some(rest) = token.strip_prefix(':') {
		parse_custom(rest, false)?
	} else {
		StatusEmoji {
			id: None,
			name: token,
			animated: false,
		}
	};
	emoji.valid().then_some(emoji)
}

/// Splits a custom status into its emoji and its text. Without a well-formed prefix the
/// whole string is text, which [`valid_custom_status`] then rejects if it holds the fence.
pub fn split_custom_status(status: &str) -> (Option<StatusEmoji<'_>>, &str) {
	let Some(rest) = status.strip_prefix(STATUS_EMOJI_MARK) else {
		return (None, status);
	};
	let Some((token, text)) = rest.split_once(STATUS_EMOJI_MARK) else {
		return (None, status);
	};
	match parse_token(token) {
		Some(emoji) => (Some(emoji), text),
		None => (None, status),
	}
}

/// Builds a custom status from an emoji and already normalized text. Text that would push
/// the whole status past [`MAX_CUSTOM_STATUS_BYTES`] is cut at a character boundary.
pub fn join_custom_status(emoji: Option<StatusEmoji<'_>>, text: &str) -> String {
	let Some(emoji) = emoji.filter(StatusEmoji::valid) else {
		return text.to_owned();
	};
	let mut status = emoji.encode();
	let mut budget = MAX_CUSTOM_STATUS_BYTES.saturating_sub(status.len());
	for c in text.chars() {
		if c.len_utf8() > budget {
			break;
		}
		budget -= c.len_utf8();
		status.push(c);
	}
	let kept = status.trim_end().len();
	status.truncate(kept);
	status
}

/// A non-empty custom status: an optional valid emoji, then bounded text. Emoji alone is fine.
pub fn valid_custom_status(status: &str) -> bool {
	if status.len() > MAX_CUSTOM_STATUS_BYTES {
		return false;
	}
	let (emoji, text) = split_custom_status(status);
	if text.contains(STATUS_EMOJI_MARK) {
		return false;
	}
	match emoji {
		Some(emoji) => emoji.valid() && (text.is_empty() || crate::valid_presence_text(text)),
		None => crate::valid_presence_text(text),
	}
}

/// The same text and emoji. The animation flag is ignored: Discord's settings do not store it.
pub fn same_custom_status(a: &str, b: &str) -> bool {
	fn key(status: &str) -> (Option<(Option<Id>, &str)>, &str) {
		let (emoji, text) = split_custom_status(status);
		(emoji.map(|emoji| (emoji.id, emoji.name)), text)
	}
	key(a) == key(b)
}

/// Whether `saved` is what Discord kept of `requested`: the same status, or the same text
/// without a server emoji that Discord declined (those need Nitro).
pub fn custom_status_kept(requested: &str, saved: &str) -> bool {
	if same_custom_status(requested, saved) {
		return true;
	}
	let (emoji, text) = split_custom_status(requested);
	emoji.is_some_and(|emoji| emoji.id.is_some()) && split_custom_status(saved) == (None, text)
}

/// The status as one line of plain text for surfaces that cannot paint the emoji.
pub fn custom_status_plain(status: &str) -> Cow<'_, str> {
	match split_custom_status(status) {
		(None, text) => Cow::Borrowed(text),
		(Some(emoji), "") => Cow::Owned(emoji.label()),
		(Some(emoji), text) => Cow::Owned(format!("{} {text}", emoji.label())),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn status_emoji_round_trips_and_stays_bounded() {
		let moon = StatusEmoji {
			id: None,
			name: "\u{1f319}",
			animated: false,
		};
		let status = join_custom_status(Some(moon), "Resting");
		assert_eq!(split_custom_status(&status), (Some(moon), "Resting"));
		assert!(valid_custom_status(&status));
		assert_eq!(custom_status_plain(&status), "\u{1f319} Resting");
		let wave = StatusEmoji {
			id: Some(Id(9001)),
			name: "serein_wave",
			animated: true,
		};
		let only = join_custom_status(Some(wave), "");
		assert_eq!(split_custom_status(&only), (Some(wave), ""));
		assert!(valid_custom_status(&only));
		assert_eq!(custom_status_plain(&only), ":serein_wave:");
		let still = join_custom_status(
			Some(StatusEmoji {
				animated: false,
				..wave
			}),
			"",
		);
		assert!(same_custom_status(&only, &still));
		assert!(custom_status_kept(&only, ""));
		let away = join_custom_status(Some(wave), "Away");
		assert!(custom_status_kept(&away, "Away"));
		assert!(!custom_status_kept(&status, "Resting"));
		assert_eq!(split_custom_status("Plain"), (None, "Plain"));
		assert!(!valid_custom_status("\u{F8FF}broken"));
		assert!(!valid_custom_status("\u{F8FF}abc\u{F8FF}Text"));
		let long = join_custom_status(Some(moon), &"\u{1f980}".repeat(128));
		assert!(long.len() <= MAX_CUSTOM_STATUS_BYTES);
		assert!(valid_custom_status(&long));
		let long_name = "\u{1f319}".repeat(17);
		let wide = "x".repeat(33);
		for name in ["", "abc", "1 2", "a:b", long_name.as_str()] {
			let emoji = StatusEmoji {
				id: None,
				name,
				animated: false,
			};
			assert!(!emoji.valid(), "{name}");
		}
		for name in ["", "bad name", wide.as_str()] {
			let emoji = StatusEmoji {
				id: Some(Id(5)),
				name,
				animated: false,
			};
			assert!(!emoji.valid(), "{name}");
		}
	}
}
