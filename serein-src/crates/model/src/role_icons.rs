//! Role icons shown beside member names (Serein Mods).
//!
//! The permission mirror keeps roles lean, so each role's icon is held here instead: gateway
//! role decoding records it, and the interface reads it while painting names. Role IDs are
//! global, so no guild key is needed. Session-only, bounded, and validated like role settings.
use crate::Id;
use std::{
	collections::BTreeMap,
	sync::{Mutex, PoisonError},
};

/// Roles with an icon are rare (boosted servers only); past this the oldest IDs are dropped.
pub const MAX_ICONS: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Icon {
	/// CDN image hash, as validated by [`crate::valid_avatar_hash`].
	Image(String),
	/// A standard Unicode emoji.
	Unicode(String),
}

impl Icon {
	/// The role's uploaded image wins over its Unicode emoji, as on Discord.
	pub fn new(image: Option<&str>, unicode: Option<&str>) -> Option<Self> {
		if let Some(hash) = image.filter(|hash| crate::valid_avatar_hash(hash)) {
			return Some(Self::Image(hash.to_owned()));
		}
		unicode
			.filter(|value| valid_unicode(value))
			.map(|value| Self::Unicode(value.to_owned()))
	}
	/// Artwork key understood by the image worker (`role-icon-{role}-{hash}`).
	pub fn key(&self, role: Id) -> Option<String> {
		match self {
			Self::Image(hash) => Some(format!("role-icon-{role}-{hash}")),
			Self::Unicode(_) => None,
		}
	}
}

/// The icon to show beside a member's name: that of their highest role carrying one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
	pub role: Id,
	pub name: String,
	pub icon: Icon,
}

static ICONS: Mutex<BTreeMap<Id, Icon>> = Mutex::new(BTreeMap::new());

/// Remembers (or forgets, when it has none) the icon of a role decoded from Discord.
pub fn record(role: Id, image: Option<&str>, unicode: Option<&str>) {
	if role.0 == 0 {
		return;
	}
	let icon = Icon::new(image, unicode);
	let mut icons = ICONS.lock().unwrap_or_else(PoisonError::into_inner);
	match icon {
		Some(icon) => {
			if icons.get(&role) == Some(&icon) {
				return;
			}
			if !icons.contains_key(&role) && icons.len() >= MAX_ICONS {
				icons.pop_first();
			}
			icons.insert(role, icon);
		}
		None => {
			icons.remove(&role);
		}
	}
}

/// Reads the known icons under one lock.
pub fn with<R>(read: impl FnOnce(&BTreeMap<Id, Icon>) -> R) -> R {
	read(&ICONS.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Same bounds as role settings accept for `unicode_emoji`.
fn valid_unicode(value: &str) -> bool {
	!value.trim().is_empty()
		&& value.len() <= 128
		&& value.chars().count() <= 32
		&& !value.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn icons_are_validated_and_prefer_the_image() {
		let hash = "0123456789abcdef0123456789abcdef";
		assert_eq!(
			Icon::new(Some(hash), Some("🔥")),
			Some(Icon::Image(hash.into()))
		);
		assert_eq!(
			Icon::new(Some("../private"), Some("🔥")),
			Some(Icon::Unicode("🔥".into()))
		);
		assert_eq!(Icon::new(Some("a.png?token=secret"), None), None);
		assert_eq!(Icon::new(None, Some(" ")), None);
		assert_eq!(Icon::new(None, Some("\u{7}")), None);
		assert_eq!(
			Icon::Image(hash.into()).key(Id(7)).as_deref(),
			Some("role-icon-7-0123456789abcdef0123456789abcdef")
		);
		assert_eq!(Icon::Unicode("🔥".into()).key(Id(7)), None);
	}

	#[test]
	fn recording_without_an_icon_forgets_the_role() {
		let role = Id(0x5e5e_0001);
		record(role, None, Some("🔥"));
		assert_eq!(
			with(|icons| icons.get(&role).cloned()),
			Some(Icon::Unicode("🔥".into()))
		);
		record(role, None, None);
		assert!(with(|icons| !icons.contains_key(&role)));
		record(Id(0), None, Some("🔥"));
		assert!(with(|icons| !icons.contains_key(&Id(0))));
	}
}
