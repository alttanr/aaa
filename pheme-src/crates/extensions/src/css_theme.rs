//! BetterDiscord and Vencord `.theme.css` / `.css` theme parser.
use crate::{API_VERSION, Error, ExtensionKind, Manifest, Package, Theme, ThemePalette, ThemeStyle};
use std::collections::{BTreeMap, HashMap};

pub(crate) fn parse_css_package(bytes: &[u8]) -> Result<Package, Error> {
	let text = std::str::from_utf8(bytes).map_err(|_| Error::Invalid)?;
	if !looks_like_css_theme(text) {
		return Err(Error::Invalid);
	}
	let meta = parse_metadata(text);
	let name = meta
		.get("name")
		.cloned()
		.filter(|s| !s.is_empty())
		.unwrap_or_else(|| "Imported CSS Theme".to_owned());
	let author = meta
		.get("author")
		.cloned()
		.filter(|s| !s.is_empty())
		.unwrap_or_else(|| "Community".to_owned());
	let version = normalize_semver(meta.get("version").map(String::as_str));
	let source = meta
		.get("source")
		.or_else(|| meta.get("website"))
		.cloned()
		.filter(|s| s.starts_with("https://") || s.starts_with("http://"))
		.unwrap_or_else(|| "https://betterdiscord.app/themes".to_owned());
	let id = slug_id(&name);

	let (root_vars, dark_vars, light_vars) = extract_css_vars(text);
	let mut merged_dark = root_vars.clone();
	merged_dark.extend(dark_vars);
	let mut merged_light = root_vars;
	merged_light.extend(light_vars.clone());

	let dark = build_palette(&merged_dark);
	let light = if light_vars.is_empty() {
		ThemePalette::default()
	} else {
		build_palette(&merged_light)
	};
	if dark.colors.is_empty() && light.colors.is_empty() {
		return Err(Error::Invalid);
	}

	Ok(Package {
		background_image: Vec::new(),
		cover_image: Vec::new(),
		manifest: Manifest {
			api_version: API_VERSION,
			id,
			name: truncate(&name, 64),
			version,
			author: truncate(&author, 64),
			license: "Unknown".to_owned(),
			source: truncate(&source, 200),
			kind: ExtensionKind::Theme,
			capabilities: Vec::new(),
			actions: Vec::new(),
		},
		theme: Some(Theme {
			light,
			dark,
			style: ThemeStyle::default(),
		}),
		wasm: Vec::new(),
	})
}

fn looks_like_css_theme(text: &str) -> bool {
	let trimmed = text.trim_start();
	!trimmed.starts_with('{')
		&& (text.contains("@name")
			|| text.contains(":root")
			|| text.contains(".theme-dark")
			|| text.contains(".theme-light")
			|| text.contains("--background-"))
}

fn parse_metadata(text: &str) -> HashMap<String, String> {
	let mut out = HashMap::new();
	let Some(start) = text.find("/**") else {
		return out;
	};
	let Some(rel_end) = text[start..].find("*/") else {
		return out;
	};
	for line in text[start + 3..start + rel_end].lines() {
		let line = line.trim().trim_start_matches('*').trim();
		if let Some(rest) = line.strip_prefix('@')
			&& let Some((key, val)) = rest.split_once(char::is_whitespace)
		{
			out.insert(key.trim().to_ascii_lowercase(), val.trim().to_owned());
		}
	}
	out
}

fn normalize_semver(raw: Option<&str>) -> String {
	let Some(raw) = raw else {
		return "1.0.0".to_owned();
	};
	let parts: Vec<u32> = raw
		.trim()
		.trim_start_matches('v')
		.split(|c: char| !c.is_ascii_digit())
		.filter(|s| !s.is_empty())
		.take(3)
		.filter_map(|s| s.parse().ok())
		.collect();
	match parts.as_slice() {
		[a, b, c] => format!("{a}.{b}.{c}"),
		[a, b] => format!("{a}.{b}.0"),
		[a] => format!("{a}.0.0"),
		_ => "1.0.0".to_owned(),
	}
}

