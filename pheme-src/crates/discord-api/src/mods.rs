//! Serein Mods network calls: BetterSessions, Spotify controls, Decor and voice messages.
//! Discord routes go through the client's own rate-limited, authenticated request path.
use crate::{DiscordApi, Failure};
use client_core::mods_bridge::{
	AutoModRule, GuildBan, GuildBoostInfo, Playback, Repeat, ScheduledEvent, Session,
	SpotifyCommand,
};
use model::Id;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use wreq::{Client, Method, StatusCode, header::AUTHORIZATION};

const MAX_JSON: usize = 256 * 1024;
const MAX_IMAGE: usize = 4 * 1024 * 1024;
const SPOTIFY: &str = "https://api.spotify.com/v1/me/player";
const DECOR_API: &str = "https://decor.fieryflames.dev/api";
const DECOR_CDN: &str = "https://ugc.decor.fieryflames.dev";

fn client() -> Result<Client, String> {
	Client::builder()
		.https_only(true)
		.redirect(wreq::redirect::Policy::limited(3))
		.timeout(Duration::from_secs(20))
		.connect_timeout(Duration::from_secs(8))
		.build()
		.map_err(|_| "Could not start a network client".to_owned())
}

/// Text for a failure the user can act on.
pub fn describe(failure: Failure) -> String {
	match failure {
		Failure::RateLimited => "Discord asked to slow down; try again in a moment".into(),
		Failure::Network => "Network error; check the connection".into(),
		Failure::Forbidden => "Discord refused this request".into(),
		Failure::Expired => "Signed out; sign in again".into(),
		Failure::ProtocolAt(text) => text.into(),
		_ => "Discord returned something unexpected".into(),
	}
}

async fn discord(
	api: &DiscordApi,
	method: Method,
	path: &str,
	body: Option<Value>,
) -> Result<Value, String> {
	let bytes = api
		.request_limited(method, path, body, MAX_JSON)
		.await
		.map_err(describe)?;
	if bytes.is_empty() {
		return Ok(Value::Null);
	}
	serde_json::from_slice(&bytes).map_err(|_| "Discord returned something unexpected".into())
}

fn text(value: &Value, key: &str) -> String {
	value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

// ---- BetterSessions ----

pub async fn sessions(api: &DiscordApi) -> Result<Vec<Session>, String> {
	let value = discord(api, Method::GET, "/auth/sessions", None).await?;
	let list = value
		.get("user_sessions")
		.and_then(Value::as_array)
		.ok_or("Discord returned no session list")?;
	Ok(list
		.iter()
		.take(100)
		.map(|session| {
			let info = session.get("client_info").cloned().unwrap_or(Value::Null);
			Session {
				id_hash: text(session, "id_hash"),
				last_used: text(session, "approx_last_used_time"),
				os: text(&info, "os"),
				platform: text(&info, "platform"),
				location: text(&info, "location"),
			}
		})
		.filter(|session| !session.id_hash.is_empty())
		.collect())
}

pub async fn logout_sessions(api: &DiscordApi, hashes: &[String]) -> Result<(), String> {
	discord(
		api,
		Method::POST,
		"/auth/sessions/logout",
		Some(json!({ "session_id_hashes": hashes.iter().take(64).collect::<Vec<_>>() })),
	)
	.await
	.map(|_| ())
}

// ---- Spotify (through the Spotify account linked in Discord) ----

static SPOTIFY_TOKEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);

async fn spotify_token(api: &DiscordApi) -> Result<String, String> {
	if let Some((token, until)) = SPOTIFY_TOKEN.lock().ok().and_then(|t| t.clone())
		&& Instant::now() < until
	{
		return Ok(token);
	}
	let connections = discord(api, Method::GET, "/users/@me/connections", None).await?;
	let id = connections
		.as_array()
		.and_then(|list| {
			list.iter().find(|c| {
				c.get("type").and_then(Value::as_str) == Some("spotify")
					&& c.get("revoked").and_then(Value::as_bool) != Some(true)
			})
		})
		.map(|c| text(c, "id"))
		.filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
		.ok_or("Link Spotify in Discord's Connections settings first")?;
	let token = discord(
		api,
		Method::GET,
		&format!("/users/@me/connections/spotify/{id}/access-token"),
		None,
	)
	.await?;
	let token = text(&token, "access_token");
	if token.is_empty() {
		return Err("Discord gave no Spotify access".into());
	}
	if let Ok(mut slot) = SPOTIFY_TOKEN.lock() {
		*slot = Some((token.clone(), Instant::now() + Duration::from_secs(50 * 60)));
	}
	Ok(token)
}

