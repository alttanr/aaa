//! Serein Mods Inbox worker: runs the recent-mention requests the interface queued in
//! `client_core::inbox_bridge` and hands the results back.
use client_core::inbox_bridge::{self, Request, Response};
use std::{sync::Arc, time::Duration};

pub async fn run(api: Arc<discord_api::DiscordApi>, ctx: eframe::egui::Context) {
	loop {
		if api.stopped() {
			return;
		}
		for request in inbox_bridge::take_requests() {
			let (api, ctx) = (api.clone(), ctx.clone());
			tokio::spawn(async move {
				let response = match request {
					Request::Mentions {
						request,
						guild,
						before,
					} => Response::Mentions {
						request,
						before,
						result: discord_api::inbox::mentions(&api, guild, before).await,
					},
					Request::RemoveMention(message) => Response::MentionRemoved {
						message,
						result: discord_api::inbox::remove_mention(&api, message).await,
					},
				};
				inbox_bridge::respond(response);
				ctx.request_repaint();
			});
		}
		tokio::time::sleep(Duration::from_millis(200)).await;
	}
}
