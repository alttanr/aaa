use serein_extension_sdk::{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output};

const ABOUT: &str = "Vencord: Show avatars and role colours in the typing indicator\n\nOn Serein: Names in the typing indicator use their highest colored role.\n\nAvatars in the typing indicator aren't available on Serein.";

// Serein implements the behavior; activation only asks for it while the plugin is enabled.
fn handle(input: Invocation) -> InterfaceTweaksOutput {
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(vec![InterfaceTweak::TypingRoleColors]),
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
