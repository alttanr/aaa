use serein_extension_sdk::{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output};

const ABOUT: &str = "Vencord: Hides all blocked/ignored messages from chat completely\n\nOn Serein: Messages from users you blocked are left out of conversations.";

// Serein implements the behavior; activation only asks for it while the plugin is enabled.
fn handle(input: Invocation) -> InterfaceTweaksOutput {
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(vec![InterfaceTweak::HiddenBlockedMessages]),
			..Default::default()
		},
		"about" => InterfaceTweaksOutput {
			output: Output {
				panel: vec![Element::Text {
					text: ABOUT.into(),
				}],
				..Default::default()
			},
			..Default::default()
		},
		_ => InterfaceTweaksOutput::default(),
	}
}

serein_extension_sdk::export!(handle);
