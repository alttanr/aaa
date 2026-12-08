//! Temporary check: load each packaged toggle plugin through the real host parser and Wasm
//! runtime, and confirm the tweaks and panels it returns pass host validation.
use extensions::{InterfaceTweak as T, Invocation, Output, invoke, parse_package};
use serde_json::json;
use std::path::PathBuf;

fn dir() -> PathBuf {
	PathBuf::from(std::env::var("TOGGLE_PACKAGES").expect("TOGGLE_PACKAGES"))
}

fn run(id: &str, input: serde_json::Value) -> Output {
	let bytes = std::fs::read(dir().join(format!("{id}.serein-extension"))).unwrap();
	let package = parse_package(&bytes).unwrap_or_else(|e| panic!("{id}: parse {e:?}"));
	let input: Invocation = serde_json::from_value(input).unwrap();
	invoke(&package, &input).unwrap_or_else(|e| panic!("{id}: invoke {e:?}"))
}

#[test]
fn simple_toggles_turn_on_their_tweaks() {
	for (id, tweaks) in [
		("always-expand-roles", vec![T::ExpandedRoles]),
		("better-folders", vec![T::SingleOpenFolder]),
		("better-gif-picker", vec![T::GifFavoritesFirst]),
		("better-upload-button", vec![T::DirectUploadButton]),
		("bigger-stream-preview", vec![T::LargeStreamPreview]),
		("message-click-actions", vec![T::DoubleClickReplyEdit]),
		("no-blocked-messages", vec![T::HiddenBlockedMessages]),
		("no-pending-count", vec![T::HiddenRequestCounts]),
		("no-profile-themes", vec![T::PlainProfiles]),
		("no-typing-animation", vec![T::StaticTypingIndicator]),
		("one-ping-per-dm", vec![T::OnePingPerDirectMessage]),
		("silent-typing", vec![T::SilentTyping]),
		("typing-tweaks", vec![T::TypingRoleColors]),
	] {
		let out = run(id, json!({"action": "activate"}));
		assert_eq!(out.interface_tweaks, Some(tweaks), "{id}");
		let about = run(id, json!({"action": "about"}));
		assert_eq!(about.interface_tweaks, None, "{id}");
		assert!(
			matches!(about.panel.as_slice(), [extensions::Element::Text { text }] if text.starts_with("Vencord: ")),
			"{id}"
		);
	}
}

#[test]
fn forum_defaults_save_and_restore() {
	let id = "override-forum-defaults";
	let out = run(id, json!({"action": "activate"}));
	assert_eq!(out.interface_tweaks, Some(vec![T::ForumListView, T::ForumSortByActivity]));
	let out = run(id, json!({"action": "settings"}));
	assert_eq!(out.panel.len(), 5);
	assert_eq!(out.interface_tweaks, None);
	let out = run(
		id,
		json!({"action": "save", "values": {"layout": "Gallery", "sort": "Date Posted"}}),
	);
	assert_eq!(out.interface_tweaks, Some(vec![T::ForumGalleryView, T::ForumSortByCreation]));
	let stored = out.storage.expect("saved");
	let out = run(id, json!({"action": "activate", "storage": stored}));
	assert_eq!(out.interface_tweaks, Some(vec![T::ForumGalleryView, T::ForumSortByCreation]));
	// Save run without the form keeps the stored choice.
	let out = run(id, json!({"action": "save", "storage": stored}));
	assert_eq!(out.interface_tweaks, Some(vec![T::ForumGalleryView, T::ForumSortByCreation]));
	// Corrupt storage falls back to defaults instead of failing.
	let out = run(id, json!({"action": "activate", "storage": "not json"}));
	assert_eq!(out.interface_tweaks, Some(vec![T::ForumListView, T::ForumSortByActivity]));
}

