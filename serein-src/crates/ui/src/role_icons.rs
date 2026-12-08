//! Role icons beside member names (Serein Mods), as Discord shows them: the member's highest
//! role with an icon, after their name in chat headers and the member list, with the role's
//! name on hover. Images go through the shared artwork cache (`role-icon-{role}-{hash}`).
use model::role_icons::{Icon, Shown};

/// Cozy message header.
pub(crate) const CHAT: f32 = 20.0;
/// Compact message rows.
pub(crate) const COMPACT: f32 = 16.0;
/// Member list rows.
pub(crate) const MEMBER: f32 = 16.0;

/// Room the icon takes after a name, including the gap before it; 0 when there is none.
pub(crate) fn width(ui: &egui::Ui, shown: Option<&Shown>, size: f32) -> f32 {
	shown.map_or(0.0, |_| size + ui.spacing().item_spacing.x)
}

/// Paints the icon at `size`, with the role's name as its tooltip.
pub(crate) fn show(
	ui: &mut egui::Ui,
	avatars: &mut crate::avatars::Avatars,
	shown: &Shown,
	size: f32,
	demo: bool,
) -> egui::Response {
	let response = match &shown.icon {
		Icon::Image(_) => avatars.show_icon(ui, shown.icon.key(shown.role), size, demo, &shown.name),
		Icon::Unicode(emoji) => match crate::emoji::image(ui.ctx(), emoji, size) {
			Some(image) => ui.add(image),
			None => ui.add(
				egui::Label::new(egui::RichText::new(emoji).size(size * 0.8)).selectable(false),
			),
		},
	};
	response.on_hover_text(&shown.name)
}

/// [`show`] centred on a row `height` tall, for top-aligned headers.
pub(crate) fn show_centered(
	ui: &mut egui::Ui,
	avatars: &mut crate::avatars::Avatars,
	shown: &Shown,
	size: f32,
	height: f32,
	demo: bool,
) -> egui::Response {
	ui.allocate_ui_with_layout(
		egui::vec2(size, height.max(size)),
		egui::Layout::left_to_right(egui::Align::Center),
		|ui| show(ui, avatars, shown, size, demo),
	)
	.inner
}
