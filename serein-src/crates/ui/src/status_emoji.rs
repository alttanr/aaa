//! Custom status emoji painted before the status text, and the editor's emoji button.
use crate::avatars::Avatars;
use std::borrow::Cow;

/// Artwork for the emoji leading a custom status, if it has one. Fetch it before a row's
/// closures borrow the image cache. Server emoji show their still image.
pub(crate) fn art(
	ctx: &egui::Context,
	avatars: &mut Avatars,
	text: &str,
	size: f32,
	demo: bool,
) -> Option<egui::Image<'static>> {
	let emoji = model::split_custom_status(text).0?;
	match emoji.id {
		Some(id) => avatars.custom_image(ctx, id, size, demo),
		None => crate::emoji::image(ctx, emoji.name, size),
	}
}

/// Adds the status emoji to a left-to-right row and returns the text to label after it.
/// Text that is not a custom status comes back unchanged. Without artwork a Unicode emoji
/// stays in the text, and a server emoji still loading keeps its space.
pub(crate) fn lead<'a>(
	ui: &mut egui::Ui,
	art: Option<egui::Image<'static>>,
	text: &'a str,
	size: f32,
) -> Cow<'a, str> {
	let (emoji, rest) = model::split_custom_status(text);
	let Some(emoji) = emoji else {
		return Cow::Borrowed(text);
	};
	if let Some(art) = art {
		ui.add(art.fit_to_exact_size(egui::Vec2::splat(size)))
			.on_hover_text(emoji.label());
		return Cow::Borrowed(rest);
	}
	if emoji.id.is_some() {
		ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
		return Cow::Borrowed(rest);
	}
	Cow::Owned(if rest.is_empty() {
		emoji.name.to_owned()
	} else {
		format!("{} {rest}", emoji.name)
	})
}

/// The status as plain text, for hover text and accessibility labels.
pub(crate) fn plain(text: &str) -> Cow<'_, str> {
	model::custom_status_plain(text)
}

/// One left-to-right line: the status emoji, then the truncated status text.
pub(crate) fn line(
	ui: &mut egui::Ui,
	avatars: &mut Avatars,
	text: &str,
	font_size: f32,
	color: egui::Color32,
	demo: bool,
) -> egui::Response {
	let size = font_size + 4.0;
	let image = art(ui.ctx(), avatars, text, size, demo);
	ui.horizontal(|ui| {
		ui.spacing_mut().item_spacing.x = 4.0;
		let words = lead(ui, image, text, size);
		if !words.is_empty() {
			ui.add(
				egui::Label::new(egui::RichText::new(words).size(font_size).color(color))
					.truncate()
					.selectable(false),
			);
		}
	})
	.response
}

/// The custom status editor's emoji button: the chosen emoji, or a smiley inviting one.
pub(crate) fn button(
	ui: &mut egui::Ui,
	avatars: &mut Avatars,
	emoji: Option<model::StatusEmoji<'_>>,
	open: bool,
	demo: bool,
) -> egui::Response {
	let colors = crate::design::palette(ui);
	let label = crate::i18n::translate("emoji-picker-unicode-button-with-choose-emoji");
	let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(32.0), egui::Sense::click());
	response.widget_info(|| {
		egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label)
	});
	let hot = ui.is_enabled() && (response.hovered() || response.has_focus());
	if hot || open {
		ui.painter().rect_filled(rect, 6, colors.hover);
	}
	let inner = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(22.0));
	match emoji {
		Some(emoji) => {
			let image = match emoji.id {
				Some(id) => avatars.custom_image(ui.ctx(), id, 22.0, demo),
				None => crate::emoji::image(ui.ctx(), emoji.name, 22.0),
			};
			match image {
				Some(image) => image.paint_at(ui, inner),
				// Outside the bundled set: the raw glyph keeps the choice visible.
				None if emoji.id.is_none() => {
					ui.painter().text(
						rect.center(),
						egui::Align2::CENTER_CENTER,
						emoji.name,
						egui::FontId::proportional(18.0),
						colors.text_strong,
					);
				}
				// Server artwork still loading.
				None => {}
			}
		}
		None => crate::icons::paint(
			ui.painter(),
			crate::icons::Icon::Smile,
			inner,
			if hot || open {
				colors.text_strong
			} else {
				colors.muted
			},
		),
	}
	response.on_hover_text(label)
}
