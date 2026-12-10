use serde::{Deserialize, Serialize};
use serein_extension_sdk::{
	Element, HostInfo, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output,
};

/// The invocation plus the host's description of itself, which lists the tweaks it honors.
#[derive(Deserialize)]
struct Input {
	#[serde(flatten)]
	invocation: Invocation,
	#[serde(default)]
	host: Option<HostInfo>,
}

/// Official Serein builds lack the Serein Mods tweaks and reject unknown ones, so only
/// tweaks this host lists are requested. A host that sends no list is trusted.
fn supported(host: Option<&HostInfo>, tweak: InterfaceTweak) -> bool {
	let Some(host) = host else {
		return true;
	};
	serein_extension_sdk::serde_json::to_value(tweak)
		.ok()
		.and_then(|name| name.as_str().map(|name| host.supports_tweak(name)))
		.unwrap_or(false)
}

struct Feature {
	id: &'static str,
	name: &'static str,
	about: &'static str,
	tweaks: &'static [InterfaceTweak],
}

const FORUM: &str = "override-forum-defaults";
const LAYOUTS: [&str; 2] = ["List", "Gallery"];
const SORTS: [&str; 2] = ["Recently Active", "Date Posted"];

const FEATURES: &[Feature] = &[
	Feature {
		id: "always-expand-roles",
		name: "AlwaysExpandRoles",
		about: "Vencord: Always expands the role list in profile popouts\n\nOn Serein: Always expands the role list in profiles instead of collapsing it into a +N chip.",
		tweaks: &[InterfaceTweak::ExpandedRoles],
	},
	Feature {
		id: "better-folders",
		name: "BetterFolders",
		about: "Vencord: Shows server folders on dedicated sidebar and adds folder related improvements\n\nOn Serein: Opening a server folder closes the other open folders.\n\nOnly BetterFolders' \"close other folders\" option exists on Serein; the dedicated folder sidebar does not.",
		tweaks: &[InterfaceTweak::SingleOpenFolder],
	},
	Feature {
		id: "better-gif-picker",
		name: "BetterGifPicker",
		about: "Vencord: Makes the gif picker open the favourite category by default\n\nOn Serein: The GIF picker opens on your saved GIFs.",
		tweaks: &[InterfaceTweak::GifFavoritesFirst],
	},
	Feature {
		id: "better-sessions",
		name: "BetterSessions",
		about: "Vencord: Enhances the sessions (devices) menu. Allows you to view exact timestamps, give each session a custom name, and receive notifications about new sessions.\n\nOn Serein: press Ctrl+Shift+F9 for the Serein Mods window with your logged-in devices, exact last-used times, names you choose. Alerts you about new logins, checked every 10 minutes while Serein is open. To log a device out, use Discord's own Devices settings. Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::BetterSessions],
	},
	Feature {
		id: "better-upload-button",
		name: "BetterUploadButton",
		about: "Vencord: Upload with a single click, open menu with right click\n\nOn Serein: Clicking the attachment button opens the file chooser straight away; right-click opens its menu.",
		tweaks: &[InterfaceTweak::DirectUploadButton],
	},
	Feature {
		id: "bigger-stream-preview",
		name: "BiggerStreamPreview",
		about: "Vencord: This plugin allows you to enlarge stream previews\n\nOn Serein: The stream preview shown when hovering a live participant is twice as large.",
		tweaks: &[InterfaceTweak::LargeStreamPreview],
	},
	Feature {
		id: "call-timer",
		name: "CallTimer",
		about: "Vencord: Adds a timer to vcs\n\nOn Serein: \"Voice Connected\" shows how long you've been in the call. Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::CallTimer],
	},
	Feature {
		id: "decor",
		name: "Decor",
		about: "Vencord: Create and use your own custom avatar decorations, or pick your favorite from the presets.\n\nOn Serein: shows other people's Decor decorations (still images) when they have no Discord decoration. Choosing your own needs Vencord or the Decor website. Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::Decor],
	},
	Feature {
		id: "message-click-actions",
		name: "MessageClickActions",
		about: "Vencord: Hold Backspace and click to delete, double click to edit/reply\n\nOn Serein: Double-click a message to edit it if it's yours, or reply to it if it isn't.\n\nVencord's Backspace-click to delete isn't available on Serein.",
		tweaks: &[InterfaceTweak::DoubleClickReplyEdit],
	},
	Feature {
		id: "no-blocked-messages",
		name: "NoBlockedMessages",
		about: "Vencord: Hides all blocked/ignored messages from chat completely\n\nOn Serein: Messages from users you blocked are left out of conversations.",
		tweaks: &[InterfaceTweak::HiddenBlockedMessages],
	},
	Feature {
		id: "no-pending-count",
		name: "NoPendingCount",
		about: "Vencord: Removes the ping count of incoming friend requests, message requests, and nitro offers.\n\nOn Serein: Hides pending friend and message request counts.",
		tweaks: &[InterfaceTweak::HiddenRequestCounts],
	},
	Feature {
		id: "no-profile-themes",
		name: "NoProfileThemes",
		about: "Vencord: Completely removes Nitro profile themes from everyone but yourself\n\nOn Serein: Profiles use your client's colors instead of each member's profile theme.",
		tweaks: &[InterfaceTweak::PlainProfiles],
	},
	Feature {
		id: "no-typing-animation",
		name: "NoTypingAnimation",
		about: "Vencord: Disables the CPU-intensive typing dots animation\n\nOn Serein: Typing indicators show still dots instead of animating.",
		tweaks: &[InterfaceTweak::StaticTypingIndicator],
	},
	Feature {
		id: "one-ping-per-dm",
		name: "OnePingPerDM",
		about: "Vencord: If unread messages are sent by a user in DMs multiple times, you'll only receive one audio ping. Read the messages to reset the limit\n\nOn Serein: A direct or group conversation alerts you once until you read it, instead of for every message.\n\nApplies to both DMs and group DMs; Vencord's DM-type and mention options aren't available.",
		tweaks: &[InterfaceTweak::OnePingPerDirectMessage],
	},
	Feature {
		id: "override-forum-defaults",
		name: "OverrideForumDefaults",
		about: "Vencord: Allows you to override default forum layout/sort order. you can still change it on a per-channel basis\n\nOn Serein: Forums open with the layout and sort order chosen below. You can still change them per forum.",
		tweaks: &[],
	},
	Feature {
		id: "platform-indicators",
		name: "PlatformIndicators",
		about: "Vencord: Adds platform indicators (Desktop, Mobile, Web...) to users\n\nOn Serein: Desktop, mobile, web and VR icons after names in the member list, DM list and chat messages, in the person's status colour. Needs the Serein Mods build; not shown on profile cards yet.",
		tweaks: &[InterfaceTweak::PlatformIndicators],
	},
	Feature {
		id: "relationship-notifier",
		name: "RelationshipNotifier",
		about: "Vencord: Notifies you when a friend, group chat, or server removes you.\n\nOn Serein: an alert when a friend removes you, or you leave a server or group without doing it yourself (kicked, banned, server deleted). Removals you make yourself stay quiet. Only while Serein is open; no list of removals that happened while it was closed. Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::RelationshipNotifier],
	},
	Feature {
		id: "role-color-everywhere",
		name: "RoleColorEverywhere",
		about: "Vencord: Adds the top role color anywhere possible\n\nOn Serein: Role colors in user mentions and the typing indicator.\n\nMember list, voice user and reaction coloring aren't available on Serein.",
		tweaks: &[InterfaceTweak::UserMentionRoleColors, InterfaceTweak::TypingRoleColors],
	},
	Feature {
		id: "show-hidden-channels",
		name: "ShowHiddenChannels",
		about: "Vencord: Show channels that you do not have access to view.\n\nOn Serein: channels you can't open are listed in their categories with a lock, like Serein's own \"Show hidden channels\" setting. You still can't read them. Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::ShowHiddenChannels],
	},
	Feature {
		id: "silent-typing",
		name: "SilentTyping",
		about: "Vencord: Hide that you are typing\n\nOn Serein: Others don't see you typing.\n\nAlways on while enabled; there's no chat-bar toggle button.",
		tweaks: &[InterfaceTweak::SilentTyping],
	},
	Feature {
		id: "spotify-controls",
		name: "SpotifyControls",
		about: "Vencord: Adds a Spotify player above the account panel\n\nOn Serein: the same, for the Spotify account linked in Discord's Connections. Play, pause, skip, seek, shuffle and repeat need Spotify Premium (Spotify's rule). Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::SpotifyControls],
	},
	Feature {
		id: "spotify-share-commands",
		name: "SpotifyShareCommands",
		about: "Vencord: Share your current Spotify track, album or artist via slash command (/track, /album, /artist)\n\nOn Serein: the same three commands, for the Spotify account linked in Discord. Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::SpotifyShareCommands],
	},
	Feature {
		id: "typing-tweaks",
		name: "TypingTweaks",
		about: "Vencord: Show avatars and role colours in the typing indicator\n\nOn Serein: Names in the typing indicator use their highest colored role.\n\nAvatars in the typing indicator aren't available on Serein.",
		tweaks: &[InterfaceTweak::TypingRoleColors],
	},
	Feature {
		id: "voice-messages",
		name: "VoiceMessages",
		about: "Vencord: Allows you to send voice messages like on mobile. To do so, right click the upload button and click Send Voice Message\n\nOn Serein: a microphone button beside the attach button. Click to record, click again to send, right-click to discard. Uses your default microphone. Needs the Serein Mods build.",
		tweaks: &[InterfaceTweak::VoiceMessages],
	},
];

