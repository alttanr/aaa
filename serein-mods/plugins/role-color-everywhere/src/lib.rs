use serde::{Deserialize, Serialize};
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
			text: "Vencord: Adds the top role color anywhere possible\n\nOn Serein: Shows members' role colors in user mentions and the typing indicator.\n\nOpen **Settings** from the plugin to turn mentions or the typing indicator off. Vencord's member list, voice user and reaction coloring aren't available on Serein.".into(),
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
