//! Device update preferences and host-owned status. No transport or filesystem work lives here.
use crate::{MessagingUi, design, icons};

/// Serein Mods: the aaa build (`SEREIN_MODS_AAA` set) updates from its own releases.
const AAA: bool = option_env!("SEREIN_MODS_AAA").is_some();

/// One release in the update log, already reduced to plain text by the host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LogEntry {
	pub version: String,
	/// `YYYY-MM-DD`, empty when the release has no publish date.
	pub date: String,
	/// Section headings ("Features", "Bug Fixes") with their bullet points.
	pub sections: Vec<(String, Vec<String>)>,
}

pub struct Updates {
	pub auto_update: bool,
	pub nightly: bool,
	pub status: String,
	pub busy: bool,
	pub available: bool,
	pub ready: bool,
	pub supported: bool,
	pub flatpak: bool,
	pub linux_update_cmd: Option<String>,
	pub progress: Option<f32>,
	pub check_requested: bool,
	pub download_requested: bool,
	pub restart_requested: bool,
	pub copied_diagnostics: Option<f64>,
	/// Feedback for the copy button of the diagnostic log's recent lines.
	pub copied_log: Option<f64>,
	pub copied_command: Option<f64>,
	/// Ready flag the sidebar banner was dismissed at, so a later stage prompts again.
	pub banner_dismissed: Option<bool>,
	/// Recent releases on the selected channel, newest first.
	pub log: Vec<LogEntry>,
	/// Serein Mods (aaa): older releases that can be installed again, newest first, as
	/// (version, date, whether it stays installed instead of updating itself back).
	pub older: Vec<(String, String, bool)>,
	/// Serein Mods (aaa): the older version chosen on the page, for the updater to install.
	pub downgrade_requested: Option<String>,
	/// Serein Mods (aaa): the version the owner went back to; updates wait while it is set.
	pub held: Option<String>,
	pub return_to_latest: bool,
}
impl Default for Updates {
	fn default() -> Self {
		Self {
			auto_update: false,
			nightly: true,
			status: "Updates have not been checked yet.".into(),
			busy: false,
			available: false,
			ready: false,
			supported: false,
			flatpak: false,
			linux_update_cmd: None,
			progress: None,
			check_requested: false,
			download_requested: false,
			restart_requested: false,
			copied_diagnostics: None,
			copied_log: None,
			copied_command: None,
			banner_dismissed: None,
			log: Vec::new(),
			older: Vec::new(),
			downgrade_requested: None,
			held: None,
			return_to_latest: false,
		}
	}
}
impl MessagingUi {
	/// Whether the account card grows an update row, which it does only while Serein's own
	/// title bar is hidden: the title-bar button is the only other place the prompt appears.
	pub(super) fn shows_update_banner(&mut self) -> bool {
		if self.shows_title_bar() {
			return false;
		}
		if !self.updates.available && !self.updates.ready {
			self.updates.banner_dismissed = None;
			return false;
		}
		self.updates.banner_dismissed != Some(self.updates.ready)
	}

