use serein_extension_sdk::{Element, InterfaceTweak, InterfaceTweaksOutput, Invocation, Output};

const ABOUT: &str = "Vencord: Makes the gif picker open the favourite category by default\n\nOn Serein: The GIF picker opens on your saved GIFs.";

// Serein implements the behavior; activation only asks for it while the plugin is enabled.
fn handle(input: Invocation) -> InterfaceTweaksOutput {
	match input.action.as_str() {
		"activate" => InterfaceTweaksOutput {
			interface_tweaks: Some(vec![InterfaceTweak::GifFavoritesFirst]),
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
