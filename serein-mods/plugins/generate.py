"""Generate the Vencord-equivalent toggle plugins for Serein's extension workspace."""
import json
import sys
from pathlib import Path

ROOT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent  # the plugins workspace
VERSION = "1.6.0"

# id, Vencord name, label, tweaks, description, notes
SIMPLE = [
    ("always-expand-roles", "AlwaysExpandRoles", "Show every role", ["ExpandedRoles"],
     "Always expands the role list in profiles instead of collapsing it into a +N chip.", ""),
    ("better-folders", "BetterFolders", "Keep one server folder open", ["SingleOpenFolder"],
     "Opening a server folder closes the other open folders.",
     "Only BetterFolders' \"close other folders\" option exists on Serein; the dedicated folder sidebar does not."),
    ("better-gif-picker", "BetterGifPicker", "Open GIFs on favorites", ["GifFavoritesFirst"],
     "The GIF picker opens on your saved GIFs.", ""),
    ("better-upload-button", "BetterUploadButton", "Upload with one click", ["DirectUploadButton"],
     "Clicking the attachment button opens the file chooser straight away; right-click opens its menu.", ""),
    ("bigger-stream-preview", "BiggerStreamPreview", "Bigger stream previews", ["LargeStreamPreview"],
     "The stream preview shown when hovering a live participant is twice as large.", ""),
    ("message-click-actions", "MessageClickActions", "Double-click to reply or edit", ["DoubleClickReplyEdit"],
     "Double-click a message to edit it if it's yours, or reply to it if it isn't.",
     "Vencord's Backspace-click to delete isn't available on Serein."),
    ("no-blocked-messages", "NoBlockedMessages", "Hide blocked users' messages", ["HiddenBlockedMessages"],
     "Messages from users you blocked are left out of conversations.", ""),
    ("no-pending-count", "NoPendingCount", "Hide pending request counts", ["HiddenRequestCounts"],
     "Hides pending friend and message request counts.", ""),
    ("no-profile-themes", "NoProfileThemes", "Plain profiles", ["PlainProfiles"],
     "Profiles use your client's colors instead of each member's profile theme.", ""),
    ("no-typing-animation", "NoTypingAnimation", "Still typing dots", ["StaticTypingIndicator"],
     "Typing indicators show still dots instead of animating.", ""),
    ("one-ping-per-dm", "OnePingPerDM", "One alert per DM until read", ["OnePingPerDirectMessage"],
     "A direct or group conversation alerts you once until you read it, instead of for every message.",
     "Applies to both DMs and group DMs; Vencord's DM-type and mention options aren't available."),
    ("silent-typing", "SilentTyping", "Don't send typing", ["SilentTyping"],
     "Others don't see you typing.",
     "Always on while enabled; there's no chat-bar toggle button."),
    ("typing-tweaks", "TypingTweaks", "Role colors while typing", ["TypingRoleColors"],
     "Names in the typing indicator use their highest colored role.",
     "Avatars in the typing indicator aren't available on Serein."),
]

# Vencord's own description of each plugin (from its definePlugin), shown in Serein.
VENCORD = {
    "always-expand-roles": "Always expands the role list in profile popouts",
    "better-folders": "Shows server folders on dedicated sidebar and adds folder related improvements",
    "better-gif-picker": "Makes the gif picker open the favourite category by default",
    "better-upload-button": "Upload with a single click, open menu with right click",
    "bigger-stream-preview": "This plugin allows you to enlarge stream previews",
    "message-click-actions": "Hold Backspace and click to delete, double click to edit/reply",
    "no-blocked-messages": "Hides all blocked/ignored messages from chat completely",
    "no-pending-count": "Removes the ping count of incoming friend requests, message requests, and nitro offers.",
    "no-profile-themes": "Completely removes Nitro profile themes from everyone but yourself",
    "no-typing-animation": "Disables the CPU-intensive typing dots animation",
    "one-ping-per-dm": "If unread messages are sent by a user in DMs multiple times, you'll only receive one audio ping. Read the messages to reset the limit",
    "override-forum-defaults": "Allows you to override default forum layout/sort order. you can still change it on a per-channel basis",
    "role-color-everywhere": "Adds the top role color anywhere possible",
    "silent-typing": "Hide that you are typing",
    "typing-tweaks": "Show avatars and role colours in the typing indicator"
}