	/// Update prompt stacked into the account card, the way a call grows its own section.
	/// Tinted with the accent colour (rather than plain link-coloured text on the card's flat
	/// background) so it reads as a distinct, tappable banner instead of a stray line of text.
	pub(super) fn update_banner(&mut self, ui: &mut egui::Ui) {
		let ready = self.updates.ready;
		let colors = design::palette(ui);
		let (label, icon) = if ready {
			(
				"updates-shows-update-banner-restart-to-update",
				icons::Icon::Reload,
			)
		} else if self.updates.busy {
			(
				"updates-shows-update-banner-updating",
				icons::Icon::Download,
			)
		} else {
			(
				"updates-shows-update-banner-update-available",
				icons::Icon::Download,
			)
		};
		let label = crate::i18n::translate_if_key(label);
		let status = self.updates.status.clone();
		// Reserve the row and interact with it *before* the dismiss button below is added, so
		// that button (registered after, "updates-shows-update-banner-on-top") keeps first claim on an overlapping click.
		let (rect, response) =
			ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
		let hovered = response.hovered() || response.has_focus();
		ui.painter().rect_filled(
			rect,
			egui::CornerRadius {
				nw: 8,
				ne: 8,
				sw: 0,
				se: 0,
			},
			colors
				.accent
				.gamma_multiply(if hovered { 0.18 } else { 0.12 }),
		);
		let mut content = ui.new_child(
			egui::UiBuilder::new()
				.max_rect(rect.shrink2(egui::vec2(10.0, 0.0)))
				.layout(egui::Layout::left_to_right(egui::Align::Center)),
		);
		let ui = &mut content;
		ui.spacing_mut().item_spacing.x = 8.0;
		let (mark, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
		icons::paint(ui.painter(), icon, mark, colors.accent);
		ui.add(
			egui::Label::new(design::medium(ui, &label, 12.0).color(colors.accent))
				.truncate()
				.selectable(false),
		);
		let mut dismiss = false;
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			dismiss = icons::button(
				ui,
				icons::Icon::Close,
				18.0,
				&crate::i18n::translate("updates-update-banner-dismiss-update"),
			)
			.clicked();
		});
		response
			.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
		let open = !dismiss
			&& response
				.on_hover_text(crate::i18n::translate_if_key(&status))
				.clicked();
		if dismiss {
			self.updates.banner_dismissed = Some(ready);
		}
		if open {
			self.open_update_settings();
		}
	}

	/// Gateway-recovery notice stacked into the account card, styled like the update banner but
	/// tinted with the warning colour. The whole row requests an immediate reconnect.
	/// `connecting`: the saved navigation is shown while the first connection is still being
	/// made, which a reconnect request cannot speed up, so the row is a plain status.
	pub(super) fn reconnecting_banner(&mut self, ui: &mut egui::Ui, first: bool, connecting: bool) {
		let colors = design::palette(ui);
		let label = if connecting {
			format!(
				"{}…",
				crate::i18n::translate("main-restoring-connecting-to-discord")
			)
		} else {
			crate::i18n::translate("reconnecting")
		};
		let action = crate::i18n::translate("reconnect-now");
		let tint = if connecting {
			colors.muted
		} else {
			colors.warning
		};
		let (rect, response) = ui.allocate_exact_size(
			egui::vec2(ui.available_width(), 32.0),
			if connecting {
				egui::Sense::hover()
			} else {
				egui::Sense::click()
			},
		);
		let hovered = !connecting && (response.hovered() || response.has_focus());
		let top = if first { 8 } else { 0 };
		ui.painter().rect_filled(
			rect,
			egui::CornerRadius {
				nw: top,
				ne: top,
				sw: 0,
				se: 0,
			},
			tint.gamma_multiply(if hovered { 0.18 } else { 0.12 }),
		);
		let mut content = ui.new_child(
			egui::UiBuilder::new()
				.max_rect(rect.shrink2(egui::vec2(10.0, 0.0)))
				.layout(egui::Layout::left_to_right(egui::Align::Center)),
		);
		let ui = &mut content;
		ui.spacing_mut().item_spacing.x = 8.0;
		let (mark, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
		icons::paint(ui.painter(), icons::Icon::Reload, mark, tint);
		ui.add(
			egui::Label::new(design::medium(ui, &label, 12.0).color(tint))
				.truncate()
				.selectable(false),
		);
		if connecting {
			response.widget_info(|| {
				egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), &label)
			});
			return;
		}
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			let color = if hovered {
				colors.warning
			} else {
				colors.warning.gamma_multiply(0.75)
			};
			ui.add(
				egui::Label::new(design::medium(ui, &action, 11.0).color(color))
					.truncate()
					.selectable(false),
			);
		});
		response.widget_info(|| {
			egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &action)
		});
		if response.clicked() {
			self.reconnect_requested = true;
		}
	}

	/// Formats system and client environment details for GitHub issue reports.
	pub fn diagnostic_info(&self, ctx: &egui::Context) -> String {
		let os = std::env::consts::OS;
		let arch = std::env::consts::ARCH;
		let channel = match self.build.channel {
			design::Channel::Stable => "Stable",
			design::Channel::Nightly => "Nightly",
			design::Channel::Dev => "Dev",
		};
		let theme_mode = match ctx.theme() {
			egui::Theme::Dark => "Dark",
			egui::Theme::Light => "Light",
		};
		let theme_variant = design::variant().label();
		let scale = ctx.pixels_per_point();
		let update_channel = if self.updates.nightly {
			"Nightly"
		} else {
			"Production"
		};

		#[cfg(target_os = "linux")]
		let session_type = std::env::var("XDG_SESSION_TYPE")
			.map(|s| format!(" ({s})"))
			.unwrap_or_default();
		#[cfg(not(target_os = "linux"))]
		let session_type = "";

		#[cfg(target_os = "linux")]
		let package_type = if self.updates.flatpak {
			"\n- **Packaging:** Flatpak".to_owned()
		} else if let Some(cmd) = &self.updates.linux_update_cmd {
			let mgr = if cmd.contains("dnf") {
				"DNF (RPM)"
			} else if cmd.contains("apt") {
				"APT (DEB)"
			} else if cmd.contains("pacman") {
				"Pacman (Arch)"
			} else if cmd.contains("zypper") {
				"Zypper (RPM)"
			} else {
				"Native Package"
			};
			format!("\n- **Packaging:** {mgr}")
		} else {
			"\n- **Packaging:** Native / AppImage".to_owned()
		};
		#[cfg(not(target_os = "linux"))]
		let package_type = "";

		// The adapter and the preference that chose it are what graphics reports hinge on.
		let graphics = if self.gpu_adapter.is_empty() {
			String::new()
		} else {
			format!(
				"\n- **Graphics:** {} ({} preference; requested API: {}{})",
				self.gpu_adapter,
				self.gpu_preference.label(),
				self.startup_graphics_api.label(),
				if self.graphics_api_env_override {
					"; WGPU_BACKEND override"
				} else {
					""
				}
			)
		};

		format!(
			"- **Pheme Version:** {} ({channel})\n- **Operating System:** {os} ({arch}){session_type}{package_type}{graphics}\n- **Display Scale:** {scale:.2}\n- **Theme:** {theme_mode} ({theme_variant})\n- **Update Channel:** {update_channel}\n- **Auto Update:** {}",
			self.build.version,
			if self.updates.auto_update {
				"Enabled"
			} else {
				"Disabled"
			}
		)
	}

	/// Copies formatted diagnostics to clipboard and sets a temporary feedback countdown.
	pub fn copy_diagnostic_info(&mut self, ctx: &egui::Context) {
		let info = self.diagnostic_info(ctx);
		ctx.copy_text(info);
		self.updates.copied_diagnostics = Some(ctx.input(|i| i.time) + 2.5);
		ctx.request_repaint_after(std::time::Duration::from_secs(3));
	}

	/// Version, update controls and support tools: the Updates settings page, also offered on the
	/// sign-in screen.
	pub(super) fn update_settings(&mut self, ui: &mut egui::Ui, demo: bool) {
		let colors = design::palette(ui);
		design::card(ui, |ui| {
			ui.horizontal(|ui| {
				ui.spacing_mut().item_spacing.x = 14.0;
				let (badge, _) =
					ui.allocate_exact_size(egui::Vec2::splat(44.0), egui::Sense::hover());
				ui.painter()
					.rect_filled(badge, 12, colors.accent.gamma_multiply(0.16));
				if AAA {
					crate::icons::paint_pheme_logo(ui, badge.shrink(4.0), 10);
				} else {
					crate::icons::paint(
						ui.painter(),
						crate::icons::Icon::Serein,
						badge.shrink(10.0),
						colors.accent,
					);
				}
				ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
					if self.updates.ready {
						ui.add_enabled_ui(!self.updates.busy, |ui| {
							if design::button(
								ui,
								&crate::i18n::translate(
									"updates-update-settings-restart-to-update",
								),
								design::ButtonKind::Primary,
							)
							.clicked()
							{
								self.updates.restart_requested = true;
							}
						});
					} else if self.updates.available && self.updates.supported {
						ui.add_enabled_ui(!self.updates.busy, |ui| {
							if design::button(
								ui,
								&crate::i18n::translate("updates-update-settings-download-update"),
								design::ButtonKind::Primary,
							)
							.clicked()
							{
								self.updates.download_requested = true;
							}
						});
					} else {
						let allowed = (!cfg!(debug_assertions) || demo) && !self.updates.busy;
						ui.add_enabled_ui(allowed, |ui| {
							if design::button(
								ui,
								&crate::i18n::translate(
									"updates-update-settings-check-for-updates",
								),
								design::ButtonKind::Outline,
							)
							.on_disabled_hover_text(crate::i18n::translate_if_key(
								if cfg!(debug_assertions) && !demo {
									"updates-update-settings-update-checks-are-disabled-in-debug-builds"
								} else {
									"updates-update-settings-finish-the-current-update-before-checking-again"
								},
							))
							.clicked()
							{
								self.updates.check_requested = true;
							}
						});
					}
					if self.updates.busy {
						ui.add(egui::Spinner::new().size(16.0));
					}
					// Reserve the action's width before laying out the status beside it.
					ui.vertical(|ui| {
						ui.spacing_mut().item_spacing.y = 2.0;
						ui.label(
							design::semibold(
								ui,
								format!("{} {}", if AAA { "Pheme" } else { "Serein" }, self.build.version),
								17.0,
							)
								.color(colors.text_strong),
						);
						ui.add(
							egui::Label::new(
								egui::RichText::new(&self.updates.status)
									.size(13.0)
									.color(colors.muted),
							)
							.truncate(),
						);
					});
				});
			});
			if let Some(progress) = self.updates.progress {
				ui.add_space(10.0);
				ui.add(
					egui::ProgressBar::new(progress)
						.desired_height(6.0)
						.corner_radius(3)
						.fill(colors.accent),
				);
			}
			if self.updates_save_failed && !demo {
				ui.add_space(10.0);
				design::notice(
					ui,
					design::Level::Warning,
					&crate::i18n::translate(
						"updates-update-settings-could-not-load-or-save-update-preferences-changes-may-not",
					),
				);
			}
		});
		if !AAA {
			self.update_log(ui);
		}
		self.older_versions(ui);
		self.aaa_changelog(ui);
		design::group(
			ui,
			&crate::i18n::translate("updates-update-settings-preferences"),
			|ui| {
				ui.add_enabled_ui(self.updates.supported || demo, |ui| {
					design::switch(
						ui,
						if AAA { "Automatic updates" } else { "updates-update-settings-auto-update" },
						Some(if AAA {
							"Download new versions by themselves. Turn this off to stay on the version you have; Pheme still tells you when a new one is out."
						} else {
							"updates-update-settings-download-updates-in-the-background-restart-when-you-are-ready"
						}),
						&mut self.updates.auto_update,
					);
				});
				// Serein Mods: aaa has one release channel, so there is nothing to choose.
				if !AAA {
				design::card_divider(ui);
				design::row(
					ui,
					"updates-update-settings-release-channel",
					Some(if self.updates.nightly {
						"updates-update-settings-early-builds-with-the-newest-changes-nightly-releases-can-be"
					} else {
						"updates-update-settings-published-stable-releases-switching-channels-never-installs-an-older-ver"
					}),
					|ui| {
						crate::design::Select::from_id_salt("update-release-channel")
							.selected_text(crate::i18n::translate_if_key(
								&(if self.updates.nightly {
									crate::i18n::translate("updates-update-settings-nightly")
								} else {
									crate::i18n::translate("updates-update-settings-production")
								}),
							))
							.width(ui.available_width().min(160.0))
							.show_ui(ui, |ui| {
								ui.selectable_value(
									&mut self.updates.nightly,
									false,
									crate::i18n::translate("updates-update-settings-production"),
								);
								ui.selectable_value(
									&mut self.updates.nightly,
									true,
									crate::i18n::translate("updates-update-settings-nightly"),
								);
							});
					},
				);
				}
				if !demo {
					if self.updates.flatpak {
						design::hint(
							ui,
							&crate::i18n::translate(
								"updates-update-settings-flatpak-manages-updates-via-its-repository-run-flatpak-update-or",
							),
						);
					} else if !self.updates.supported {
						if let Some(cmd) = &self.updates.linux_update_cmd {
							design::card_divider(ui);
							let copied_cmd = self
								.updates
								.copied_command
								.is_some_and(|until| ui.input(|i| i.time) < until);
							let cmd = cmd.clone();
							design::row(
								ui,
								"updates-update-settings-package-manager-updates",
								Some(
									"updates-update-settings-serein-was-installed-via-your-distribution-run-this-in-a",
								),
								|ui| {
									if design::button(
										ui,
										&crate::i18n::translate_if_key(if copied_cmd {
											"updates-update-settings-copied"
										} else {
											"updates-update-settings-copy-command"
										}),
										design::ButtonKind::Outline,
									)
									.clicked()
									{
										ui.ctx().copy_text(cmd.clone());
										self.updates.copied_command =
											Some(ui.input(|i| i.time) + 2.5);
										ui.ctx().request_repaint_after(
											std::time::Duration::from_secs(3),
										);
									}
								},
							);
							ui.add_space(6.0);
							egui::Frame::new()
								.fill(colors.base)
								.corner_radius(6)
								.inner_margin(egui::Margin::symmetric(10, 6))
								.show(ui, |ui| {
									ui.set_width(ui.available_width());
									ui.monospace(&cmd);
								});
						} else {
							design::hint(
								ui,
								&crate::i18n::translate(
									"updates-update-settings-in-app-installation-requires-a-macos-or-windows-release-package",
								),
							);
						}
					}
				}
			},
		);
		design::group(
			ui,
			&crate::i18n::translate("updates-update-settings-support-diagnostics"),
			|ui| {
				let copied = self
					.updates
					.copied_diagnostics
					.is_some_and(|until| ui.input(|i| i.time) < until);
				let mut copying = false;
				let mut saving = false;
				design::row(
					ui,
					"updates-update-settings-issue-diagnostics",
					Some(
						"updates-update-settings-copy-system-and-client-environment-details-formatted-for-github-issue",
					),
					|ui| {
						if design::button(
							ui,
							&crate::i18n::translate("updates-update-settings-save-diagnostics"),
							design::ButtonKind::Outline,
						)
						.clicked()
						{
							saving = true;
						}
						if design::button(
							ui,
							&crate::i18n::translate_if_key(if copied {
								"updates-update-settings-copied"
							} else {
								"updates-update-settings-copy"
							}),
							design::ButtonKind::Outline,
						)
						.clicked()
						{
							copying = true;
						}
					},
				);
				if copying {
					self.copy_diagnostic_info(ui.ctx());
				}
				if saving {
					self.diagnostics_save_requested = true;
				}
				if let Some(path) = &self.diagnostics_saved_path {
					// The file the owner should attach; naming it is enough, no new copy needed.
					let colors = design::palette(ui);
					ui.add_space(4.0);
					ui.add(
						egui::Label::new(egui::RichText::new(path).size(12.0).color(colors.muted))
							.wrap(),
					);
				}
				design::card_divider(ui);
				let copied_log = self
					.updates
					.copied_log
					.is_some_and(|until| ui.input(|i| i.time) < until);
				design::row(
					ui,
					"updates-update-settings-diagnostic-log",
					Some(if self.diagnostics_log_failed {
						"updates-update-settings-the-log-folder-could-not-be-written"
					} else {
						"updates-update-settings-timings-stages-and-failures-in-one-local-file-no-account-channel-or"
					}),
					|ui| {
						crate::design::Select::from_id_salt("diagnostic-log-level")
							.selected_text(log_level_label(self.diagnostics_log))
							.width(ui.available_width().min(160.0))
							.show_ui(ui, |ui| {
								for level in diagnostics::Level::ALL {
									ui.selectable_value(
										&mut self.diagnostics_log,
										level,
										log_level_label(level),
									);
								}
							});
					},
				);
				if self.diagnostics_log != diagnostics::Level::Off
					&& let Some(path) = &self.diagnostics_log_path
				{
					// The file is named where the owner enables the log, so a report can be found
					// without guessing which of Serein's folders holds it; a warning colour marks
					// a folder the system refused to open, whose path the host copied instead.
					let colors = design::palette(ui);
					let color = if self.diagnostics_log_open_failed {
						colors.warning
					} else {
						colors.muted
					};
					ui.add_space(4.0);
					ui.add(
						egui::Label::new(egui::RichText::new(path).size(12.0).color(color)).wrap(),
					);
				}
				design::card_divider(ui);
				design::row(
					ui,
					"updates-update-settings-copy-recent-lines",
					None,
					|ui| {
						if design::button(
							ui,
							&crate::i18n::translate_if_key(if copied_log {
								"updates-update-settings-copied"
							} else {
								"updates-update-settings-copy"
							}),
							design::ButtonKind::Outline,
						)
						.clicked()
						{
							ui.ctx().copy_text(diagnostics::recent(200));
							self.updates.copied_log = Some(ui.input(|i| i.time) + 2.5);
							ui.ctx()
								.request_repaint_after(std::time::Duration::from_secs(3));
						}
						if design::button(
							ui,
							&crate::i18n::translate("updates-update-settings-open-folder"),
							design::ButtonKind::Outline,
						)
						.clicked()
						{
							self.open_log_folder_requested = true;
						}
					},
				);
			},
		);
	}
}