fn forget_spotify_token() {
	if let Ok(mut slot) = SPOTIFY_TOKEN.lock() {
		*slot = None;
	}
}

fn spotify_url(value: &Value) -> Option<String> {
	value
		.get("external_urls")
		.and_then(|urls| urls.get("spotify"))
		.and_then(Value::as_str)
		.filter(|url| url.starts_with("https://open.spotify.com/"))
		.map(str::to_owned)
}

pub async fn spotify_state(api: &DiscordApi) -> Result<Option<Playback>, String> {
	let http = client()?;
	let mut token = spotify_token(api).await?;
	let mut response = http
		.get(SPOTIFY)
		.header(AUTHORIZATION, format!("Bearer {token}"))
		.send()
		.await
		.map_err(|_| "Could not reach Spotify".to_owned())?;
	if response.status() == StatusCode::UNAUTHORIZED {
		forget_spotify_token();
		token = spotify_token(api).await?;
		response = http
			.get(SPOTIFY)
			.header(AUTHORIZATION, format!("Bearer {token}"))
			.send()
			.await
			.map_err(|_| "Could not reach Spotify".to_owned())?;
	}
	match response.status() {
		StatusCode::NO_CONTENT => return Ok(None),
		StatusCode::UNAUTHORIZED => {
			forget_spotify_token();
			return Err("Spotify access expired; retrying".into());
		}
		StatusCode::TOO_MANY_REQUESTS => return Err("Spotify asked to slow down".into()),
		status if !status.is_success() => return Err(format!("Spotify error {}", status.as_u16())),
		_ => {}
	}
	let bytes = response.bytes().await.map_err(|_| "Could not read Spotify".to_owned())?;
	if bytes.len() > MAX_JSON {
		return Err("Spotify response too large".into());
	}
	let value: Value = serde_json::from_slice(&bytes).map_err(|_| "Spotify returned something unexpected".to_owned())?;
	let Some(item) = value.get("item").filter(|item| !item.is_null()) else {
		return Ok(None);
	};
	let album = item.get("album").cloned().unwrap_or(Value::Null);
	let artists: Vec<&Value> = item
		.get("artists")
		.and_then(Value::as_array)
		.map(|list| list.iter().collect())
		.unwrap_or_default();
	let art_url = album
		.get("images")
		.and_then(Value::as_array)
		.and_then(|images| {
			images
				.iter()
				.filter(|image| image.get("url").and_then(Value::as_str).is_some())
				.min_by_key(|image| image.get("width").and_then(Value::as_u64).unwrap_or(u64::MAX))
		})
		.map(|image| text(image, "url"))
		.filter(|url| url.starts_with("https://"));
	Ok(Some(Playback {
		playing: value.get("is_playing").and_then(Value::as_bool).unwrap_or(false),
		progress_ms: value.get("progress_ms").and_then(Value::as_u64).unwrap_or(0),
		duration_ms: item.get("duration_ms").and_then(Value::as_u64).unwrap_or(0),
		track: text(item, "name"),
		artists: artists.iter().map(|a| text(a, "name")).collect::<Vec<_>>().join(", "),
		album: text(&album, "name"),
		device: value.get("device").map(|d| text(d, "name")).unwrap_or_default(),
		track_url: spotify_url(item),
		album_url: spotify_url(&album),
		artist_url: artists.first().and_then(|a| spotify_url(a)),
		art_url,
		shuffle: value.get("shuffle_state").and_then(Value::as_bool).unwrap_or(false),
		repeat: match value.get("repeat_state").and_then(Value::as_str) {
			Some("track") => Repeat::Track,
			Some("context") => Repeat::Context,
			_ => Repeat::Off,
		},
	}))
}