fn slug_id(name: &str) -> String {
	let mut slug = String::from("css-");
	let mut prev_dash = true;
	for ch in name.chars() {
		if ch.is_ascii_alphanumeric() {
			slug.push(ch.to_ascii_lowercase());
			prev_dash = false;
		} else if !prev_dash {
			slug.push('-');
			prev_dash = true;
		}
		if slug.len() >= 48 {
			break;
		}
	}
	while slug.ends_with('-') {
		slug.pop();
	}
	if slug.len() <= 4 {
		"css-imported-theme".to_owned()
	} else {
		slug
	}
}

fn truncate(s: &str, max: usize) -> String {
	s.chars().take(max).collect()
}

fn strip_css_comments(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut rest = text;
	while let Some(start) = rest.find("/*") {
		out.push_str(&rest[..start]);
		if let Some(end) = rest[start + 2..].find("*/") {
			rest = &rest[start + 2 + end + 2..];
		} else {
			rest = "";
			break;
		}
	}
	out.push_str(rest);
	out
}

fn extract_css_vars(
	text: &str,
) -> (
	HashMap<String, String>,
	HashMap<String, String>,
	HashMap<String, String>,
) {
	let cleaned = strip_css_comments(text);
	let mut root = HashMap::new();
	let mut dark = HashMap::new();
	let mut light = HashMap::new();

	let bytes = cleaned.as_bytes();
	let mut i = 0;
	let mut sel_start = 0;
	let mut depth = 0usize;
	let mut active_target: Option<u8> = None; // 0=root, 1=dark, 2=light
	let mut block_start = 0;

	while i < bytes.len() {
		match bytes[i] {
			b'{' => {
				if depth == 0 {
					let selector = cleaned[sel_start..i].to_ascii_lowercase();
					active_target = if selector.contains("theme-light") {
						Some(2)
					} else if selector.contains("theme-dark") {
						Some(1)
					} else if selector.contains(":root")
						|| selector.contains("body")
						|| selector.contains("html")
					{
						Some(0)
					} else {
						None
					};
					block_start = i + 1;
				}
				depth += 1;
			}
			b'}' if depth > 0 => {
				depth -= 1;
				if depth == 0 {
					if let Some(target) = active_target.take() {
						let body = &cleaned[block_start..i];
						let map = match target {
							1 => &mut dark,
							2 => &mut light,
							_ => &mut root,
						};
						parse_declarations(body, map);
					}
					sel_start = i + 1;
				}
			}
			b';' if depth == 0 => {
				sel_start = i + 1;
			}
			_ => {}
		}
		i += 1;
	}
	(root, dark, light)
}

fn parse_declarations(body: &str, map: &mut HashMap<String, String>) {
	for decl in body.split(';') {
		let decl = decl.trim();
		if !decl.starts_with("--") {
			continue;
		}
		if let Some((name, value)) = decl.split_once(':') {
			let key = name.trim().to_ascii_lowercase();
			let val = value.trim().trim_end_matches("!important").trim();
			if !val.is_empty() {
				map.insert(key, val.to_owned());
			}
		}
	}
}

fn resolve_var<'a>(vars: &'a HashMap<String, String>, raw: &'a str, depth: u8) -> &'a str {
	let trimmed = raw.trim();
	if depth >= 4 {
		return trimmed;
	}
	if let Some(inner) = trimmed.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
		let (var_name, fallback) = match inner.split_once(',') {
			Some((a, b)) => (a.trim(), Some(b.trim())),
			None => (inner.trim(), None),
		};
		let key = var_name.to_ascii_lowercase();
		if let Some(found) = vars.get(&key) {
			return resolve_var(vars, found, depth + 1);
		}
		if let Some(fb) = fallback {
			return resolve_var(vars, fb, depth + 1);
		}
	}
	trimmed
}