/// The interface name of each diagnostic log level.
fn log_level_label(level: diagnostics::Level) -> String {
	crate::i18n::translate(match level {
		diagnostics::Level::Off => "updates-update-settings-log-off",
		diagnostics::Level::Error => "updates-update-settings-log-errors",
		diagnostics::Level::Warn => "updates-update-settings-log-warnings",
		diagnostics::Level::Info => "updates-update-settings-log-events",
		diagnostics::Level::Debug => "updates-update-settings-log-everything",
	})
}

impl MessagingUi {
	/// What changed between the running build and the newest release; hidden when up to date.
	fn update_log(&self, ui: &mut egui::Ui) {
		if self.updates.log.is_empty() {
			return;
		}
		let colors = design::palette(ui);
		design::group(ui, &crate::i18n::translate("updates-update-log"), |ui| {
			for (index, entry) in self.updates.log.iter().enumerate() {
				if index > 0 {
					design::card_divider(ui);
				}
				let title = format!("{} {}", if AAA { "Pheme" } else { "Serein" }, entry.version);
				egui::CollapsingHeader::new(
					design::semibold(ui, &title, 14.0).color(colors.text_strong),
				)
				.id_salt(("update-log", &entry.version))
				.default_open(index == 0)
				.show(ui, |ui| {
					if !entry.date.is_empty() {
						ui.label(
							egui::RichText::new(&entry.date)
								.size(12.0)
								.color(colors.muted),
						);
					}
					for (heading, items) in &entry.sections {
						if !heading.is_empty() {
							ui.add_space(4.0);
							ui.label(design::semibold(ui, heading, 13.0).color(colors.text_strong));
						}
						for item in items {
							ui.horizontal_top(|ui| {
								ui.label(egui::RichText::new("•").size(13.0).color(colors.muted));
								ui.add(
									egui::Label::new(egui::RichText::new(item).size(13.0)).wrap(),
								);
							});
						}
					}
				});
			}
		});
	}

