use serde::{Deserialize, Serialize};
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
			text: "Vencord: Allows you to override default forum layout/sort order. you can still change it on a per-channel basis\n\nOn Serein: Choose the layout and sort order forums open with. You can still change them per forum.\n\nOpen **Settings** from the plugin to choose List or Gallery and Recently Active or Date Posted (defaults: List, Recently Active, the same as Vencord).".into(),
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
