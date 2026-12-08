use serein_extension_sdk::{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output};

const ABOUT: &str = "Vencord: Hide that you are typing\n\nOn Serein: Others don't see you typing.\n\nAlways on while enabled; there's no chat-bar toggle button.";

// Serein implements the behavior; activation only asks for it while the plugin is enabled.
fn handle(input: Invocation) -> InterfaceTweaksOutput {
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(vec![InterfaceTweak::SilentTyping]),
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
