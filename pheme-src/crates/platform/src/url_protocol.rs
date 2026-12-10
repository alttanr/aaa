//! `discord://` deep-link URL parsing and Windows protocol handler registration.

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

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn register_discord_protocol() -> Result<(), &'static str> {
	use std::os::windows::ffi::OsStrExt;
	use windows::Win32::System::Registry::{
		HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
		RegCreateKeyExW, RegSetValueExW,
	};
	use windows::core::PCWSTR;

	let exe = std::env::current_exe().map_err(|_| "Could not locate current executable")?;
	let command = format!("\"{}\" \"%1\"", exe.display());

	fn wide(s: &str) -> Vec<u16> {
		std::ffi::OsStr::new(s)
			.encode_wide()
			.chain(std::iter::once(0))
			.collect()
	}

	fn set_str(key: HKEY, name: Option<&str>, value: &str) -> Result<(), &'static str> {
		let name_w = name.map(wide);
		let val_w = wide(value);
		let bytes = unsafe {
			std::slice::from_raw_parts(val_w.as_ptr().cast::<u8>(), val_w.len() * 2)
		};
		let err = unsafe {
			RegSetValueExW(
				key,
				name_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
				Some(0),
				REG_SZ,
				Some(bytes),
			)
		};
		if err.0 == 0 {
			Ok(())
		} else {
			Err("Could not write Windows registry key")
		}
	}

	let base_w = wide(r"Software\Classes\discord");
	let mut base_key = HKEY::default();
	let err = unsafe {
		RegCreateKeyExW(
			HKEY_CURRENT_USER,
			PCWSTR(base_w.as_ptr()),
			Some(0),
			PCWSTR::null(),
			REG_OPTION_NON_VOLATILE,
			KEY_WRITE,
			None,
			&mut base_key,
			None,
		)
	};
	if err.0 != 0 {
		return Err("Could not open HKCU\\Software\\Classes\\discord");
	}
	let res = (|| {
		set_str(base_key, None, "URL:Discord Protocol")?;
		set_str(base_key, Some("URL Protocol"), "")?;
		let cmd_w = wide(r"shell\open\command");
		let mut cmd_key = HKEY::default();
		let err = unsafe {
			RegCreateKeyExW(
				base_key,
				PCWSTR(cmd_w.as_ptr()),
				Some(0),
				PCWSTR::null(),
				REG_OPTION_NON_VOLATILE,
				KEY_WRITE,
				None,
				&mut cmd_key,
				None,
			)
		};
		if err.0 != 0 {
			return Err("Could not create shell\\open\\command key");
		}
		let r = set_str(cmd_key, None, &command);
		unsafe {
			let _ = RegCloseKey(cmd_key);
		}
		r
	})();
	unsafe {
		let _ = RegCloseKey(base_key);
	}
	res
}

#[cfg(not(target_os = "windows"))]
pub fn register_discord_protocol() -> Result<(), &'static str> {
	Err("Protocol registration is only implemented on Windows")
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
