//! Serein Mods worker: runs what the interface queued in `client_core::mods_bridge`
//! (BetterSessions, Spotify, Decor, voice messages) and hands the results back.
use client_core::mods_bridge::{self, Image, Request, Response};
use std::sync::{
	Arc, Mutex,
	atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

const ART: u32 = 96;
const DECOR: u32 = 160;
/// Ten minutes of audio at the device rate; longer recordings stop growing.
const MAX_SECONDS: usize = 600;

pub async fn run(api: Arc<discord_api::DiscordApi>, ctx: eframe::egui::Context) {
	let mut recording: Option<Recording> = None;
	loop {
		if api.stopped() {
			if let Some(recording) = recording.take() {
				let _ = tokio::task::spawn_blocking(move || recording.finish()).await;
			}
			return;
		}
		for request in mods_bridge::take_requests() {
			match request {
				Request::VoiceStart => {
					if let Some(old) = recording.take() {
						let _ = tokio::task::spawn_blocking(move || old.finish()).await;
					}
					let result = tokio::task::spawn_blocking(Recording::start)
						.await
						.unwrap_or_else(|_| Err("Could not start recording".into()));
					let reply = result.as_ref().map(|_| ()).map_err(Clone::clone);
					recording = result.ok();
					reply_now(&ctx, Response::VoiceStarted(reply));
				}
				Request::VoiceStop { channel } => {
					let Some(active) = recording.take() else {
						if channel.is_some() {
							reply_now(&ctx, Response::VoiceSent(Err("The recording was lost; record again".into())));
						}
						continue;
					};
					let Ok((samples, rate)) = tokio::task::spawn_blocking(move || active.finish()).await else {
						if channel.is_some() {
							reply_now(&ctx, Response::VoiceSent(Err("Finishing recording failed".into())));
						}
						continue;
					};
					let Some(channel) = channel else {
						continue;
					};
					let (api, ctx) = (api.clone(), ctx.clone());
					tokio::spawn(async move {
						let result = match tokio::task::spawn_blocking(move || encode(&samples, rate)).await {
							Ok(Ok((ogg, seconds, waveform))) => {
								discord_api::mods::send_voice_message(&api, channel, ogg, seconds, waveform).await
							}
							Ok(Err(error)) => Err(error),
							Err(_) => Err("Encoding failed".into()),
						};
						reply_now(&ctx, Response::VoiceSent(result));
					});
				}
				other => {
					let (api, ctx) = (api.clone(), ctx.clone());
					tokio::spawn(async move { handle(&api, &ctx, other).await });
				}
			}
		}
		tokio::time::sleep(Duration::from_millis(200)).await;
	}
}

fn reply_now(ctx: &eframe::egui::Context, response: Response) {
	mods_bridge::respond(response);
	ctx.request_repaint();
}

async fn handle(api: &discord_api::DiscordApi, ctx: &eframe::egui::Context, request: Request) {
	use discord_api::mods;
	let response = match request {
		Request::Sessions => Response::Sessions(mods::sessions(api).await),
		Request::LogoutSessions(hashes) => Response::LoggedOut(mods::logout_sessions(api, &hashes).await),
		Request::SpotifyState => {
			let state = mods::spotify_state(api).await;
			if let Ok(Some(playback)) = &state
				&& let Some(url) = playback.art_url.clone()
				&& new_art(&url)
			{
				let ctx = ctx.clone();
				tokio::spawn(async move {
					if let Ok(bytes) = mods::download(&url).await
						&& let Some(image) = decode(&bytes, ART)
					{
						reply_now(&ctx, Response::SpotifyArt(url, image));
					}
				});
			}
			Response::Spotify(state)
		}
		Request::Spotify(command) => Response::SpotifyDone(mods::spotify_command(api, command).await),
		Request::DecorUsers(users) => match mods::decor_users(&users).await {
			Ok(found) => Response::DecorUsers(found),
			// Unknown stays unknown; the interface asks again later.
			Err(_) => return,
		},
		Request::DecorImage(hash) => {
			let image = match mods::download(&mods::decor_image_url(&hash)).await {
				Ok(bytes) => decode(&bytes, DECOR),
				Err(_) => None,
			};
			Response::DecorImage(hash, image)
		}
		Request::VoiceStart | Request::VoiceStop { .. } => return,
		Request::GuildBans(guild) => Response::GuildBans(guild, mods::guild_bans(api, guild).await),
		Request::UnbanUser { guild, user } => {
			Response::Unbanned(guild, user, mods::unban_user(api, guild, user).await)
		}
		Request::AutoModRules(guild) => {
			Response::AutoModRules(guild, mods::automod_rules(api, guild).await)
		}
		Request::ToggleAutoMod {
			guild,
			rule,
			enabled,
		} => Response::AutoModDone(guild, mods::toggle_automod(api, guild, rule, enabled).await),
		Request::CreateAutoMod {
			guild,
			name,
			keywords,
		} => Response::AutoModDone(guild, mods::create_automod(api, guild, name, keywords).await),
		Request::DeleteAutoMod { guild, rule } => {
			Response::AutoModDone(guild, mods::delete_automod(api, guild, rule).await)
		}
		Request::GuildBoosts(guild) => {
			Response::GuildBoosts(guild, mods::guild_boosts(api, guild).await)
		}
		Request::ApplyBoost { guild, slot } => {
			Response::BoostDone(guild, mods::apply_boost(api, guild, slot).await)
		}
		Request::RemoveBoost { guild, slot } => {
			Response::BoostDone(guild, mods::remove_boost(api, guild, slot).await)
		}
		Request::ScheduledEvents(guild) => {
			Response::ScheduledEvents(guild, mods::scheduled_events(api, guild).await)
		}
		Request::RsvpEvent {
			guild,
			event,
			interested,
		} => Response::EventDone(guild, mods::rsvp_event(api, guild, event, interested).await),
		Request::DeleteEvent { guild, event } => {
			Response::EventDone(guild, mods::delete_event(api, guild, event).await)
		}
		Request::SetProfileExtras {
			banner,
			theme_colors,
		} => Response::ProfileExtrasSaved(mods::set_profile_extras(api, banner, theme_colors).await),
	};
	reply_now(ctx, response);
}

/// True the first time an album-art URL is seen in a row, so art downloads once per track.
fn new_art(url: &str) -> bool {
	static LAST: Mutex<Option<String>> = Mutex::new(None);
	let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
	if last.as_deref() == Some(url) {
		return false;
	}
	*last = Some(url.to_owned());
	true
}

/// Decodes a downloaded image (first frame) into RGBA no larger than `max` on a side.
fn decode(bytes: &[u8], max: u32) -> Option<Image> {
	let image = image::load_from_memory(bytes).ok()?;
	let image = if image.width() > max || image.height() > max {
		image.thumbnail(max, max)
	} else {
		image
	};
	let rgba = image.to_rgba8();
	Some(Image {
		width: rgba.width() as usize,
		height: rgba.height() as usize,
		rgba: rgba.into_raw(),
	})
}

// ---- Voice recording ----

struct Recording {
	stop: Arc<AtomicBool>,
	samples: Arc<Mutex<Vec<f32>>>,
	rate: u32,
	thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Recording {
	/// A dropped recording (worker aborted on disconnect) still releases the microphone.
	fn drop(&mut self) {
		self.stop.store(true, Ordering::Release);
	}
}

impl Recording {
	fn start() -> Result<Self, String> {
		let stop = Arc::new(AtomicBool::new(false));
		let samples = Arc::new(Mutex::new(Vec::new()));
		let (ready, started) = std::sync::mpsc::channel();
		let thread = {
			let (stop, samples) = (stop.clone(), samples.clone());
			std::thread::Builder::new()
				.name("serein-mods-voice".into())
				.spawn(move || capture(stop, samples, ready))
				.map_err(|_| "Could not start recording".to_owned())?
		};
		match started.recv_timeout(Duration::from_secs(5)) {
			Ok(Ok(rate)) => Ok(Self { stop, samples, rate, thread: Some(thread) }),
			Ok(Err(error)) => Err(error),
			Err(_) => {
				stop.store(true, Ordering::Release);
				Err("The microphone did not start".into())
			}
		}
	}

	fn finish(mut self) -> (Vec<f32>, u32) {
		self.stop.store(true, Ordering::Release);
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
		let samples = std::mem::take(&mut *self.samples.lock().unwrap_or_else(|p| p.into_inner()));
		(samples, self.rate)
	}
}

/// Owns the input stream on its own thread (streams are not `Send` on every platform).
fn capture(
	stop: Arc<AtomicBool>,
	samples: Arc<Mutex<Vec<f32>>>,
	ready: std::sync::mpsc::Sender<Result<u32, String>>,
) {
	use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
	let host = cpal::default_host();
	let selected = mods_bridge::voice_input();
	let device = selected
		.as_deref()
		.and_then(|wanted| {
			host.input_devices()
				.ok()?
				.find(|d| {
					d.id().ok().is_some_and(|id| id.to_string() == wanted)
						|| d.description().ok().is_some_and(|desc| desc.name() == wanted)
				})
		})
		.or_else(|| host.default_input_device());
	let Some(device) = device else {
		let _ = ready.send(Err("No microphone found".into()));
		return;
	};
	let Ok(supported) = device.default_input_config() else {
		let _ = ready.send(Err("The microphone format is unavailable".into()));
		return;
	};
	let rate = supported.sample_rate();
	let channels = usize::from(supported.channels()).max(1);
	let limit = rate as usize * MAX_SECONDS;
	let config = supported.config();
	let stream = match supported.sample_format() {
		cpal::SampleFormat::F32 => input::<f32>(&device, config, channels, limit, samples),
		cpal::SampleFormat::I16 => input::<i16>(&device, config, channels, limit, samples),
		cpal::SampleFormat::I32 => input::<i32>(&device, config, channels, limit, samples),
		cpal::SampleFormat::U16 => input::<u16>(&device, config, channels, limit, samples),
		_ => Err("Unsupported microphone format".into()),
	};
	let stream = match stream {
		Ok(stream) => stream,
		Err(error) => {
			let _ = ready.send(Err(error));
			return;
		}
	};
	if stream.play().is_err() {
		let _ = ready.send(Err("Could not start the microphone".into()));
		return;
	}
	let _ = ready.send(Ok(rate));
	while !stop.load(Ordering::Acquire) {
		std::thread::sleep(Duration::from_millis(30));
	}
	drop(stream);
}

fn input<T>(
	device: &cpal::Device,
	config: cpal::StreamConfig,
	channels: usize,
	limit: usize,
	samples: Arc<Mutex<Vec<f32>>>,
) -> Result<cpal::Stream, String>
where
	T: cpal::SizedSample,
	f32: cpal::FromSample<T>,
{
	use cpal::traits::DeviceTrait;
	device
		.build_input_stream::<T, _, _>(
			config,
			move |data: &[T], _| {
				let mut samples = samples.lock().unwrap_or_else(|p| p.into_inner());
				for frame in data.chunks(channels) {
					if samples.len() >= limit {
						return;
					}
					let sum: f32 = frame.iter().map(|sample| sample.to_sample::<f32>()).sum();
					samples.push(sum / frame.len() as f32);
				}
			},
			|_| {},
			None,
		)
		.map_err(|_| "Could not open the microphone; check its permission".into())
}

// ---- Encoding: 48 kHz mono Opus in Ogg, plus Discord's waveform ----

const OPUS_RATE: u32 = 48_000;
const FRAME: usize = 960;
const PRE_SKIP: u16 = 312;

fn encode(samples: &[f32], rate: u32) -> Result<(Vec<u8>, f64, String), String> {
	let pcm = resample(samples, rate);
	let seconds = pcm.len() as f64 / f64::from(OPUS_RATE);
	if seconds < 0.5 {
		return Err("The recording is too short".into());
	}
	let mut encoder = opus2::Encoder::new(OPUS_RATE, opus2::Channels::Mono, opus2::Application::Voip)
		.map_err(|_| "Could not start the Opus encoder".to_owned())?;
	let _ = encoder.set_bitrate(opus2::Bitrate::Bits(64_000));
	let mut packets = Vec::new();
	let mut buffer = [0_u8; 4000];
	for chunk in pcm.chunks(FRAME) {
		let mut frame = [0.0_f32; FRAME];
		frame[..chunk.len()].copy_from_slice(chunk);
		let size = encoder
			.encode_float(&frame, &mut buffer)
			.map_err(|_| "Opus encoding failed".to_owned())?;
		packets.push(buffer[..size].to_vec());
	}
	let ogg = ogg_opus(&packets, pcm.len() as u64);
	Ok((ogg, seconds, base64(&waveform(&pcm, seconds))))
}

fn resample(samples: &[f32], rate: u32) -> Vec<f32> {
	if rate == OPUS_RATE || rate == 0 || samples.is_empty() {
		return samples.to_vec();
	}
	let ratio = f64::from(rate) / f64::from(OPUS_RATE);
	let length = (samples.len() as f64 / ratio) as usize;
	(0..length)
		.map(|index| {
			let position = index as f64 * ratio;
			let low = position.floor() as usize;
			let high = (low + 1).min(samples.len() - 1);
			let weight = (position - low as f64) as f32;
			samples[low] * (1.0 - weight) + samples[high] * weight
		})
		.collect()
}

/// Up to 256 loudness bytes, about ten per second, scaled so the loudest is 255.
fn waveform(pcm: &[f32], seconds: f64) -> Vec<u8> {
	// Discord shows 32 to 256 points; official clients use about ten per second.
	let buckets = ((seconds * 10.0) as usize).clamp(32, 256);
	let size = (pcm.len() / buckets).max(1);
	let levels: Vec<f32> = pcm
		.chunks(size)
		.take(buckets)
		.map(|chunk| (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32).sqrt())
		.collect();
	let peak = levels.iter().copied().fold(0.0_f32, f32::max).max(1e-6);
	levels.iter().map(|level| (level / peak * 255.0) as u8).collect()
}

fn base64(bytes: &[u8]) -> String {
	const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
	for chunk in bytes.chunks(3) {
		let n = (u32::from(chunk[0]) << 16)
			| (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
			| u32::from(*chunk.get(2).unwrap_or(&0));
		out.push(TABLE[(n >> 18) as usize & 63] as char);
		out.push(TABLE[(n >> 12) as usize & 63] as char);
		out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
		out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
	}
	out
}

fn ogg_opus(packets: &[Vec<u8>], samples: u64) -> Vec<u8> {
	let serial = 0x5345_5245; // "SERE"
	let mut out = Vec::new();
	let mut sequence = 0_u32;
	let mut head = b"OpusHead".to_vec();
	head.push(1); // version
	head.push(1); // channels
	head.extend_from_slice(&PRE_SKIP.to_le_bytes());
	head.extend_from_slice(&OPUS_RATE.to_le_bytes());
	head.extend_from_slice(&0_i16.to_le_bytes()); // gain
	head.push(0); // mapping family
	ogg_page(&mut out, &[head], 0, serial, &mut sequence, 0x02);
	let vendor = b"Serein Mods";
	let mut tags = b"OpusTags".to_vec();
	tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
	tags.extend_from_slice(vendor);
	tags.extend_from_slice(&0_u32.to_le_bytes());
	ogg_page(&mut out, &[tags], 0, serial, &mut sequence, 0);
	let total = u64::from(PRE_SKIP) + samples;
	let mut granule = u64::from(PRE_SKIP);
	let mut page: Vec<Vec<u8>> = Vec::new();
	let mut segments = 0;
	for (index, packet) in packets.iter().enumerate() {
		let needed = packet.len() / 255 + 1;
		if segments + needed > 255 && !page.is_empty() {
			ogg_page(&mut out, &page, granule.min(total), serial, &mut sequence, 0);
			page.clear();
			segments = 0;
		}
		page.push(packet.clone());
		segments += needed;
		granule += FRAME as u64;
		if index + 1 == packets.len() {
			ogg_page(&mut out, &page, total, serial, &mut sequence, 0x04);
		}
	}
	out
}

fn ogg_page(out: &mut Vec<u8>, packets: &[Vec<u8>], granule: u64, serial: u32, sequence: &mut u32, flags: u8) {
	let mut lacing = Vec::new();
	for packet in packets {
		lacing.extend(std::iter::repeat_n(255_u8, packet.len() / 255));
		lacing.push((packet.len() % 255) as u8);
	}
	let start = out.len();
	out.extend_from_slice(b"OggS");
	out.push(0);
	out.push(flags);
	out.extend_from_slice(&granule.to_le_bytes());
	out.extend_from_slice(&serial.to_le_bytes());
	out.extend_from_slice(&sequence.to_le_bytes());
	out.extend_from_slice(&[0; 4]); // checksum, filled below
	out.push(lacing.len() as u8);
	out.extend_from_slice(&lacing);
	for packet in packets {
		out.extend_from_slice(packet);
	}
	let crc = ogg_crc(&out[start..]);
	out[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
	*sequence += 1;
}

fn ogg_crc(data: &[u8]) -> u32 {
	let mut crc = 0_u32;
	for byte in data {
		crc ^= u32::from(*byte) << 24;
		for _ in 0..8 {
			crc = if crc & 0x8000_0000 != 0 { (crc << 1) ^ 0x04c1_1db7 } else { crc << 1 };
		}
	}
	crc
}
