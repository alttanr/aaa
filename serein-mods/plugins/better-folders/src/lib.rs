use serein_extension_sdk::{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output};

const ABOUT: &str = "Vencord: Shows server folders on dedicated sidebar and adds folder related improvements\n\nOn Serein: Opening a server folder closes the other open folders.\n\nOnly BetterFolders' \"close other folders\" option exists on Serein; the dedicated folder sidebar does not.";

// Serein implements the behavior; activation only asks for it while the plugin is enabled.
fn handle(input: Invocation) -> InterfaceTweaksOutput {
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(vec![InterfaceTweak::SingleOpenFolder]),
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