fn build_palette(vars: &HashMap<String, String>) -> ThemePalette {
	const MAPPINGS: &[(&str, &[&str])] = &[
		(
			"chat",
			&[
				"--background-primary",
				"--bg-overlay-chat",
				"--channeltextarea-background",
				"--chat-background-default",
			],
		),
		(
			"sidebar",
			&[
				"--background-secondary",
				"--background-secondary-alt",
				"--bg-base-secondary",
			],
		),
		(
			"base",
			&[
				"--background-tertiary",
				"--bg-base-tertiary",
				"--background-color",
				"--bg-base-primary",
			],
		),
		(
			"raised",
			&[
				"--background-floating",
				"--modal-background",
				"--bg-surface-raised",
			],
		),
		("hover", &["--background-modifier-hover"]),
		("selected", &["--background-modifier-selected"]),
		(
			"border",
			&["--background-modifier-accent", "--scrollbar-thin-thumb"],
		),
		("text", &["--text-normal", "--interactive-normal"]),
		(
			"text_strong",
			&["--header-primary", "--interactive-active"],
		),
		(
			"muted",
			&["--text-muted", "--channels-default", "--interactive-muted"],
		),
		("link", &["--text-link"]),
		(
			"accent",
			&[
				"--brand-experiment",
				"--brand-500",
				"--main-color",
				"--accent-color",
				"--accentcolor",
				"--control-brand-foreground",
			],
		),
		(
			"positive",
			&["--text-positive", "--status-positive", "--status-positive-background"],
		),
		("warning", &["--text-warning", "--status-warning"]),
		("danger", &["--text-danger", "--status-danger"]),
		("mention_bg", &["--mention-background"]),
		("mention_text", &["--mention-foreground"]),
	];

	let mut colors = BTreeMap::new();
	for &(theme_key, css_keys) in MAPPINGS {
		for &css_key in css_keys {
			if let Some(raw) = vars.get(css_key) {
				let resolved = resolve_var(vars, raw, 0);
				if let Some(hex) = parse_css_color(resolved) {
					colors.insert(theme_key.to_owned(), hex);
					break;
				}
			}
		}
	}
	ThemePalette {
		background: None,
		colors,
		backdrop: None,
	}
}

