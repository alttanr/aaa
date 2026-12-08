//! Serein Mods Inbox: Discord's recent mentions, read and trimmed through the client's own
//! rate-limited, authenticated request path.
use crate::{DiscordApi, Failure};
use client_core::inbox_bridge::Mention;
use discord_protocol::MessageDto;
use model::Id;
use wreq::Method;

/// Messages per page; Discord's own client asks for the same.
pub const PAGE: usize = 25;
/// One page of full message objects, embeds and attachments included.
const MAX_MENTIONS_JSON: usize = 2 * 1024 * 1024;
/// Removing a mention answers with no content.
const MAX_REMOVE_JSON: usize = 16 * 1024;
const UNEXPECTED: &str = "Discord returned something unexpected";

/// Text for a failure the user can act on.
fn describe(failure: Failure) -> String {
	match failure {
		Failure::RateLimited => "Discord asked to slow down; try again in a moment".into(),
		Failure::Network => "Network error; check the connection".into(),
		Failure::Forbidden => "Discord refused this request".into(),
		Failure::Expired => "Signed out; sign in again".into(),
		Failure::ProtocolAt(text) => text.into(),
		_ => UNEXPECTED.into(),
	}
}

/// The one field the shared message decoder leaves out.
#[derive(serde::Deserialize)]
struct Place {
	#[serde(default)]
	guild_id: Option<Id>,
}

/// One page of recent mentions (`@you`, your roles and `@everyone`), newest first.
pub async fn mentions(
	api: &DiscordApi,
	guild: Option<Id>,
	before: Option<Id>,
) -> Result<Vec<Mention>, String> {
	let mut path = format!("/users/@me/mentions?limit={PAGE}&roles=true&everyone=true");
	if let Some(guild) = guild {
		path.push_str(&format!("&guild_id={guild}"));
	}
	if let Some(before) = before {
		path.push_str(&format!("&before={before}"));
	}
	let bytes = api
		.request_limited(Method::GET, &path, None, MAX_MENTIONS_JSON)
		.await
		.map_err(describe)?;
	let messages: Vec<MessageDto> =
		discord_protocol::decode(&bytes).map_err(|_| UNEXPECTED.to_owned())?;
	let places: Vec<Place> = discord_protocol::decode(&bytes).map_err(|_| UNEXPECTED.to_owned())?;
	if messages.len() > PAGE || places.len() != messages.len() {
		return Err(UNEXPECTED.into());
	}
	Ok(messages
		.into_iter()
		.zip(places)
		.map(|(message, place)| Mention {
			guild: place.guild_id.filter(|id| id.0 != 0),
			message: message.into_model(),
		})
		.filter(|mention| mention.message.id.0 != 0 && mention.message.channel.0 != 0)
		.collect())
}

/// Removes one message from recent mentions.
pub async fn remove_mention(api: &DiscordApi, message: Id) -> Result<(), String> {
	if message.0 == 0 {
		return Err(UNEXPECTED.into());
	}
	api.request_limited(
		Method::DELETE,
		&format!("/users/@me/mentions/{message}"),
		None,
		MAX_REMOVE_JSON,
	)
	.await
	.map(|_| ())
	.map_err(describe)
}