def rust_str(text):
    """A Rust string literal for plain text (quotes, backslashes and newlines escaped)."""
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def about_text(pid, desc, notes):
    text = f"Vencord: {VENCORD[pid]}\n\nOn Serein: {desc}"
    return text + (f"\n\n{notes}" if notes else "")


FORUM_RS = r'''use serde::{Deserialize, Serialize};
use serein_extension_sdk::{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output};

const LAYOUTS: [&str; 2] = ["List", "Gallery"];
const SORTS: [&str; 2] = ["Recently Active", "Date Posted"];

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Settings {
	gallery: bool,
	by_creation: bool,
}

impl Settings {
	// Vencord's defaults: List layout, Recently Active order.
	const DEFAULT: Self = Self {
		gallery: false,
		by_creation: false,
	};

	fn tweaks(self) -> Vec<InterfaceTweak> {
		vec![
			if self.gallery {
				InterfaceTweak::ForumGalleryView
			} else {
				InterfaceTweak::ForumListView
			},
			if self.by_creation {
				InterfaceTweak::ForumSortByCreation
			} else {
				InterfaceTweak::ForumSortByActivity
			},
		]
	}
}

fn panel(settings: Settings, saved: bool) -> Vec<Element> {
	let mut panel = vec![
		Element::Heading {
			text: "Forum defaults".into(),
		},
		Element::Text {
			text: __ABOUT__.into(),
		},
		Element::Select {
			id: "layout".into(),
			label: "Default layout".into(),
			options: LAYOUTS.map(String::from).to_vec(),
			value: LAYOUTS[usize::from(settings.gallery)].into(),
		},
		Element::Select {
			id: "sort".into(),
			label: "Default sort order".into(),
			options: SORTS.map(String::from).to_vec(),
			value: SORTS[usize::from(settings.by_creation)].into(),
		},
		Element::Button {
			id: "save".into(),
			label: "Save".into(),
		},
	];
	if saved {
		panel.push(Element::Text {
			text: "Saved. Forums you open now use these defaults.".into(),
		});
	}
	panel
}

fn handle(input: Invocation) -> InterfaceTweaksOutput {
	// Corrupt or missing storage falls back to the defaults; it is only overwritten on Save.
	let stored = input
		.storage_json::<Settings>()
		.ok()
		.flatten()
		.unwrap_or(Settings::DEFAULT);
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(stored.tweaks()),
			..Default::default()
		},
		"settings" => InterfaceTweaksOutput {
			output: Output {
				panel: panel(stored, false),
				..Default::default()
			},
			..Default::default()
		},
		"save" => {
			let settings = Settings {
				// A missing value (Save run without the form) keeps the saved choice.
				gallery: input.value("layout").map_or(stored.gallery, |v| v == LAYOUTS[1]),
				by_creation: input.value("sort").map_or(stored.by_creation, |v| v == SORTS[1]),
			};
			let mut output = Output {
				panel: panel(settings, true),
				..Default::default()
			};
			if output.set_storage_json(&settings).is_err() {
				return InterfaceTweaksOutput::default();
			}
			InterfaceTweaksOutput {
				output,
				interface_tweaks: Some(settings.tweaks()),
			}
		}
		_ => InterfaceTweaksOutput::default(),
	}
}

serein_extension_sdk::export!(handle);
'''

ROLE_RS = r'''use serde::{Deserialize, Serialize};
use serein_extension_sdk::{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output};

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Settings {
	mentions: bool,
	typing: bool,
}

impl Settings {
	const DEFAULT: Self = Self {
		mentions: true,
		typing: true,
	};

	fn tweaks(self) -> Vec<InterfaceTweak> {
		let mut tweaks = Vec::new();
		if self.mentions {
			tweaks.push(InterfaceTweak::UserMentionRoleColors);
		}
		if self.typing {
			tweaks.push(InterfaceTweak::TypingRoleColors);
		}
		tweaks
	}
}

fn panel(settings: Settings, saved: bool) -> Vec<Element> {
	let mut panel = vec![
		Element::Heading {
			text: "Role colors".into(),
		},
		Element::Text {
			text: __ABOUT__.into(),
		},
		Element::Checkbox {
			id: "mentions".into(),
			label: "Color user mentions".into(),
			checked: settings.mentions,
		},
		Element::Checkbox {
			id: "typing".into(),
			label: "Color names in the typing indicator".into(),
			checked: settings.typing,
		},
		Element::Button {
			id: "save".into(),
			label: "Save".into(),
		},
	];
	if saved {
		panel.push(Element::Text {
			text: "Saved.".into(),
		});
	}
	panel
}

fn handle(input: Invocation) -> InterfaceTweaksOutput {
	// Corrupt or missing storage falls back to the defaults; it is only overwritten on Save.
	let stored = input
		.storage_json::<Settings>()
		.ok()
		.flatten()
		.unwrap_or(Settings::DEFAULT);
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(stored.tweaks()),
			..Default::default()
		},
		"settings" => InterfaceTweaksOutput {
			output: Output {
				panel: panel(stored, false),
				..Default::default()
			},
			..Default::default()
		},
		"save" => {
			let settings = Settings {
				// A missing value (Save run without the form) keeps the saved choice.
				mentions: input.value("mentions").map_or(stored.mentions, |v| v == "true"),
				typing: input.value("typing").map_or(stored.typing, |v| v == "true"),
			};
			let mut output = Output {
				panel: panel(settings, true),
				..Default::default()
			};
			if output.set_storage_json(&settings).is_err() {
				return InterfaceTweaksOutput::default();
			}
			InterfaceTweaksOutput {
				output,
				interface_tweaks: Some(settings.tweaks()),
			}
		}
		_ => InterfaceTweaksOutput::default(),
	}
}

serein_extension_sdk::export!(handle);
'''