	/// Serein Mods (aaa): installs an older release again, and returns to the latest. Every
	/// download is checked against its release's checksums, like an update.
	fn older_versions(&mut self, ui: &mut egui::Ui) {
		if !AAA || !self.updates.supported {
			return;
		}
		let colors = design::palette(ui);
		if let Some(held) = self.updates.held.clone() {
			design::group(ui, "Older version", |ui| {
				ui.label(
					egui::RichText::new(format!(
						"You went back to Pheme {held}. Newer versions are not installed until you return to the latest."
					))
					.size(13.0)
					.color(colors.muted),
				);
				ui.add_space(6.0);
				ui.add_enabled_ui(!self.updates.busy, |ui| {
					if design::button(ui, "Return to latest", design::ButtonKind::Primary).clicked() {
						self.updates.return_to_latest = true;
					}
				});
			});
		}
		if self.updates.older.is_empty() {
			return;
		}
		let confirm_id = ui.scope_id().with("pheme-downgrade-confirm");
		design::group(ui, "Go back to an older version", |ui| {
			egui::CollapsingHeader::new(
				egui::RichText::new(format!("{} older versions", self.updates.older.len()))
					.size(13.0),
			)
			.id_salt("pheme-older-versions")
			.default_open(false)
			.show(ui, |ui| {
				for (version, date, stays) in &self.updates.older {
					ui.horizontal(|ui| {
						ui.label(design::semibold(ui, version.as_str(), 14.0).color(colors.text_strong));
						if !date.is_empty() {
							ui.label(egui::RichText::new(date.as_str()).size(12.0).color(colors.muted));
						}
						if !stays {
							ui.label(egui::RichText::new("updates itself back").size(12.0).color(colors.muted))
								.on_hover_text("Versions before 1.2.13 don't know about going back. They update themselves to the latest at the next launch or within 6 hours.");
						}
						ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
							ui.add_enabled_ui(!self.updates.busy, |ui| {
								if design::button(ui, "Install", design::ButtonKind::Outline).clicked() {
									ui.ctx()
										.data_mut(|data| data.insert_temp(confirm_id, version.clone()));
								}
							});
						});
					});
				}
			});
		});
		let pending = ui.ctx().data(|data| data.get_temp::<String>(confirm_id));
		if let Some(version) = pending {
			let stays = self
				.updates
				.older
				.iter()
				.any(|(older, _, stays)| *older == version && *stays);
			let choice = crate::dialog::Confirm::new(
				"pheme-downgrade",
				format!("Go back to Pheme {version}?"),
				if stays {
					format!(
						"Pheme {version} downloads now and installs when Pheme restarts. Newer versions are not installed until you choose Return to latest."
					)
				} else {
					format!(
						"Pheme {version} downloads now and installs when Pheme restarts. It is older than 1.2.13, so it updates itself back to the latest at its next launch or within 6 hours."
					)
				},
			)
			.confirm_label("Go Back")
			.show(ui.ctx());
			if let Some(choice) = choice {
				ui.ctx().data_mut(|data| data.remove::<String>(confirm_id));
				if choice == crate::dialog::Choice::Confirmed {
					self.updates.downgrade_requested = Some(version);
				}
			}
		}
	}

	/// Bundled release changelog shown on the Updates settings page so past fixes and patches
	/// stay readable even when already up to date.
	fn aaa_changelog(&self, ui: &mut egui::Ui) {
		if !AAA {
			return;
		}
		let colors = design::palette(ui);
		let show_all_id = ui.scope_id().with("aaa-changelog-show-all");
		let mut show_all = ui
			.ctx()
			.data_mut(|d| d.get_temp::<bool>(show_all_id).unwrap_or(false));
		let limit = if show_all { AAA_CHANGELOG.len() } else { 3 };
		design::group(ui, "Changelog", |ui| {
			for (index, (version, date, items)) in AAA_CHANGELOG.iter().take(limit).enumerate() {
				if index > 0 {
					design::card_divider(ui);
				}
				egui::CollapsingHeader::new(
					design::semibold(ui, *version, 14.0).color(colors.text_strong),
				)
				.id_salt(("aaa-changelog", *version))
				.default_open(index == 0)
				.show(ui, |ui| {
					if !date.is_empty() {
						ui.label(
							egui::RichText::new(*date)
								.size(12.0)
								.color(colors.muted),
						);
					}
					for item in *items {
						ui.horizontal_top(|ui| {
							ui.label(egui::RichText::new("•").size(13.0).color(colors.muted));
							ui.add(
								egui::Label::new(egui::RichText::new(*item).size(13.0)).wrap(),
							);
						});
					}
				});
			}
			if AAA_CHANGELOG.len() > 3 {
				design::card_divider(ui);
				let label = if show_all {
					"Show recent 3 versions only".to_owned()
				} else {
					format!(
						"Show full changelog ({} older versions)",
						AAA_CHANGELOG.len() - 3
					)
				};
				if design::text_action(ui, &label).clicked() {
					show_all = !show_all;
					ui.ctx().data_mut(|d| d.insert_temp(show_all_id, show_all));
				}
			}
		});
	}
}