fn parse_css_color(raw: &str) -> Option<String> {
	let s = raw.trim();
	if let Some(hex) = s.strip_prefix('#') {
		let digits: Vec<char> = hex.chars().collect();
		return match digits.as_slice() {
			[r, g, b] if r.is_ascii_hexdigit() && g.is_ascii_hexdigit() && b.is_ascii_hexdigit() => {
				Some(format!("#{r}{r}{g}{g}{b}{b}"))
			}
			[r, g, b, a]
				if r.is_ascii_hexdigit()
					&& g.is_ascii_hexdigit()
					&& b.is_ascii_hexdigit()
					&& a.is_ascii_hexdigit() =>
			{
				Some(format!("#{r}{r}{g}{g}{b}{b}{a}{a}"))
			}
			_ if (digits.len() == 6 || digits.len() == 8)
				&& digits.iter().all(|c| c.is_ascii_hexdigit()) =>
			{
				Some(format!("#{}", hex.to_ascii_lowercase()))
			}
			_ => None,
		};
	}
	let lower = s.to_ascii_lowercase();
	if let Some(inner) = lower
		.strip_prefix("rgba(")
		.or_else(|| lower.strip_prefix("rgb("))
		.and_then(|rest| rest.strip_suffix(')'))
	{
		let parts: Vec<&str> = inner
			.split(|c: char| c == ',' || c == '/' || c.is_whitespace())
			.filter(|p| !p.is_empty())
			.collect();
		if parts.len() >= 3 {
			let r = parse_u8_chan(parts[0])?;
			let g = parse_u8_chan(parts[1])?;
			let b = parse_u8_chan(parts[2])?;
			if let Some(a_str) = parts.get(3) {
				let a = parse_alpha(a_str)?;
				return Some(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"));
			}
			return Some(format!("#{r:02x}{g:02x}{b:02x}"));
		}
	}
	if let Some(inner) = lower
		.strip_prefix("hsla(")
		.or_else(|| lower.strip_prefix("hsl("))
		.and_then(|rest| rest.strip_suffix(')'))
	{
		let parts: Vec<&str> = inner
			.split(|c: char| c == ',' || c == '/' || c.is_whitespace())
			.filter(|p| !p.is_empty())
			.collect();
		if parts.len() >= 3 {
			let h: f32 = parts[0].trim_end_matches("deg").parse().ok()?;
			let s: f32 = parts[1].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
			let l: f32 = parts[2].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
			let (r, g, b) = hsl_to_rgb(h, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
			if let Some(a_str) = parts.get(3) {
				let a = parse_alpha(a_str)?;
				return Some(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"));
			}
			return Some(format!("#{r:02x}{g:02x}{b:02x}"));
		}
	}
	None
}

fn parse_u8_chan(s: &str) -> Option<u8> {
	if let Some(pct) = s.strip_suffix('%') {
		let p: f32 = pct.parse().ok()?;
		Some((p.clamp(0.0, 100.0) * 2.55).round() as u8)
	} else {
		let v: f32 = s.parse().ok()?;
		Some(v.clamp(0.0, 255.0).round() as u8)
	}
}

fn parse_alpha(s: &str) -> Option<u8> {
	if let Some(pct) = s.strip_suffix('%') {
		let p: f32 = pct.parse().ok()?;
		Some((p.clamp(0.0, 100.0) * 2.55).round() as u8)
	} else {
		let v: f32 = s.parse().ok()?;
		let norm = if v > 1.0 { v / 255.0 } else { v };
		Some((norm.clamp(0.0, 1.0) * 255.0).round() as u8)
	}
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
	let h = ((h % 360.0) + 360.0) % 360.0 / 360.0;
	if s == 0.0 {
		let v = (l * 255.0).round() as u8;
		return (v, v, v);
	}
	let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
	let p = 2.0 * l - q;
	let hue_to_rgb = |mut t: f32| {
		if t < 0.0 {
			t += 1.0;
		}
		if t > 1.0 {
			t -= 1.0;
		}
		if t < 1.0 / 6.0 {
			p + (q - p) * 6.0 * t
		} else if t < 0.5 {
			q
		} else if t < 2.0 / 3.0 {
			p + (q - p) * (2.0 / 3.0 - t) * 6.0
		} else {
			p
		}
	};
	(
		(hue_to_rgb(h + 1.0 / 3.0) * 255.0).round() as u8,
		(hue_to_rgb(h) * 255.0).round() as u8,
		(hue_to_rgb(h - 1.0 / 3.0) * 255.0).round() as u8,
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_betterdiscord_and_vencord_css_themes() {
		let css = br#"/**
 * @name Midnight Pulse
 * @author Tester
 * @version 2.1
 * @source https://betterdiscord.app/theme/MidnightPulse
 */
:root {
  --main-color: #ec4899;
}
.theme-dark {
  --background-primary: #121218;
  --background-secondary: rgb(24, 24, 32);
  --background-tertiary: #0b0b10;
  --text-normal: #f4f4f5;
  --brand-experiment: var(--main-color);
}
"#;
		let pkg = parse_css_package(css).unwrap();
		assert_eq!(pkg.manifest.name, "Midnight Pulse");
		assert_eq!(pkg.manifest.author, "Tester");
		assert_eq!(pkg.manifest.version, "2.1.0");
		assert_eq!(pkg.manifest.kind, ExtensionKind::Theme);
		let dark = &pkg.theme.as_ref().unwrap().dark;
		assert_eq!(dark.colors.get("chat").map(String::as_str), Some("#121218"));
		assert_eq!(dark.colors.get("sidebar").map(String::as_str), Some("#181820"));
		assert_eq!(dark.colors.get("accent").map(String::as_str), Some("#ec4899"));
	}
}