/// Features listed in `off` stay off; everything else is on, so new features start enabled.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
	off: Vec<String>,
	gallery: bool,
	by_creation: bool,
}

impl Settings {
	fn on(&self, id: &str) -> bool {
		!self.off.iter().any(|off| off == id)
	}

	fn tweaks(&self, host: Option<&HostInfo>) -> Vec<InterfaceTweak> {
		let mut tweaks = Vec::new();
		let mut add = |tweak: InterfaceTweak| {
			// The host rejects a tweak listed twice or one it does not know.
			if supported(host, tweak) && !tweaks.contains(&tweak) {
				tweaks.push(tweak);
			}
		};
		for feature in FEATURES.iter().filter(|feature| self.on(feature.id)) {
			feature.tweaks.iter().copied().for_each(&mut add);
			if feature.id == FORUM {
				add(if self.gallery {
					InterfaceTweak::ForumGalleryView
				} else {
					InterfaceTweak::ForumListView
				});
				add(if self.by_creation {
					InterfaceTweak::ForumSortByCreation
				} else {
					InterfaceTweak::ForumSortByActivity
				});
			}
		}
		tweaks
	}
}

/// Hosts that draw plugin cards (Serein Mods) get the card grid; others get checkboxes.
fn cards(host: Option<&HostInfo>) -> bool {
	host.is_some_and(|host| host.supports_tweak("plugin_cards"))
}