SETTINGS = [
    ("override-forum-defaults", "OverrideForumDefaults", "Use my forum defaults",
     "Choose the layout and sort order forums open with. You can still change them per forum.",
     "Open **Settings** from the plugin to choose List or Gallery and Recently Active or Date Posted "
     "(defaults: List, Recently Active, the same as Vencord).", FORUM_RS),
    ("role-color-everywhere", "RoleColorEverywhere", "Show role colors",
     "Shows members' role colors in user mentions and the typing indicator.",
     "Open **Settings** from the plugin to turn mentions or the typing indicator off. "
     "Vencord's member list, voice user and reaction coloring aren't available on Serein.", ROLE_RS),
]


def manifest(pid, vname, label, settings):
    actions = [{"id": "activate", "label": label, "surface": "activation"}]
    caps = ["interface_tweaks"]
    if not settings:
        actions.append({"id": "about", "label": "About", "surface": "panel"})
    if settings:
        caps.append("storage")
        actions += [
            {"id": "settings", "label": "Settings", "surface": "panel"},
            {"id": "save", "label": "Save", "surface": "panel"},
        ]
    return {
        "api_version": 1,
        "id": pid,
        "name": vname,
        "version": VERSION,
        "author": "Serein port of the Vencord plugin",
        "license": "MIT OR Apache-2.0",
        "source": f"https://vencord.dev/plugins/{vname}",
        "kind": "plugin",
        "capabilities": caps,
        "actions": actions,
    }


def simple_rs(tweaks, about):
    listed = ", ".join(f"InterfaceTweak::{t}" for t in tweaks)
    return f'''use serein_extension_sdk::{{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output}};

const ABOUT: &str = {rust_str(about)};

// Serein implements the behavior; activation only asks for it while the plugin is enabled.
fn handle(input: Invocation) -> InterfaceTweaksOutput {{
	match input.action.as_str() {{
		"activate" => InterfaceTweaksOutput {{
			interface_tweaks: Some(vec![{listed}]),
			..Default::default()
		}},
		"about" => InterfaceTweaksOutput {{
			output: Output {{
				panel: vec![Element::Text {{
					text: ABOUT.into(),
				}}],
				..Default::default()
			}},
			..Default::default()
		}},
		_ => InterfaceTweaksOutput::default(),
	}}
}}

serein_extension_sdk::export!(handle);
'''


def write(pid, vname, label, desc, notes, rs, settings):
    d = ROOT / pid
    (d / "src").mkdir(parents=True, exist_ok=True)
    (d / "Cargo.toml").write_text(f'''[package]
name = "{pid}"
version = "{VERSION}"
edition = "2024"
license = "MIT OR Apache-2.0"

[lib]
crate-type = ["cdylib"]

[dependencies]
serein-extension-sdk.workspace = true
{"serde.workspace = true" + chr(10) if settings else ""}''', encoding="utf-8", newline="\n")
    (d / "manifest.json").write_text(json.dumps(manifest(pid, vname, label, settings), indent=2) + "\n",
                                     encoding="utf-8", newline="\n")
    (d / "description.txt").write_text(VENCORD[pid] + "\n", encoding="utf-8", newline="\n")
    rs = rs.replace("__ABOUT__", rust_str(about_text(pid, desc, notes)))
    (d / "src/lib.rs").write_text(rs, encoding="utf-8", newline="\n")
    readme = f"""# {vname}

> Vencord: {VENCORD[pid]}

On Serein: {desc}

{notes + chr(10) + chr(10) if notes else ""}Requires the `interface_tweaks` permission{" and `storage` for its settings" if settings else ""}. Serein performs the
behavior itself; enabling the plugin turns it on and disabling the plugin turns it off. It reads
no messages and makes no requests.

Written from scratch for Serein after the Vencord plugin of the same name
(<https://vencord.dev/plugins/{vname}>); no Vencord code is used.
"""
    (d / "README.md").write_text(readme, encoding="utf-8", newline="\n")
    return pid