const AAA_CHANGELOG: &[(&str, &str, &[&str])] = &[
	(
		"1.2.14",
		"2026-12-11 · Patches 0151–0152",
		&[
			"Moving to Sunbird (0151): Pheme is no longer developed. Switch now installs Discord Phoenix and then Sunbird (sunbird.tools), checking both downloads first, and closes Pheme.",
			"After the switch, Pheme removes itself completely (0152): the program, settings, cache, saved logins, startup entry and shortcuts.",
		],
	),
	(
		"1.2.13",
		"2026-12-10 · Patches 0149–0150",
		&[
			"Go back to an older version (0149): Settings > Updates lists recent releases to install again. Pheme stays on the one you pick until you choose Return to latest.",
			"Automatic updates switch (0150): turn it off to get new versions only when you choose Download update.",
			"Full-download updates fixed (0149): when small patches can't be used, the full download installs again.",
		],
	),
	(
		"1.2.12",
		"2026-12-10 · Patches 0143–0148",
		&[
			"From upstream Serein (0143–0147): click a server tag to see that server's info, a sticker button in the message box, middle-click scrolling in every list, uploads and downloads up to 1 GiB with resuming downloads, and a serde update.",
			"Video crash guard (0148): a video frame or poster laid out in an unusual way in memory is copied instead of crashing the app.",
		],
	),
	(
		"1.2.11",
		"2026-12-10 · Patch 0142",
		&[
			"No fake pickup sound on private calls (0142): the Call Joined sound now waits until the person you called answers, instead of playing while it still rings.",
		],
	),
	(
		"1.2.10",
		"2026-12-10 · Patches 0140–0141",
		&[
			"Smoother screen sharing of fullscreen games (0140): frame timing is back to upstream Serein's, and frame copies run at high priority on the graphics card while you share.",
			"Fullscreen game capture (0141): whole-screen shares switch to Windows Desktop Duplication while a fullscreen program is in front. A new switch in the screen share options makes it always on.",
		],
	),
	(
		"1.2.9",
		"2026-12-10 · Patches 0138–0139",
		&[
			"Large GIFs play (0138): GIFs up to 64 MB now play, and large ones are sharper and smoother.",
			"Discord links are a setting (0139): discord:// links open in Pheme only if you turn it on in Settings > General, and they work while Pheme is open.",
			"Confirmations (0139): Pheme asks before deleting AutoMod rules or events, unbanning, using or removing boosts, and removing your banner.",
			"Fixes (0139): the saved speaking colour, switching between custom themes, watching two streams side by side, updating from older versions, avatars after minimizing, sticker search and # suggestions.",
		],
	),
	(
		"1.2.8",
		"2026-12-10 · Patches 0136–0137",
		&[
			"GIFs play again (0136): large GIFs no longer stay frozen, the GIF under the pointer always plays, and animated pictures come back after minimizing.",
			"No files left after an update (0137): the update lock file and temporary folder are removed, including leftovers from older versions.",
		],
	),
	(
		"1.2.7",
		"2026-12-10 · Patches 0133–0135",
		&[
			"Sticker display fix (0133–0134): fixed `Budget::legacy(320)` rejecting 320x320 stickers at the 256px/512KB avatar cap (regression from 0127), raised `embed:sticker-` download limit to `MAX_ANIMATED_ENCODED`, and added midpoint fallback rendering in `render_lottie` when frame 0 is transparent.",
			"Lower idle & font RAM usage (0135): purged transient CPU image buffers (`sources`, `fits`, and idle animation frames) immediately when hidden to tray or minimized, and avoided duplicating heavy fallback font faces (CJK/Noto/default) in `fonts::add_on_accent`.",
		],
	),
	(
		"1.2.6",
		"2026-12-10 · Patch 0132",
		&[
			"Windows mimalloc & runtime tuning (0132): enabled `mimalloc` on Windows to eliminate `HeapAlloc` multi-threaded lock contention, scaled Tokio worker threads (2–4) with capped blocking pool, and suppressed hidden-to-tray background repaints.",
			"UI hot-loop & memory optimizations (0132): cached `design::palette` and 0-arg Fluent i18n lookups per thread, cached OS `UtcOffset` by hour bucket and compact clock column widths, avoided per-frame allocations in `show_frame`/`extension_bridge`, freed `icons.rs`'s permanent 1.7 MB `ColorImage`, replaced cliff `fits.clear()` with oldest-pass eviction, and cleared idle spoiler blur textures.",
			"Audio, video & store optimizations (0132): eliminated per-sample `f64` timestamp math and 3.8 KB zero-fills in the realtime CPAL callback, switched `StreamAudio` to `VecDeque`, fast-pathed 1:1 stream audio resampling, removed redundant `SoftClip`/clamp passes, skipped 20% of `DeepFilterNet` dead spectral writes, preserved `Jitter` capacity, avoided `Picture::to_rgba` clone at `0°` rotation, moved `Picture::scaled` to `rayon::scope`, gated `LocalStore` legacy `pragma_table_info` checks behind `version < NATIVE_SCHEMA`, and pre-sized Gateway decompression + O(1) `READY` friend lookup.",
		],
	),
	(
		"1.2.5",
		"2026-12-10 · Patch 0131",
		&[
			"Window drag on launch/update restart fix (0131): allowed Windows `ViewportCommand::StartDrag` before `window.has_focus()` is set, so you can drag Pheme's title bar immediately after launching or restarting from an update without clicking another window first.",
		],
	),
	(
		"1.2.4",
		"2026-12-09 · Patch 0130",
		&[
			"Compact in-app changelog (0130): shows only the newest 3 versions by default on the Updates page, with a button to expand the full changelog.",
			"Lower fullscreen CPU usage (0130): routes steady-refresh repaints through paint-only frames instead of full UI layout/tessellation, disables window transparency/blur while fullscreen for direct scanout, and skips hidden fullscreen backdrop painting.",
			"Smoother window motion on captured screens (0130): widened WGC callback arrival tolerance to 25% of the frame interval so paced capture frames are no longer dropped at half FPS.",
		],
	),
	(
		"1.2.3",
		"2026-12-09 · Patch 0129",
		&[
			"Voice message input/output device fix (0129): wired Voice & Video's selected microphone and output device into voice message recording (mods_net.rs) and audio playback (audio/streaming.rs) instead of always using the OS default device.",
		],
	),
	(
		"1.2.2",
		"2026-12-09 · Patch 0128",
		&[
			"Stream viewer bubbles (0128): decoded viewer_ids from STREAM_CREATE/STREAM_UPDATE/STREAM_DELETE and rendered Discord-style overlapping viewer avatar bubbles with hover names next to LIVE stream badges.",
		],
	),
	(
		"1.2.1",
		"2026-12-09 · Patch 0127",
		&[
			"Emoji & sticker resource optimizations (0127): enabled paint-only animation updates for animated custom emojis and stickers, reused the Twemoji atlas cell on hover instead of per-hover SVG rasterization, switched static custom emojis to smaller WebP (48px), capped sticker decode at 320px, and removed per-frame String/layout allocations in reaction rows and sticker search.",
			"Multi-stream watching (0127): raised MAX_WATCHED_STREAMS from 2 to 16 so users can watch as many simultaneous streams as they open.",
		],
	),
	(
		"1.2.0",
		"2026-12-09 · Patch 0126",
		&[
			"Encrypted saved logins (0126): wrapped Windows Credential Manager tokens in per-user DPAPI + app entropy (CryptProtectData/CryptUnprotectData) and disabled plaintext token fallback on Windows.",
			"New Server & Profile features (0126): added Server Settings > Bans (view/filter/unban), AutoMod (list/toggle/create/delete keyword rules), Server Boosts (tier/count/apply/remove), Scheduled Events (in Pheme Mods), Profile Theme two-color Nitro gradient & Banner removal, and discord:// deep-link protocol handler.",
			"Obscure bug & interaction fixes (0126): fixed GUILD_MEMBER_UPDATE role updates dropped when timeout_until is absent, cleared Calls::followed on leave/reset/takeover, fixed BetterDiscord CSS parser (@import strings, @media blocks, data: URLs, descendant selectors), allowed modifier/F-key voice shortcuts while typing, excluded hidden channels from admits in CHANNEL_CREATE/UPDATE/GUILD_CREATE, preserved guild name/icon/banner on GUILD_CREATE refresh, filtered # channel autocomplete by can_view + voice/stage channels, and reserved :emoji: autocomplete slots for standard Unicode emojis.",
		],
	),
	(
		"1.1.9",
		"2026-12-09 · Patch 0125",
		&[
			"Voice channel drag/move confirmation fix (0125): updated connection.rs voice_request channel tracking on voice::Event::Moved so ConfirmSession, Leave, and AbandonSession are no longer rejected as expired after being dragged into any channel.",
			"Screenshare capture rate cap (0125): tightened Windows Graphics Capture's minimum update interval to target FPS + 2 so capture never runs more than ~2 fps above the selected stream rate.",
		],
	),
	(
		"1.1.8",
		"2026-12-09 · Patches 0123–0124",
		&[
			"Moved hidden/no-permission voice channel fix (0123): kept the active voice call alive when Event::Unavailable arrives for a channel Discord moved this device into (placed_in), preventing client-core from wiping the call before media connects.",
			"Screenshare DWM & encoder CPU fix (0124): scaled Windows Graphics Capture's minimum update interval to the target share FPS instead of 1 ms, and added adaptive backoff to Media Foundation event polling.",
		],
	),
	(
		"1.1.7",
		"2026-12-09 · Patches 0121–0122",
		&[
			"Cleaner Updates page (0121): removed the duplicate Update log section in Pheme builds, keeping only the in-app Changelog.",
			"Smooth window dragging & DWM performance fix (0122): restored primary-GPU selection on Automatic and switched wgpu surface presentation to AutoVsync with 2-frame latency, eliminating cross-adapter DWM copies and window-drag lag.",
		],
	),
	(
		"1.1.6",
		"2026-12-09 · Patch 0120",
		&[
			"BetterDiscord / ClearVision CSS theme import fix (0120): fixed :is(.theme-dark, ...) selector classification, added ClearVision/BetterDiscord variable mappings with RGBA surface compositing, and automatically fetches @import CSS sheets and --background-image wallpapers on import.",
		],
	),
	(
		"1.1.5",
		"2026-12-09 · Patch 0119",
		&[
			"RAM & memory optimizations (0119): trimmed avatar, media, viewer, and decode-channel budgets (~250–350 MiB lower peak RAM), halved dormant timeline cache to 8 MiB, and eliminated ~10k heap String allocations in emoji shortcodes.",
			"CPU, @mention & binary optimizations (0119): fixed @mention pills jumping off the composer typing line, cached compact message header metrics, fast-pathed ASCII emoji presentation, deduplicated the bundled logo, and added backward-compatible aaa.exe + pheme.exe release assets.",
			"Krisp (Experimental) noise suppression (0119): added an opt-in Krisp (Experimental) mode in Voice & Video settings with a 75 Hz high-pass filter, asymmetric ERB gain smoothing, 28 dB default cap, and soft-knee capture limiting.",
		],
	),
	(
		"1.1.4",
		"2026-12-09 · Patches 0116–0117",
		&[
			"Improved Direct Message icon (0116): uses the transparent Pheme glitch speech bubble on the animated rail tile and header button, lighting up when hovered, clicked, or active in DMs.",
			"Faster DMs, screenshares & codebase optimizations (0116): stopped rebuilding the DM sidebar on every DM switch, cached Pending friends, cut screenshare audio-wait to 50ms, flushed PLI immediately on op: 12, and removed per-frame Style clones.",
			"Spotify auto-retry & GIF polish (0117): refreshes expired Spotify tokens on 401 before showing an error, and hides redundant Open link text under inline GIFs.",
			"Hidden channels & offline role colors (0117): ignores Discord __hidden__ placeholders to preserve known channel names, and keeps role colors visible on offline members.",
			"Non-fullscreen Watch Stream & smooth PiP (0117): Watch Stream opens in the call grid without fullscreening, and the mini-player glides smoothly to corners on release.",
			"Speaking glow & BetterDiscord/Vencord CSS themes (0117): bottom-left profile lights up when talking, mute/deafen buttons glow when active, configurable speaking glow color in Settings, and .theme.css / .css theme import.",
			"Overlay-friendly GPU & Pheme naming (0117): uses DirectComposition on Windows DX12 to avoid NVIDIA/Medal game-overlay detection, updates remaining Serein strings to Pheme, and ships as pheme.exe / pheme-<version>.zip.",
		],
	),
	(
		"1.1.3",
		"2026-12-09 · Patch 0115",
		&[
			"Custom 4-state glitch tray icons (0115): isolated glitch speech bubble for Idle/Unmuted, green glow for Speaking, and crimson slashed-mic / slashed-headphones badges for Muted and Deafened.",
		],
	),
	(
		"1.1.2",
		"2026-12-09 · Patches 0109–0114",
		&[
			"Pheme tray icon (0114): Windows tray icon uses the new Pheme logo, lights up with a green speaking ring when talking, and keeps red mute/deafen icons.",
			"Double-click + to upload (0109, #1415): double-clicking the composer + button opens the file picker.",
			"Faster Windows process detection (0110, #1417): enumerates Windows processes natively without spawning tasklist.exe.",
			"Server banner header contrast (0111, #1419): light server-name text and consistent shadows when a server banner is enabled.",
			"System taskbar theme tray icon (0112, #1403): tray icon follows the system taskbar light/dark theme.",
		],
	),
	(
		"1.1.1",
		"2026-12-09 · Patches 0107–0108",
		&[
			"Ignore legacy date tags on 1.x.x (0107): prevents v1.1.x from downgrading to legacy v1.20261209.x releases.",
			"Exact semibold banner measurement (0108): measures the Reconnect banner text and button with the rendered semibold font.",
		],
	),
	(
		"Pheme 1.1.0",
		"2026-12-09 · Patches 0100–0105",
		&[
			"Rebranded to Pheme (0103, 0105): updated window title, tray menu/tooltip, Settings, Updates, Direct Messages button, and custom glitch chat-bubble logo (0100).",
			"Top Reconnect to Last VC banner (0102, 0104): full-width centered top notice bar under the title bar after a crash or restart.",
			"In-app changelog (0101): browse past releases, fixes, and patches right here on the Updates page.",
		],
	),
	(
		"1.0.5",
		"2026-12-09 · Patches 0096–0099",
		&[
			"Mute/unmute key-repeat fix (0099): holding Toggle Mute or Toggle Deafen no longer fires mute and unmute back-to-back.",
			"Forum Edit Tags submenu (0098, #1411): toggle forum post tags directly from the post context menu.",
			"FakeIP DNS for extension downloads (0097, #1369): allows 198.18.0.0/15 FakeIP proxy DNS answers while still blocking private networks.",
			"Keyboard text-field context menu (0096, #1392): Menu key and Shift+F10 open the text menu; Escape closes it without dropping a forum draft.",
		],
	),
	(
		"1.0.4",
		"2026-12-09 · Patch 0095",
		&[
			"Updater lock cleanup (0095): removes .serein-update.lock automatically after an update finishes.",
		],
	),
	(
		"1.0.3",
		"2026-12-09 · Patches 0091–0094",
		&[
			"Reconnect to last voice channel (0091): saves last active channel in your existing per-account sessions file and clears it on normal disconnect.",
			"Keep visible GIF stills (0092, #1409): evicted GIFs drop only animation frames instead of flashing black placeholders.",
			"Live Nitro profile updates (0093): USER_UPDATE invalidates cached profiles and refreshes open profile cards immediately.",
			"Krisp (DeepFilterNet) label (0094): labels DeepFilterNet as Krisp (DeepFilterNet) in Voice & Video settings.",
		],
	),
	(
		"1.0.2",
		"2026-12-09 · Patches 0089–0090",
		&[
			"In-call DAVE stall recovery (0090): recovers inside the call when an encryption change stalls instead of dropping and rejoining.",
			"Hidden channels & moves (0089): keeps real channel names, shows hover info, and prevents unavailable-channel updates from cancelling a drag into a hidden voice channel.",
			"Voice Connected details (0089): shows outbound packet loss, voice server name, transport encryption, and DAVE E2EE privacy code.",
		],
	),
	(
		"1.0.1",
		"2026-12-08 · Patches 0085–0088",
		&[
			"Hidden channels listed locked and drag-into-hidden-VC support (0088).",
			"Delta patch updates and chained multi-version patching (0085, 0087).",
			"Left/kicked servers are removed from the server list immediately (0086).",
		],
	),
	(
		"1.0.0",
		"2026-12-06 – 2026-12-07 · Patches 0001–0084",
		&[
			"Initial modded build: Vencord Tweaks (PlatformIndicators, CallTimer, RelationshipNotifier, BetterSessions, SpotifyControls, Decor, VoiceMessages, ShowHiddenChannels).",
			"Discord look & layout: themes, hover toolbars, message/server/category menus, account card, incoming call popup, floating call PiP & popout.",
			"Voice & video fixes: screen-share settings memory, AV1, phone video rotation (CVO), Stage channels, mic stays open, PTT Alt+Tab.",
		],
	),
];