/// Vencord's own one-line description: the first paragraph of `about` without its label.
fn summary(about: &str) -> &str {
	let first = about.split("\n\n").next().unwrap_or(about);
	first.strip_prefix("Vencord: ").unwrap_or(first)
}

fn forum_row(settings: &Settings) -> Element {
	Element::Row {
		children: vec![
			Element::Select {
				id: "layout".into(),
				label: "Forum layout".into(),
				options: LAYOUTS.map(String::from).to_vec(),
				value: LAYOUTS[usize::from(settings.gallery)].into(),
			},
			Element::Select {
				id: "sort".into(),
				label: "Forum sort order".into(),
				options: SORTS.map(String::from).to_vec(),
				value: SORTS[usize::from(settings.by_creation)].into(),
			},
		],
	}
}

/// Each Vencord plugin as its own card with a switch that saves at once, like the Extensions
/// page. Clicking a card shows Vencord's description and what it does on Serein.
fn card_panel(settings: &Settings, host: Option<&HostInfo>, note: Option<&str>) -> Vec<Element> {
	let mut panel = vec![
		Element::Text {
			text: "Switch a plugin on or off and it applies straight away. Click a card to read \
			       what it does on Serein."
				.into(),
		},
		Element::Row {
			children: vec![
				Element::Button {
					id: "all-on".into(),
					label: "Turn all on".into(),
				},
				Element::Button {
					id: "all-off".into(),
					label: "Turn all off".into(),
				},
			],
		},
	];
	for feature in FEATURES {
		let available = feature.tweaks.iter().all(|tweak| supported(host, *tweak));
		panel.push(Element::PluginCard {
			id: feature.id.into(),
			name: feature.name.into(),
			description: summary(feature.about).into(),
			details: feature.about.into(),
			note: if available {
				String::new()
			} else {
				"Needs the Serein Mods build".into()
			},
			checked: settings.on(feature.id),
			action: "save".into(),
		});
	}
	panel.push(Element::Heading {
		text: "Forum defaults".into(),
	});
	panel.push(Element::Text {
		text: "Used by OverrideForumDefaults: the layout and sort order forums open with.".into(),
	});
	panel.push(forum_row(settings));
	panel.push(Element::Button {
		id: "save".into(),
		label: "Save forum choices".into(),
	});
	if let Some(note) = note {
		panel.push(Element::Text { text: note.into() });
	}
	panel
}