ids = [write(p, v, l, d, n, simple_rs(t, about_text(p, d, n)), False) for p, v, l, t, d, n in SIMPLE]
ids += [write(p, v, l, d, n, rs, True) for p, v, l, d, n, rs in SETTINGS]

# ---- Vencord Tweaks: every feature in one package, chosen from a settings panel ----

BUNDLE_RS = r'''use serde::{Deserialize, Serialize};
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
__FEATURES__];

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
'''

features = [(p, v, about_text(p, d, n), t) for p, v, _l, t, d, n in SIMPLE]
features += [
    ("override-forum-defaults", "OverrideForumDefaults",
     about_text("override-forum-defaults", "Forums open with the layout and sort order chosen below. "
                "You can still change them per forum.", ""), []),
    ("role-color-everywhere", "RoleColorEverywhere",
     about_text("role-color-everywhere", "Role colors in user mentions and the typing indicator.",
                "Member list, voice user and reaction coloring aren't available on Serein."),
     ["UserMentionRoleColors", "TypingRoleColors"]),
]
features += [
    ("platform-indicators", "PlatformIndicators",
     "Vencord: Adds platform indicators (Desktop, Mobile, Web...) to users\n\nOn Serein: Desktop, "
     "mobile, web and VR icons after names in the member list, DM list and chat messages, in the "
     "person's status colour. Needs the Serein Mods build; not shown on profile cards yet.",
     ["PlatformIndicators"]),
    ("relationship-notifier", "RelationshipNotifier",
     "Vencord: Notifies you when a friend, group chat, or server removes you.\n\nOn Serein: an alert "
     "when a friend removes you, or you leave a server or group without doing it yourself (kicked, "
     "banned, server deleted). Removals you make yourself stay quiet. Only while Serein is open; "
     "no list of removals that happened while it was closed. Needs the Serein Mods build.",
     ["RelationshipNotifier"]),
    ("better-sessions", "BetterSessions",
     "Vencord: Enhances the sessions (devices) menu. Allows you to view exact timestamps, give each "
     "session a custom name, and receive notifications about new sessions.\n\nOn Serein: press "
     "Ctrl+Shift+F9 for the Serein Mods window with your logged-in devices, exact last-used times, "
     "names you choose. Alerts you about new logins, checked every 10 minutes "
     "while Serein is open. To log a device out, use Discord's own Devices settings. Needs the "
     "Serein Mods build.",
     ["BetterSessions"]),
    ("spotify-controls", "SpotifyControls",
     "Vencord: Adds a Spotify player above the account panel\n\nOn Serein: the same, for the Spotify "
     "account linked in Discord's Connections. Play, pause, skip, seek, shuffle and repeat need "
     "Spotify Premium (Spotify's rule). Needs the Serein Mods build.",
     ["SpotifyControls"]),
    ("spotify-share-commands", "SpotifyShareCommands",
     "Vencord: Share your current Spotify track, album or artist via slash command (/track, /album, "
     "/artist)\n\nOn Serein: the same three commands, for the Spotify account linked in Discord. "
     "Needs the Serein Mods build.",
     ["SpotifyShareCommands"]),
    ("decor", "Decor",
     "Vencord: Create and use your own custom avatar decorations, or pick your favorite from the "
     "presets.\n\nOn Serein: shows other people's Decor decorations (still images) when they have "
     "no Discord decoration. Choosing your own needs Vencord or the Decor website. Needs the Serein "
     "Mods build.",
     ["Decor"]),
    ("voice-messages", "VoiceMessages",
     "Vencord: Allows you to send voice messages like on mobile. To do so, right click the upload "
     "button and click Send Voice Message\n\nOn Serein: a microphone button beside the attach button. "
     "Click to record, click again to send, right-click to discard. Uses your default microphone. "
     "Needs the Serein Mods build.",
     ["VoiceMessages"]),
    ("call-timer", "CallTimer",
     "Vencord: Adds a timer to vcs\n\nOn Serein: \"Voice Connected\" shows how long you've been "
     "in the call. Needs the Serein Mods build.",
     ["CallTimer"]),
    ("show-hidden-channels", "ShowHiddenChannels",
     "Vencord: Show channels that you do not have access to view.\n\nOn Serein: channels you can't "
     "open are listed in their categories with a lock, like Serein's own \"Show hidden channels\" "
     "setting. You still can't read them. Needs the Serein Mods build.",
     ["ShowHiddenChannels"]),
]
features.sort(key=lambda f: f[1].lower())
rows = "".join(
    f"\tFeature {{\n\t\tid: {rust_str(p)},\n\t\tname: {rust_str(v)},\n\t\tabout: {rust_str(a)},\n"
    f"\t\ttweaks: &[{', '.join('InterfaceTweak::' + t for t in tw)}],\n\t}},\n"
    for p, v, a, tw in features
)
bundle = ROOT / "vencord-tweaks"
(bundle / "src").mkdir(parents=True, exist_ok=True)
(bundle / "src/lib.rs").write_text(BUNDLE_RS.replace("__FEATURES__", rows), encoding="utf-8", newline="\n")
(bundle / "Cargo.toml").write_text(f'''[package]
name = "vencord-tweaks"
version = "{VERSION}"
edition = "2024"
license = "MIT OR Apache-2.0"

[lib]
crate-type = ["cdylib"]

[dependencies]
serein-extension-sdk.workspace = true
serde.workspace = true
''', encoding="utf-8", newline="\n")
(bundle / "manifest.json").write_text(json.dumps({
    "api_version": 1,
    "id": "vencord-tweaks",
    "name": "Vencord Tweaks",
    "version": VERSION,
    "author": "Serein port of Vencord plugins",
    "license": "MIT OR Apache-2.0",
    "source": "https://vencord.dev/plugins",
    "kind": "plugin",
    "capabilities": ["interface_tweaks", "storage"],
    "actions": [
        {"id": "activate", "label": "Turn on my chosen Vencord plugins", "surface": "activation"},
        {"id": "settings", "label": "Choose Vencord plugins", "surface": "panel"},
        {"id": "save", "label": "Save", "surface": "panel"},
        {"id": "all-on", "label": "Turn all on", "surface": "panel"},
        {"id": "all-off", "label": "Turn all off", "surface": "panel"},
    ],
}, indent=2) + "\n", encoding="utf-8", newline="\n")
(bundle / "description.txt").write_text(
    "24 Vencord plugins in one: AlwaysExpandRoles, BetterFolders, BetterGifPicker, BetterSessions, "
    "BetterUploadButton, BiggerStreamPreview, CallTimer, Decor, MessageClickActions, NoBlockedMessages, NoPendingCount, "
    "NoProfileThemes, NoTypingAnimation, OnePingPerDM, OverrideForumDefaults, PlatformIndicators, "
    "RelationshipNotifier, RoleColorEverywhere, ShowHiddenChannels, SilentTyping, SpotifyControls, "
    "SpotifyShareCommands, TypingTweaks and VoiceMessages. Nine of them need the Serein Mods build.\n",
    encoding="utf-8", newline="\n")
(bundle / "README.md").write_text(
    "# Vencord Tweaks\n\nAll 24 Vencord features in one package: import it once, approve it once, then open "
    "its settings (the gear on its card). On the Serein Mods build every Vencord plugin is its own card "
    "with a switch, like the Extensions page, and a search box; click a card for Vencord's description "
    "and what it does on Serein. Other builds show a checkbox list instead. Everything starts switched "
    "on.\n\nRequires `interface_tweaks` "
    "and `storage` (to remember your choices). It reads no messages and makes no requests.\n\n"
    "Written from scratch for Serein after the Vencord plugins of the same names; no Vencord code is used.\n",
    encoding="utf-8", newline="\n")
ids.append("vencord-tweaks")

cargo = ROOT / "Cargo.toml"
text = cargo.read_text(encoding="utf-8")
for pid in ids:
    line = f'\t"{pid}",\n'
    if line not in text:
        text = text.replace("]\nresolver", line + "]\nresolver", 1)
cargo.write_text(text, encoding="utf-8", newline="\n")
print("\n".join(ids))