#[cfg(test)]
mod tests {
	use crate::{MessagingUi, State};

	/// Rectangles of the banner's text and icon shapes, in paint order.
	fn scan(
		ctx: &egui::Context,
		view: &mut MessagingUi,
		state: &mut State,
	) -> (Vec<(String, egui::Rect)>, Vec<egui::Rect>) {
		let output = ctx.run_ui(
			egui::RawInput {
				screen_rect: Some(egui::Rect::from_min_size(
					egui::Pos2::ZERO,
					egui::vec2(1200.0, 760.0),
				)),
				focused: true,
				..Default::default()
			},
			|ui| {
				view.show(ui, state);
			},
		);
		let mut text = Vec::new();
		let mut images = Vec::new();
		fn walk(
			shape: &egui::Shape,
			text: &mut Vec<(String, egui::Rect)>,
			images: &mut Vec<egui::Rect>,
		) {
			match shape {
				egui::Shape::Text(shape) => text.push((
					shape.galley.job.text.clone(),
					egui::Rect::from_min_size(shape.pos, shape.galley.size()),
				)),
				egui::Shape::Mesh(mesh) => images.push(mesh.calc_bounds()),
				egui::Shape::Vec(shapes) => {
					for shape in shapes {
						walk(shape, text, images);
					}
				}
				_ => {}
			}
		}
		for shape in &output.shapes {
			walk(&shape.shape, &mut text, &mut images);
		}
		output.drop_without_applying_deltas();
		(text, images)
	}