fn panel(settings: &Settings, host: Option<&HostInfo>, note: Option<&str>) -> Vec<Element> {
	if cards(host) {
		return card_panel(settings, host, note);
	}
	let mut panel = vec![
		Element::Heading {
			text: "Vencord Tweaks".into(),
		},
		Element::Text {
			text: "Tick the Vencord plugins you want, then Save. Each one is a feature built into \
			       Serein; under each name is Vencord's own description and what it does on Serein."
				.into(),
		},
		Element::Row {
			children: vec![
				Element::Button {
					id: "all-on".into(),
					label: "Turn all on".into(),
				},
				Element::Button {
					id: "all-off".into(),
					label: "Turn all off".into(),
				},
			],
		},
	];
	for feature in FEATURES {
		let available = feature.tweaks.iter().all(|tweak| supported(host, *tweak));
		panel.push(Element::Checkbox {
			id: feature.id.into(),
			label: if available {
				feature.name.into()
			} else {
				format!("{} (needs the Serein Mods build)", feature.name)
			},
			checked: settings.on(feature.id),
		});
		panel.push(Element::Text {
			text: feature.about.into(),
		});
		if feature.id == FORUM {
			panel.push(forum_row(settings));
		}
	}
	panel.push(Element::Button {
		id: "save".into(),
		label: "Save".into(),
	});
	if let Some(note) = note {
		panel.push(Element::Text { text: note.into() });
	}
	panel
}

fn saved(settings: Settings, host: Option<&HostInfo>, note: &str) -> InterfaceTweaksOutput {
	let mut output = Output {
		panel: panel(&settings, host, Some(note)),
		..Default::default()
	};
	if output.set_storage_json(&settings).is_err() {
		return InterfaceTweaksOutput::default();
	}
	InterfaceTweaksOutput {
		output,
		interface_tweaks: Some(settings.tweaks(host)),
	}
}

fn handle(Input { invocation: input, host }: Input) -> InterfaceTweaksOutput {
	let host = host.as_ref();
	// Corrupt or missing storage means "all on"; it is only overwritten by a Save.
	let stored: Settings = input.storage_json().ok().flatten().unwrap_or_default();
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(stored.tweaks(host)),
			..Default::default()
		},
		"settings" => InterfaceTweaksOutput {
			output: Output {
				panel: panel(&stored, host, None),
				..Default::default()
			},
			..Default::default()
		},
		"save" => {
			// A value missing from the form (Save run on its own) keeps the saved choice.
			let off = FEATURES
				.iter()
				.filter(|feature| {
					input
						.value(feature.id)
						.map_or(!stored.on(feature.id), |value| value != "true")
				})
				.map(|feature| feature.id.to_owned())
				.collect();
			let settings = Settings {
				off,
				gallery: input.value("layout").map_or(stored.gallery, |v| v == LAYOUTS[1]),
				by_creation: input.value("sort").map_or(stored.by_creation, |v| v == SORTS[1]),
			};
			saved(
				settings,
				host,
				if cards(host) {
					"Saved."
				} else {
					"Saved. Your choices are on now."
				},
			)
		}
		"all-on" => saved(
			Settings {
				off: Vec::new(),
				..stored
			},
			host,
			"All of them are on.",
		),
		"all-off" => saved(
			Settings {
				off: FEATURES.iter().map(|feature| feature.id.to_owned()).collect(),
				..stored
			},
			host,
			"All of them are off.",
		),
		_ => InterfaceTweaksOutput::default(),
	}
}

serein_extension_sdk::export!(handle);