#[test]
fn role_colors_save_and_restore() {
	let id = "role-color-everywhere";
	let out = run(id, json!({"action": "activate"}));
	assert_eq!(out.interface_tweaks, Some(vec![T::UserMentionRoleColors, T::TypingRoleColors]));
	assert_eq!(run(id, json!({"action": "settings"})).panel.len(), 5);
	let out = run(
		id,
		json!({"action": "save", "values": {"mentions": "false", "typing": "true"}}),
	);
	assert_eq!(out.interface_tweaks, Some(vec![T::TypingRoleColors]));
	let stored = out.storage.expect("saved");
	let out = run(id, json!({"action": "activate", "storage": stored}));
	assert_eq!(out.interface_tweaks, Some(vec![T::TypingRoleColors]));
	let out = run(
		id,
		json!({"action": "save", "values": {"mentions": "false", "typing": "false"}}),
	);
	assert_eq!(out.interface_tweaks, Some(vec![]));
}

#[test]
fn bundle_turns_on_everything_and_saves_choices() {
	let id = "vencord-tweaks";
	let all = run(id, json!({"action": "activate"})).interface_tweaks.unwrap();
	let mut sorted = all.clone();
	sorted.sort();
	sorted.dedup();
	assert_eq!(sorted.len(), all.len(), "no tweak listed twice");
	for tweak in [
		T::ExpandedRoles, T::SingleOpenFolder, T::GifFavoritesFirst, T::DirectUploadButton,
		T::LargeStreamPreview, T::DoubleClickReplyEdit, T::HiddenBlockedMessages,
		T::HiddenRequestCounts, T::PlainProfiles, T::StaticTypingIndicator,
		T::OnePingPerDirectMessage, T::ForumListView, T::ForumSortByActivity,
		T::UserMentionRoleColors, T::TypingRoleColors, T::SilentTyping,
	] {
		assert!(all.contains(&tweak), "{tweak:?}");
	}
	// The Serein Mods tweaks are requested only from a host that lists them.
	// Compared by wire name so this also compiles against an official host without them.
	let host = serde_json::to_value(extensions::HostInfo::current()).unwrap();
	let listed = |list: &serde_json::Value, name: &str| {
		list.as_array().unwrap().iter().any(|tweak| tweak == name)
	};
	let mods = ["platform_indicators", "call_timer", "relationship_notifier", "better_sessions", "spotify_controls", "spotify_share_commands", "decor", "voice_messages", "show_hidden_channels"];
	let modded = mods
		.iter()
		.filter(|name| listed(&host["interface_tweaks"], name))
		.count();
	assert_eq!(all.len(), 16 + modded);
	let requested = serde_json::to_value(&all).unwrap();
	for name in mods {
		assert_eq!(listed(&requested, name), modded == mods.len(), "{name}");
	}
	// A host that draws plugin cards gets one card per feature; others get checkboxes.
	let panel = run(id, json!({"action": "settings"})).panel;
	let cards = panel.iter().filter(|e| matches!(e, extensions::Element::PluginCard { .. })).count();
	let boxes = panel.iter().filter(|e| matches!(e, extensions::Element::Checkbox { .. })).count();
	if listed(&host["interface_tweaks"], "plugin_cards") {
		assert_eq!((cards, boxes), (24, 0));
	} else {
		assert_eq!((cards, boxes), (0, 24));
	}
	// Flipping one card saves straight away, keeping every other choice.
	let flipped = run(id, json!({"action": "save", "values": {"decor": "false"}}));
	assert!(flipped.storage.as_deref().is_some_and(|s| s.contains("decor")));

	// Untick SilentTyping and TypingTweaks, pick Gallery; RoleColorEverywhere keeps typing colors.
	let out = run(
		id,
		json!({"action": "save", "values": {"silent-typing": "false", "typing-tweaks": "false", "layout": "Gallery"}}),
	);
	let tweaks = out.interface_tweaks.unwrap();
	assert!(!tweaks.contains(&T::SilentTyping));
	assert!(tweaks.contains(&T::TypingRoleColors));
	assert!(tweaks.contains(&T::ForumGalleryView) && !tweaks.contains(&T::ForumListView));
	let stored = out.storage.unwrap();
	let again = run(id, json!({"action": "activate", "storage": stored})).interface_tweaks.unwrap();
	assert_eq!(again, tweaks);

	let off = run(id, json!({"action": "all-off", "storage": stored}));
	assert_eq!(off.interface_tweaks, Some(vec![]));
	let on = run(id, json!({"action": "all-on", "storage": off.storage.unwrap()}));
	let on = on.interface_tweaks.unwrap();
	assert!(on.contains(&T::SilentTyping) && on.contains(&T::ForumGalleryView));
}