pub async fn spotify_command(api: &DiscordApi, command: SpotifyCommand) -> Result<(), String> {
	let token = spotify_token(api).await?;
	let (method, path) = match command {
		SpotifyCommand::Play => (Method::PUT, "/play".to_owned()),
		SpotifyCommand::Pause => (Method::PUT, "/pause".to_owned()),
		SpotifyCommand::Next => (Method::POST, "/next".to_owned()),
		SpotifyCommand::Previous => (Method::POST, "/previous".to_owned()),
		SpotifyCommand::Seek(ms) => (Method::PUT, format!("/seek?position_ms={ms}")),
		SpotifyCommand::Shuffle(on) => (Method::PUT, format!("/shuffle?state={on}")),
		SpotifyCommand::Repeat(repeat) => (
			Method::PUT,
			format!(
				"/repeat?state={}",
				match repeat {
					Repeat::Off => "off",
					Repeat::Context => "context",
					Repeat::Track => "track",
				}
			),
		),
	};
	let response = client()?
		.request(method, format!("{SPOTIFY}{path}"))
		.header(AUTHORIZATION, format!("Bearer {token}"))
		.header("content-length", "0")
		.send()
		.await
		.map_err(|_| "Could not reach Spotify".to_owned())?;
	match response.status() {
		status if status.is_success() => Ok(()),
		StatusCode::UNAUTHORIZED => {
			forget_spotify_token();
			Err("Spotify access expired; try again".into())
		}
		StatusCode::FORBIDDEN => Err("Spotify only lets Premium accounts control playback".into()),
		StatusCode::NOT_FOUND => Err("No active Spotify device; start playing somewhere first".into()),
		status => Err(format!("Spotify error {}", status.as_u16())),
	}
}

// ---- Plain downloads (album art, Decor) ----

pub async fn download(url: &str) -> Result<Vec<u8>, String> {
	let response = client()?
		.get(url)
		.send()
		.await
		.map_err(|_| "Download failed".to_owned())?;
	if !response.status().is_success() {
		return Err(format!("Download failed ({})", response.status().as_u16()));
	}
	if response.content_length().is_some_and(|n| n > MAX_IMAGE as u64) {
		return Err("Download too large".into());
	}
	let bytes = response.bytes().await.map_err(|_| "Download failed".to_owned())?;
	if bytes.len() > MAX_IMAGE {
		return Err("Download too large".into());
	}
	Ok(bytes.to_vec())
}

// ---- Decor ----

pub async fn decor_users(users: &[Id]) -> Result<Vec<(Id, Option<String>)>, String> {
	if users.is_empty() {
		return Ok(Vec::new());
	}
	let ids: Vec<String> = users.iter().map(|id| id.0.to_string()).collect();
	let mut url = url::Url::parse(&format!("{DECOR_API}/users")).map_err(|_| "Bad Decor URL".to_owned())?;
	url.query_pairs_mut()
		.append_pair("ids", &serde_json::to_string(&ids).unwrap_or_default());
	let bytes = download(url.as_str()).await?;
	let value: Value = serde_json::from_slice(&bytes).map_err(|_| "Decor returned something unexpected".to_owned())?;
	Ok(users
		.iter()
		.map(|id| {
			let hash = value
				.get(id.0.to_string())
				.and_then(Value::as_str)
				.filter(|hash| hash.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
				.map(str::to_owned);
			(*id, hash)
		})
		.collect())
}

/// Static artwork for a Decor hash; animated ones (`a_` prefix) use their first frame.
pub fn decor_image_url(hash: &str) -> String {
	format!("{DECOR_CDN}/{}.png", hash.strip_prefix("a_").unwrap_or(hash))
}

// ---- Voice messages ----

/// A snowflake for now, so a retried send is recognised as the same message.
fn nonce() -> String {
	const DISCORD_EPOCH_MS: u128 = 1_420_070_400_000;
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |since| since.as_millis());
	((now.saturating_sub(DISCORD_EPOCH_MS) as u64) << 22).to_string()
}

/// Uploads an Ogg Opus recording and posts it as a voice message.
pub async fn send_voice_message(
	api: &DiscordApi,
	channel: Id,
	ogg: Vec<u8>,
	duration_secs: f64,
	waveform_base64: String,
) -> Result<(), String> {
	let filename = "voice-message.ogg";
	let slots = discord(
		api,
		Method::POST,
		&format!("/channels/{}/attachments", channel.0),
		Some(json!({ "files": [{ "filename": filename, "file_size": ogg.len(), "id": "0", "is_clip": false }] })),
	)
	.await?;
	let slot = slots
		.get("attachments")
		.and_then(Value::as_array)
		.and_then(|list| list.first())
		.ok_or("Discord gave no upload slot")?;
	let upload_url = text(slot, "upload_url");
	let uploaded = text(slot, "upload_filename");
	if !upload_url.starts_with("https://") || uploaded.is_empty() {
		return Err("Discord gave an unusable upload slot".into());
	}
	// No Content-Type: the storage host rejects uploads whose type differs from the signed URL.
	let response = client()?
		.put(&upload_url)
		.body(ogg)
		.send()
		.await
		.map_err(|_| "Upload failed".to_owned())?;
	if !response.status().is_success() {
		return Err(format!("Upload failed ({})", response.status().as_u16()));
	}
	discord(
		api,
		Method::POST,
		&format!("/channels/{}/messages", channel.0),
		Some(json!({
			"flags": 1 << 13,
			"content": "",
			"nonce": nonce(),
			"channel_id": channel.0.to_string(),
			"type": 0,
			"attachments": [{
				"id": "0",
				"filename": filename,
				"uploaded_filename": uploaded,
				"duration_secs": duration_secs,
				"waveform": waveform_base64,
			}],
		})),
	)
	.await
	.map(|_| ())
}

