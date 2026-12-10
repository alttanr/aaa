//! `discord://` links: parsing, the opt-in Windows handler, and handing a link to the running app.
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiscordLink {
	Channel {
		guild: Option<u64>,
		channel: u64,
		message: Option<u64>,
	},
	Invite(String),
}

pub fn parse_discord_url(raw: &str) -> Option<DiscordLink> {
	let rest = raw
		.trim()
		.strip_prefix("discord://")
		.or_else(|| raw.trim().strip_prefix("DISCORD://"))?;
	let rest = rest.split(['?', '#']).next().unwrap_or(rest);
	let rest = rest
		.strip_prefix("-/")
		.or_else(|| rest.strip_prefix("discord.com/"))
		.or_else(|| rest.strip_prefix("discordapp.com/"))
		.unwrap_or(rest);
	let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
	match parts.as_slice() {
		["channels", guild_str, ch_str, ..] => {
			let guild = if *guild_str == "@me" {
				None
			} else {
				Some(guild_str.parse::<u64>().ok().filter(|&id| id != 0)?)
			};
			let channel = ch_str.parse::<u64>().ok().filter(|&id| id != 0)?;
			let message = parts
				.get(3)
				.and_then(|s| s.parse::<u64>().ok())
				.filter(|&id| id != 0);
			Some(DiscordLink::Channel {
				guild,
				channel,
				message,
			})
		}
		["invite", code] if !code.is_empty() && code.len() <= 64 => {
			Some(DiscordLink::Invite((*code).to_owned()))
		}
		_ => None,
	}
}

/// Where a second launch leaves its link for the running app, which removes it when reading.
fn handoff_file() -> Option<PathBuf> {
	let folder = if option_env!("SEREIN_MODS_AAA").is_some() {
		"aaa"
	} else {
		"Serein"
	};
	Some(
		PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
			.join(folder)
			.join("serein-mods")
			.join("open-link.txt"),
	)
}

/// Leaves this launch's link, if it has one. Call before claiming the instance, which wakes the
/// running app to read it.
pub fn hand_off(args: impl Iterator<Item = String>) {
	let Some(link) = args
		.skip(1)
		.find(|arg| arg.len() <= 512 && parse_discord_url(arg).is_some())
	else {
		return;
	};
	if let Some(path) = handoff_file() {
		if let Some(parent) = path.parent() {
			let _ = std::fs::create_dir_all(parent);
		}
		let _ = std::fs::write(path, link);
	}
}

/// Takes the link a later launch left, removing its file.
pub fn take_handed_off() -> Option<DiscordLink> {
	let path = handoff_file()?;
	let text = std::fs::read_to_string(&path).ok();
	let _ = std::fs::remove_file(path);
	parse_discord_url(&text?)
}

#[cfg(target_os = "windows")]
pub use native::{load, save};

