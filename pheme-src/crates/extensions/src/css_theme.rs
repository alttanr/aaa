//! BetterDiscord and Vencord `.theme.css` / `.css` theme parser.
use crate::{
	API_VERSION, Background, BackgroundFit, BackgroundTarget, Error, ExtensionKind, Manifest,
	Package, Theme, ThemePalette, ThemeStyle,
};
use std::collections::{BTreeMap, HashMap};

pub fn parse_css_package(bytes: &[u8]) -> Result<Package, Error> {
	parse_css_package_with_extras(bytes, &[])
}

pub fn parse_css_package_with_extras(bytes: &[u8], extra_css: &[Vec<u8>]) -> Result<Package, Error> {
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

	// Base vars from @imported CSS sheets first, overridden by the theme's own CSS.
	let (mut root_vars, mut dark_vars, mut light_vars) =
		(HashMap::new(), HashMap::new(), HashMap::new());
	for extra in extra_css {
		if let Ok(extra_text) = std::str::from_utf8(extra) {
			let (er, ed, el) = extract_css_vars(extra_text);
			root_vars.extend(er);
			dark_vars.extend(ed);
			light_vars.extend(el);
		}
	}
	let (tr, td, tl) = extract_css_vars(text);
	root_vars.extend(tr);
	dark_vars.extend(td);
	light_vars.extend(tl.clone());

	let has_bg_url = extract_background_image_url(bytes).is_some()
		|| extra_css
			.iter()
			.any(|extra| extract_background_image_url(extra).is_some());

	let mut merged_dark = root_vars.clone();
	merged_dark.extend(dark_vars);
	let mut merged_light = root_vars;
	merged_light.extend(light_vars.clone());

	let dark = build_palette(&merged_dark, true, has_bg_url);
	let light = if light_vars.is_empty() {
		ThemePalette::default()
	} else {
		build_palette(&merged_light, false, has_bg_url)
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

pub fn extract_import_urls(bytes: &[u8]) -> Vec<String> {
	let Ok(text) = std::str::from_utf8(bytes) else {
		return Vec::new();
	};
	let cleaned = strip_css_comments(text);
	let lower = cleaned.to_ascii_lowercase();
	let mut urls = Vec::new();
	let mut pos = 0usize;
	while let Some(rel) = lower[pos..].find("@import") {
		let start = pos + rel + "@import".len();
		let rest = &cleaned[start..];
		let end = rest.find(';').unwrap_or(rest.len());
		let stmt = rest[..end].trim();
		let url = extract_url_token(stmt).or_else(|| extract_quoted_token(stmt));
		if let Some(url) = url
			&& url.starts_with("https://")
			&& !urls.contains(&url)
		{
			urls.push(url);
			if urls.len() >= 4 {
				break;
			}
		}
		pos = start + end.min(rest.len());
	}
	urls
}

fn extract_quoted_token(stmt: &str) -> Option<String> {
	let first = stmt.chars().next()?;
	if first != '"' && first != '\'' {
		return None;
	}
	let rest = &stmt[first.len_utf8()..];
	let end = rest.find(first)?;
	let inner = rest[..end].trim();
	(!inner.is_empty()).then(|| inner.to_owned())
}

pub fn extract_background_image_url(bytes: &[u8]) -> Option<String> {
	let text = std::str::from_utf8(bytes).ok()?;
	let (root, dark, _) = extract_css_vars(text);
	let raw = dark
		.get("--background-image")
		.or_else(|| root.get("--background-image"))?;
	let url = extract_url_token(raw)?;
	url.starts_with("https://").then_some(url)
}

fn extract_url_token(s: &str) -> Option<String> {
	let lower = s.to_ascii_lowercase();
	let start = lower.find("url(")? + 4;
	let rest = &s[start..];
	let end = rest.find(')')?;
	let inner = rest[..end].trim().trim_matches(|c| c == '"' || c == '\'');
	(!inner.is_empty()).then(|| inner.to_owned())
}

fn looks_like_css_theme(text: &str) -> bool {
	let trimmed = text.trim_start();
	!trimmed.starts_with('{')
		&& (text.contains("@name")
			|| text.contains(":root")
			|| text.contains(".theme-dark")
			|| text.contains(".theme-light")
			|| text.contains("--background-")
			|| text.contains("--main-color"))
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

/// Classify a CSS selector cleanly, including `:is(.theme-dark, .theme-light .theme-dark)`
/// and comma-separated selectors like `:root, .theme-dark` or `.theme-dark, .theme-light`.
fn classify_selector(selector: &str) -> Option<u8> {
	let s = selector.trim().to_ascii_lowercase();
	let inner = s
		.strip_prefix(":is(")
		.and_then(|rest| rest.strip_suffix(')'))
		.unwrap_or(&s);
	let mut has_dark = false;
	let mut has_light = false;
	let mut has_root = false;
	for branch in inner.split(',') {
		let b = branch.trim();
		let dark_pos = [".theme-darker", ".theme-midnight", ".theme-dark"]
			.into_iter()
			.filter_map(|pat| b.rfind(pat))
			.max();
		let light_pos = b.rfind(".theme-light");
		match (dark_pos, light_pos) {
			(Some(d), Some(l)) => {
				if l > d {
					has_light = true;
				} else {
					has_dark = true;
				}
			}
			(Some(_), None) => has_dark = true,
			(None, Some(_)) => has_light = true,
			(None, None) => {
				if b.contains(":root") || b.contains("body") || b.contains("html") {
					has_root = true;
				}
			}
		}
	}
	match (has_dark, has_light, has_root) {
		(true, false, _) => Some(1),
		(false, true, _) => Some(2),
		(true, true, _) | (false, false, true) => Some(0),
		(false, false, false) => None,
	}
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
	let mut scope_stack: Vec<(bool, Option<u8>, usize)> = Vec::new();
	let mut quote: Option<u8> = None;
	let mut url_parens = 0usize;

	while i < bytes.len() {
		let b = bytes[i];
		if let Some(q) = quote {
			if b == b'\\' && i + 1 < bytes.len() {
				i += 2;
				continue;
			}
			if b == q {
				quote = None;
			}
			i += 1;
			continue;
		}
		if b == b'"' || b == b'\'' {
			quote = Some(b);
			i += 1;
			continue;
		}
		if url_parens == 0
			&& bytes[i..].len() >= 4
			&& bytes[i..i + 4].eq_ignore_ascii_case(b"url(")
		{
			url_parens = 1;
			i += 4;
			continue;
		}
		if url_parens > 0 {
			if b == b'(' {
				url_parens += 1;
			} else if b == b')' {
				url_parens -= 1;
			}
			i += 1;
			continue;
		}
		match b {
			b'{' => {
				let selector = cleaned[sel_start..i].trim();
				let is_at_rule = selector.starts_with('@');
				let in_at_rule_only = scope_stack.iter().all(|(at, _, _)| *at);
				let target = if !is_at_rule && in_at_rule_only {
					classify_selector(selector)
				} else {
					None
				};
				scope_stack.push((is_at_rule, target, i + 1));
				sel_start = i + 1;
			}
			b'}' => {
				if let Some((is_at_rule, target, block_start)) = scope_stack.pop()
					&& !is_at_rule
					&& let Some(target) = target
				{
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
			b';' if scope_stack.iter().all(|(at, _, _)| *at) => {
				sel_start = i + 1;
			}
			_ => {}
		}
		i += 1;
	}
	(root, dark, light)
}

fn parse_declarations(body: &str, map: &mut HashMap<String, String>) {
	let bytes = body.as_bytes();
	let mut start = 0usize;
	let mut i = 0usize;
	let mut quote: Option<u8> = None;
	let mut paren_depth = 0usize;
	while i <= bytes.len() {
		let at_end = i == bytes.len();
		let mut split = at_end;
		if !at_end {
			let b = bytes[i];
			if let Some(q) = quote {
				if b == b'\\' && i + 1 < bytes.len() {
					i += 2;
					continue;
				}
				if b == q {
					quote = None;
				}
			} else if b == b'"' || b == b'\'' {
				quote = Some(b);
			} else if b == b'(' {
				paren_depth += 1;
			} else if b == b')' && paren_depth > 0 {
				paren_depth -= 1;
			} else if b == b';' && paren_depth == 0 {
				split = true;
			}
		}
		if split {
			let decl = body[start..i].trim();
			if decl.starts_with("--")
				&& let Some((name, value)) = decl.split_once(':')
			{
				let key = name.trim().to_ascii_lowercase();
				let val = value.trim().trim_end_matches("!important").trim();
				if !val.is_empty() {
					map.insert(key, val.to_owned());
				}
			}
			start = i + 1;
		}
		i += 1;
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

fn build_palette(vars: &HashMap<String, String>, dark: bool, has_bg_url: bool) -> ThemePalette {
	const MAPPINGS: &[(&str, &[&str], bool)] = &[
		(
			"chat",
			&[
				"--background-primary",
				"--bg-overlay-chat",
				"--channeltextarea-background",
				"--chat-background-default",
				"--background-shading",
			],
			true,
		),
		(
			"sidebar",
			&[
				"--background-secondary",
				"--background-secondary-alt",
				"--bg-base-secondary",
				"--background-shading",
			],
			true,
		),
		(
			"base",
			&[
				"--background-tertiary",
				"--bg-base-tertiary",
				"--background-color",
				"--bg-base-primary",
				"--background-shading",
			],
			true,
		),
		(
			"raised",
			&[
				"--background-floating",
				"--modal-background",
				"--bg-surface-raised",
				"--popout-shading",
				"--modal-shading",
				"--card-shading",
			],
			true,
		),
		("hover", &["--background-modifier-hover", "--card-shading"], true),
		(
			"selected",
			&[
				"--background-modifier-selected",
				"--input-shading",
				"--channel-selected-bg",
			],
			true,
		),
		(
			"border",
			&["--background-modifier-accent", "--scrollbar-thin-thumb"],
			false,
		),
		(
			"text",
			&[
				"--text-normal",
				"--interactive-normal",
				"--normal-text",
				"--channel-normal",
			],
			false,
		),
		(
			"text_strong",
			&["--header-primary", "--interactive-active", "--normal-text"],
			false,
		),
		(
			"muted",
			&[
				"--text-muted",
				"--channels-default",
				"--interactive-muted",
				"--muted-text",
				"--channel-muted",
			],
			false,
		),
		("link", &["--text-link"], false),
		(
			"accent",
			&[
				"--brand-experiment",
				"--brand-500",
				"--main-color",
				"--accent-color",
				"--accentcolor",
				"--control-brand-foreground",
				"--focus-color",
			],
			false,
		),
		(
			"positive",
			&[
				"--text-positive",
				"--status-positive",
				"--status-positive-background",
				"--success-color",
			],
			false,
		),
		(
			"warning",
			&["--text-warning", "--status-warning", "--idle-color"],
			false,
		),
		(
			"danger",
			&["--text-danger", "--status-danger", "--danger-color"],
			false,
		),
		("mention_bg", &["--mention-background"], false),
		("mention_text", &["--mention-foreground"], false),
	];

	let mut colors = BTreeMap::new();
	for &(theme_key, css_keys, is_surface) in MAPPINGS {
		for &css_key in css_keys {
			if let Some(raw) = vars.get(css_key) {
				let resolved = resolve_var(vars, raw, 0);
				if let Some([r, g, b, a]) = parse_css_rgba(resolved) {
					let hex = if is_surface && a < 255 {
						// Composite translucent shading onto a clean dark/light surface so UI stays readable.
						let (br, bg, bb) = if dark { (14u8, 18u8, 26u8) } else { (242u8, 243u8, 245u8) };
						let af = f32::from(a) / 255.0;
						let cr = (f32::from(r) * af + f32::from(br) * (1.0 - af)).round() as u8;
						let cg = (f32::from(g) * af + f32::from(bg) * (1.0 - af)).round() as u8;
						let cb = (f32::from(b) * af + f32::from(bb) * (1.0 - af)).round() as u8;
						format!("#{cr:02x}{cg:02x}{cb:02x}")
					} else if a < 255 {
						format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
					} else {
						format!("#{r:02x}{g:02x}{b:02x}")
					};
					colors.insert(theme_key.to_owned(), hex);
					break;
				}
			}
		}
	}
	let background = has_bg_url.then_some(Background {
		opacity: 55,
		fit: BackgroundFit::Cover,
		target: BackgroundTarget::Window,
		sections: None,
	});
	ThemePalette {
		background,
		colors,
		backdrop: None,
	}
}

fn parse_css_rgba(raw: &str) -> Option<[u8; 4]> {
	let s = raw.trim();
	if let Some(hex) = s.strip_prefix('#') {
		let digits: Vec<char> = hex.chars().collect();
		return match digits.as_slice() {
			[r, g, b]
				if r.is_ascii_hexdigit() && g.is_ascii_hexdigit() && b.is_ascii_hexdigit() =>
			{
				let r = u8::from_str_radix(&format!("{r}{r}"), 16).ok()?;
				let g = u8::from_str_radix(&format!("{g}{g}"), 16).ok()?;
				let b = u8::from_str_radix(&format!("{b}{b}"), 16).ok()?;
				Some([r, g, b, 255])
			}
			[r, g, b, a]
				if r.is_ascii_hexdigit()
					&& g.is_ascii_hexdigit()
					&& b.is_ascii_hexdigit()
					&& a.is_ascii_hexdigit() =>
			{
				let r = u8::from_str_radix(&format!("{r}{r}"), 16).ok()?;
				let g = u8::from_str_radix(&format!("{g}{g}"), 16).ok()?;
				let b = u8::from_str_radix(&format!("{b}{b}"), 16).ok()?;
				let a = u8::from_str_radix(&format!("{a}{a}"), 16).ok()?;
				Some([r, g, b, a])
			}
			_ if (digits.len() == 6 || digits.len() == 8)
				&& digits.iter().all(|c| c.is_ascii_hexdigit()) =>
			{
				let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
				let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
				let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
				let a = if digits.len() == 8 {
					u8::from_str_radix(&hex[6..8], 16).ok()?
				} else {
					255
				};
				Some([r, g, b, a])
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
			let a = parts.get(3).and_then(|a| parse_alpha(a)).unwrap_or(255);
			return Some([r, g, b, a]);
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
			let a = parts.get(3).and_then(|a| parse_alpha(a)).unwrap_or(255);
			return Some([r, g, b, a]);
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
	fn parses_clearvision_v7_betterdiscord_theme() {
		let css = br#"/**
 * @name ClearVision V7 for BetterDiscord
 * @author ClearVision Team
 * @version 7.0.1
 * @source https://github.com/ClearVision/ClearVision-v7
 */
:root {
  --main-color: #2780e6;
  --success-color: #43b581;
  --danger-color: #982929;
  --background-image: url(https://clearvision.github.io/images/sapphire.jpg);
}
:is(.theme-light, .theme-dark .theme-light) {
  --background-shading: rgba(252, 252, 252, 0.3);
  --normal-text: #36363c;
  --muted-text: #75757e;
}
:is(.theme-dark, .theme-light .theme-dark) {
  --background-shading: rgba(0, 0, 0, 0.4);
  --card-shading: rgba(0, 0, 0, 0.2);
  --normal-text: #d8d8db;
  --muted-text: #aeaeb4;
}
"#;
		let pkg = parse_css_package(css).unwrap();
		pkg.validate().unwrap();
		assert_eq!(pkg.manifest.name, "ClearVision V7 for BetterDiscord");
		let theme = pkg.theme.as_ref().unwrap();
		assert_eq!(theme.dark.colors.get("accent").map(String::as_str), Some("#2780e6"));
		assert_eq!(theme.dark.colors.get("text").map(String::as_str), Some("#d8d8db"));
		assert_eq!(theme.dark.colors.get("positive").map(String::as_str), Some("#43b581"));
		assert_eq!(theme.light.colors.get("text").map(String::as_str), Some("#36363c"));
		assert!(theme.dark.background.is_some());
		assert_eq!(
			extract_background_image_url(css).as_deref(),
			Some("https://clearvision.github.io/images/sapphire.jpg")
		);
	}
}