fn parse_id(value: &Value, key: &str) -> Option<Id> {
	value
		.get(key)
		.and_then(Value::as_str)
		.and_then(|s| s.parse::<u64>().ok())
		.filter(|&id| id != 0)
		.map(Id)
}

// ---- Server Bans ----

pub async fn guild_bans(api: &DiscordApi, guild: Id) -> Result<Vec<GuildBan>, String> {
	let value = discord(
		api,
		Method::GET,
		&format!("/guilds/{}/bans?limit=100", guild.0),
		None,
	)
	.await?;
	let list = value
		.as_array()
		.ok_or("Discord returned unexpected ban list")?;
	Ok(list
		.iter()
		.filter_map(|item| {
			let user = item.get("user")?;
			let user_id = parse_id(user, "id")?;
			let global = text(user, "global_name");
			let name = text(user, "username");
			let username = if global.is_empty() {
				name
			} else if name.is_empty() {
				global
			} else {
				format!("{global} (@{name})")
			};
			Some(GuildBan {
				user_id,
				username,
				reason: text(item, "reason"),
			})
		})
		.collect())
}

pub async fn unban_user(api: &DiscordApi, guild: Id, user: Id) -> Result<(), String> {
	discord(
		api,
		Method::DELETE,
		&format!("/guilds/{}/bans/{}", guild.0, user.0),
		None,
	)
	.await
	.map(|_| ())
}

// ---- AutoMod ----

pub async fn automod_rules(api: &DiscordApi, guild: Id) -> Result<Vec<AutoModRule>, String> {
	let value = discord(
		api,
		Method::GET,
		&format!("/guilds/{}/auto-moderation/rules", guild.0),
		None,
	)
	.await?;
	let list = value
		.as_array()
		.ok_or("Discord returned unexpected AutoMod list")?;
	Ok(list
		.iter()
		.filter_map(|item| {
			let id = parse_id(item, "id")?;
			let keywords = item
				.get("trigger_metadata")
				.and_then(|m| m.get("keyword_filter"))
				.and_then(Value::as_array)
				.map(|arr| {
					arr.iter()
						.filter_map(Value::as_str)
						.map(str::to_owned)
						.collect()
				})
				.unwrap_or_default();
			Some(AutoModRule {
				id,
				name: text(item, "name"),
				enabled: item.get("enabled").and_then(Value::as_bool).unwrap_or(true),
				trigger_type: item
					.get("trigger_type")
					.and_then(Value::as_u64)
					.unwrap_or(1) as u8,
				keywords,
			})
		})
		.collect())
}

pub async fn toggle_automod(
	api: &DiscordApi,
	guild: Id,
	rule: Id,
	enabled: bool,
) -> Result<(), String> {
	discord(
		api,
		Method::PATCH,
		&format!("/guilds/{}/auto-moderation/rules/{}", guild.0, rule.0),
		Some(json!({ "enabled": enabled })),
	)
	.await
	.map(|_| ())
}

pub async fn create_automod(
	api: &DiscordApi,
	guild: Id,
	name: String,
	keywords: Vec<String>,
) -> Result<(), String> {
	discord(
		api,
		Method::POST,
		&format!("/guilds/{}/auto-moderation/rules", guild.0),
		Some(json!({
			"name": name,
			"event_type": 1,
			"trigger_type": 1,
			"trigger_metadata": { "keyword_filter": keywords },
			"actions": [{ "type": 1 }],
			"enabled": true,
		})),
	)
	.await
	.map(|_| ())
}

pub async fn delete_automod(api: &DiscordApi, guild: Id, rule: Id) -> Result<(), String> {
	discord(
		api,
		Method::DELETE,
		&format!("/guilds/{}/auto-moderation/rules/{}", guild.0, rule.0),
		None,
	)
	.await
	.map(|_| ())
}

// ---- Server Boosts ----