	fn banner(entries: &[(String, egui::Rect)]) -> Option<egui::Rect> {
		entries
			.iter()
			.find(|(label, rect)| label == "Update available" && rect.top() > 100.0)
			.map(|(_, rect)| *rect)
	}

	#[test]
	fn dismissing_the_banner_hides_it_until_the_update_is_ready() {
		let ctx = egui::Context::default();
		crate::design::apply(&ctx);
		let mut state = test_support::demo_state();
		let mut view = MessagingUi {
			hide_title_bar: true,
			..Default::default()
		};
		view.updates.available = true;
		scan(&ctx, &mut view, &mut state);
		let (text, images) = scan(&ctx, &mut view, &mut state);
		let prompt = banner(&text).expect("sidebar update prompt");
		let close = images
			.iter()
			.filter(|rect| {
				rect.width() < 24.0
					&& rect.center().x < 400.0
					&& (rect.center().y - prompt.center().y).abs() < 14.0
			})
			.max_by(|a, b| a.center().x.total_cmp(&b.center().x))
			.copied()
			.expect("dismiss button");
		assert!(close.center().x > prompt.right(), "{close:?} {prompt:?}");
		let click = |ctx: &egui::Context, view: &mut MessagingUi, state: &mut State, pos| {
			for pressed in [true, false] {
				let output = ctx.run_ui(
					egui::RawInput {
						screen_rect: Some(egui::Rect::from_min_size(
							egui::Pos2::ZERO,
							egui::vec2(1200.0, 760.0),
						)),
						focused: true,
						events: vec![
							egui::Event::PointerMoved(pos),
							egui::Event::PointerButton {
								pos,
								button: egui::PointerButton::Primary,
								pressed,
								modifiers: egui::Modifiers::NONE,
							},
						],
						..Default::default()
					},
					|ui| {
						view.show(ui, state);
					},
				);
				output.drop_without_applying_deltas();
			}
		};
		click(&ctx, &mut view, &mut state, close.center());
		assert!(banner(&scan(&ctx, &mut view, &mut state).0).is_none());
		assert!(!view.settings.open, "dismissing must not open settings");
		// A finished download is a new prompt, so it speaks up again.
		view.updates.ready = true;
		let (text, _) = scan(&ctx, &mut view, &mut state);
		assert!(
			text.iter()
				.any(|(label, rect)| label == "Restart to update" && rect.top() > 100.0)
		);
	}
}