#[cfg(not(target_os = "windows"))]
pub fn load() -> Option<bool> {
	None
}
#[cfg(not(target_os = "windows"))]
pub fn save(_enabled: bool) -> Result<(), &'static str> {
	Err("Opening discord:// links is only available on Windows.")
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod native {
	use windows::{
		Win32::{
			Foundation::ERROR_SUCCESS,
			System::Registry::{
				HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW,
				RegGetValueW, RegSetKeyValueW,
			},
		},
		core::{HSTRING, PCWSTR},
	};

	const BASE: &str = r"Software\Classes\discord";
	/// Present only while the owner has this setting on; holds the command it replaced, if any.
	const PREVIOUS: &str = "PhemePrevious";
	const WRITE_ERROR: &str = "Could not change which app opens discord:// links.";

	fn own_command() -> Option<String> {
		let exe = std::env::current_exe().ok()?;
		Some(format!("\"{}\" \"%1\"", exe.to_str()?))
	}

	/// Whether `discord://` links open here; `None` when this program cannot be registered.
	/// Versions before 1.2.9 registered themselves without asking, which this undoes.
	pub fn load() -> Option<bool> {
		let own = own_command()?;
		if command(BASE).as_deref() != Some(own.as_str()) {
			return Some(false);
		}
		if read(BASE, PREVIOUS).is_none() {
			let _ = disable(BASE, &own);
			return Some(false);
		}
		Some(true)
	}

	pub fn save(enabled: bool) -> Result<(), &'static str> {
		let own = own_command().ok_or(WRITE_ERROR)?;
		if enabled {
			enable(BASE, &own)
		} else {
			disable(BASE, &own)
		}
	}

	fn command_key(base: &str) -> String {
		format!(r"{base}\shell\open\command")
	}
	fn command(base: &str) -> Option<String> {
		read(&command_key(base), "")
	}

	fn enable(base: &str, own: &str) -> Result<(), &'static str> {
		let previous = command(base).filter(|command| command != own);
		if previous.is_some() || read(base, PREVIOUS).is_none() {
			write(base, PREVIOUS, previous.as_deref().unwrap_or_default())?;
		}
		write(base, "", "URL:Discord Protocol")?;
		write(base, "URL Protocol", "")?;
		write(&command_key(base), "", own)
	}

	/// Gives links back to the app that had them. Another app's newer registration is left alone.
	fn disable(base: &str, own: &str) -> Result<(), &'static str> {
		let previous = read(base, PREVIOUS);
		if command(base).as_deref() == Some(own) {
			match previous.as_deref() {
				Some(previous) if !previous.is_empty() => {
					write(&command_key(base), "", previous)?;
				}
				_ => {
					let key = HSTRING::from(base);
					// SAFETY: the name is terminated and lives for the call.
					let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &key) };
					return (status == ERROR_SUCCESS).then_some(()).ok_or(WRITE_ERROR);
				}
			}
		}
		if previous.is_some() {
			let (key, name) = (HSTRING::from(base), HSTRING::from(PREVIOUS));
			// SAFETY: both names are terminated and live for the call.
			let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name) };
			if status != ERROR_SUCCESS {
				return Err(WRITE_ERROR);
			}
		}
		Ok(())
	}

	fn read(key: &str, name: &str) -> Option<String> {
		let (key, name) = (HSTRING::from(key), HSTRING::from(name));
		let mut data = [0_u16; 2048];
		let mut bytes = std::mem::size_of_val(&data) as u32;
		// SAFETY: names are terminated and live for the call; the buffer's byte size is exact,
		// and RegGetValueW terminates the string or rejects an oversized one.
		let status = unsafe {
			RegGetValueW(
				HKEY_CURRENT_USER,
				&key,
				&name,
				RRF_RT_REG_SZ,
				None,
				Some(data.as_mut_ptr().cast()),
				Some(&mut bytes),
			)
		};
		if status != ERROR_SUCCESS {
			return None;
		}
		let units = data.iter().position(|unit| *unit == 0)?;
		String::from_utf16(&data[..units]).ok()
	}

	fn write(key: &str, name: &str, value: &str) -> Result<(), &'static str> {
		let (key, name) = (HSTRING::from(key), HSTRING::from(name));
		let data: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
		// SAFETY: names and data are terminated and live for the call; the byte size is exact.
		let status = unsafe {
			RegSetKeyValueW(
				HKEY_CURRENT_USER,
				PCWSTR(key.as_ptr()),
				PCWSTR(name.as_ptr()),
				REG_SZ.0,
				Some(data.as_ptr().cast()),
				(data.len() * 2) as u32,
			)
		};
		(status == ERROR_SUCCESS).then_some(()).ok_or(WRITE_ERROR)
	}

	#[cfg(test)]
	#[test]
	fn turning_links_off_gives_them_back() {
		// A throwaway key: the real discord:// registration is never touched.
		let base = format!(r"Software\Classes\pheme-test-{}", std::process::id());
		let (own, other) = ("\"C:\\pheme.exe\" \"%1\"", "\"C:\\Discord.exe\" --url -- \"%1\"");
		enable(&base, own).unwrap();
		assert_eq!(command(&base).as_deref(), Some(own));
		assert_eq!(read(&base, PREVIOUS).as_deref(), Some(""));
		disable(&base, own).unwrap();
		assert!(command(&base).is_none() && read(&base, "URL Protocol").is_none());

		write(&command_key(&base), "", other).unwrap();
		for _ in 0..2 {
			enable(&base, own).unwrap();
			assert_eq!(read(&base, PREVIOUS).as_deref(), Some(other));
		}
		disable(&base, own).unwrap();
		assert_eq!(command(&base).as_deref(), Some(other));
		assert!(read(&base, PREVIOUS).is_none());

		// Another app took the links since: turning ours off leaves it in place.
		enable(&base, own).unwrap();
		write(&command_key(&base), "", other).unwrap();
		disable(&base, own).unwrap();
		assert_eq!(command(&base).as_deref(), Some(other));
		let key = HSTRING::from(base.as_str());
		// SAFETY: removes only this test's own key; the name lives for the call.
		let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &key) };
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_discord_deep_links() {
		assert_eq!(
			parse_discord_url("discord://-/channels/123/456/789"),
			Some(DiscordLink::Channel {
				guild: Some(123),
				channel: 456,
				message: Some(789),
			})
		);
		assert_eq!(
			parse_discord_url("discord://-/channels/@me/456"),
			Some(DiscordLink::Channel {
				guild: None,
				channel: 456,
				message: None,
			})
		);
		assert_eq!(
			parse_discord_url("discord://discord.com/invite/pheme"),
			Some(DiscordLink::Invite("pheme".into()))
		);
	}
}