pub async fn guild_boosts(api: &DiscordApi, guild: Id) -> Result<GuildBoostInfo, String> {
	let g = discord(api, Method::GET, &format!("/guilds/{}", guild.0), None).await?;
	let tier = g.get("premium_tier").and_then(Value::as_u64).unwrap_or(0) as u8;
	let count = g
		.get("premium_subscription_count")
		.and_then(Value::as_u64)
		.unwrap_or(0) as u32;
	let mut guild_slot_ids = Vec::new();
	let mut free_slot_ids = Vec::new();
	if let Ok(slots) = discord(
		api,
		Method::GET,
		"/users/@me/guilds/premium/subscription-slots",
		None,
	)
	.await
		&& let Some(arr) = slots.as_array()
	{
		for slot in arr {
			let Some(slot_id) = parse_id(slot, "id") else {
				continue;
			};
			let sub_guild = slot
				.get("premium_guild_subscription")
				.and_then(|s| parse_id(s, "guild_id"));
			if sub_guild == Some(guild) {
				if let Some(sub_id) = slot
					.get("premium_guild_subscription")
					.and_then(|s| parse_id(s, "id"))
				{
					guild_slot_ids.push(sub_id);
				}
			} else if sub_guild.is_none()
				&& !slot
					.get("canceled")
					.and_then(Value::as_bool)
					.unwrap_or(false)
			{
				free_slot_ids.push(slot_id);
			}
		}
	}
	Ok(GuildBoostInfo {
		tier,
		count,
		guild_slot_ids,
		free_slot_ids,
	})
}

pub async fn apply_boost(api: &DiscordApi, guild: Id, slot: Id) -> Result<(), String> {
	discord(
		api,
		Method::PUT,
		&format!("/guilds/{}/premium/subscriptions", guild.0),
		Some(json!({ "user_premium_guild_subscription_slot_ids": [slot.0.to_string()] })),
	)
	.await
	.map(|_| ())
}

pub async fn remove_boost(api: &DiscordApi, guild: Id, sub_id: Id) -> Result<(), String> {
	discord(
		api,
		Method::DELETE,
		&format!("/guilds/{}/premium/subscriptions/{}", guild.0, sub_id.0),
		None,
	)
	.await
	.map(|_| ())
}

// ---- Scheduled Events ----

pub async fn scheduled_events(api: &DiscordApi, guild: Id) -> Result<Vec<ScheduledEvent>, String> {
	let value = discord(
		api,
		Method::GET,
		&format!("/guilds/{}/scheduled-events?with_user_count=true", guild.0),
		None,
	)
	.await?;
	let list = value
		.as_array()
		.ok_or("Discord returned unexpected scheduled events list")?;
	Ok(list
		.iter()
		.filter_map(|item| {
			let id = parse_id(item, "id")?;
			let location = item
				.get("entity_metadata")
				.and_then(|m| m.get("location"))
				.and_then(Value::as_str)
				.map(str::to_owned)
				.or_else(|| {
					parse_id(item, "channel_id").map(|ch| format!("Voice/Stage #{ch}"))
				})
				.unwrap_or_default();
			Some(ScheduledEvent {
				id,
				name: text(item, "name"),
				description: text(item, "description"),
				start_time: text(item, "scheduled_start_time"),
				location,
				user_count: item.get("user_count").and_then(Value::as_u64).unwrap_or(0) as u32,
				interested: false,
			})
		})
		.collect())
}

pub async fn rsvp_event(
	api: &DiscordApi,
	guild: Id,
	event: Id,
	interested: bool,
) -> Result<(), String> {
	discord(
		api,
		if interested { Method::PUT } else { Method::DELETE },
		&format!(
			"/guilds/{}/scheduled-events/{}/users/@me",
			guild.0, event.0
		),
		None,
	)
	.await
	.map(|_| ())
}

pub async fn delete_event(api: &DiscordApi, guild: Id, event: Id) -> Result<(), String> {
	discord(
		api,
		Method::DELETE,
		&format!("/guilds/{}/scheduled-events/{}", guild.0, event.0),
		None,
	)
	.await
	.map(|_| ())
}

// ---- Profile Extras ----

pub async fn set_profile_extras(
	api: &DiscordApi,
	banner: Option<Option<String>>,
	theme_colors: Option<Option<[u32; 2]>>,
) -> Result<(), String> {
	if let Some(banner) = banner {
		discord(
			api,
			Method::PATCH,
			"/users/@me",
			Some(json!({ "banner": banner })),
		)
		.await?;
	}
	if let Some(colors) = theme_colors {
		discord(
			api,
			Method::PATCH,
			"/users/@me/profile",
			Some(json!({ "theme_colors": colors })),
		)
		.await?;
	}
	Ok(())
}
