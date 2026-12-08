# Writing a mod (changing Serein's source)

## Status

All eight mods are built, installed (release v1.0.0-nightly.20261205.116, 2026-12-06) and in `patches\`. Checked live: the Serein Mods window (Ctrl+Shift+F9) loads your devices, and Vencord Tweaks 1.4.0 sees every mod. Not yet tried live: sending a voice message, the Spotify player and controls, Decor, RelationshipNotifier alerts. Work on untested changes in `wip\` first, and save `serein-src` changes there before anything resets it.

## The mods

| Mod | What the user sees |
|---|---|
| PlatformIndicators | Desktop/mobile/web/VR icons in the status colour after names in the member list, DM list and chat message headers |
| CallTimer | "Voice Connected · 00:12:34" on the call panel |
| RelationshipNotifier | Warning toast when a friend, server or group removes you; your own unfriend/block/leave/delete in the last 2 minutes is ignored, and more than 3 removals at once (a resync) is ignored |
| BetterSessions | Serein Mods window (Ctrl+Shift+F9): devices with exact last-used times (UTC), rename; new-login toast, checked every 10 min; names and known device hashes in `%LOCALAPPDATA%\Serein\serein-mods\sessions.txt` |
| SpotifyControls | Player above the account panel for the Spotify account linked in Discord; polls every 5 s while playing, 20 s otherwise; controls need Spotify Premium |
| SpotifyShareCommands | `/track`, `/album`, `/artist` send the open.spotify.com link of what's playing |
| Decor | Other users' Decor decorations from decor.fieryflames.dev, drawn only when they have no Discord decoration; static first frame; users looked up in batches of 100, refreshed every 30 min; setting your own Decor isn't supported |
| VoiceMessages | Mic button beside the attach button: click to record, click again to send, right-click to discard; default microphone, up to 10 minutes, 48 kHz mono Ogg Opus with waveform, sent with voice-message flag 8192 |

Not a mod: stream 1080p/1440p/60fps. Serein's quality picker already allows it without Nitro.

## Files

| File | Holds |
|---|---|
| `crates/ui/src/mods.rs` | All UI code: indicators, call title, RelationshipNotifier, the per-frame hook, the Serein Mods window, Spotify player, slash-command links, Decor painting, voice button. Shared state in one `static MODS: Mutex<Mods>` |
| `crates/client-core/src/mods_bridge.rs` | The bridge: `Request` / `Response` enums, data types (`Session`, `Playback`, `Image`, `SpotifyCommand`), two bounded queues (256 each) |
| `apps/desktop/src/mods_net.rs` | The worker: drains requests every 200 ms, runs each in its own task, decodes images, records and encodes voice (cpal, opus2, own Ogg muxer) |
| `crates/discord-api/src/mods.rs` | HTTP: Discord routes through the client's own `request_limited` (authenticated, rate-limited; reachable because it's a child module, so no visibility change upstream), Spotify Web API, Decor API/CDN, plain downloads (https only, 4 MiB cap) |

## Hook points

Re-attach these when an update moves the code. Find them by the function named, not by line.

| File | Where | What it does |
|---|---|---|
| `crates/ui/src/lib.rs` | `mod mods;` near the other `mod` lines at the top | Declares the UI module |
| `crates/ui/src/lib.rs` | `member_rows`, the `show_name` closure | `trailing` gets `+ crate::mods::platform_width(ui, status, clients)`; after the server tag, `crate::mods::platform_indicators(ui, status, clients)` (PlatformIndicators, member list) |
| `crates/ui/src/categories.rs` | `channel_list`, DM row `show_name` closure | `user_platform_width` / `user_platform_indicators` with `state, user.id` (PlatformIndicators, DM list) |
| `crates/ui/src/timeline.rs` | Message header author row, `tag_trailing` | `+ crate::mods::message_platform_width(ui, state, message)`; `message_platform_indicators(...)` after the server tag, before the alternative-name switch (PlatformIndicators, chat) |
| `crates/ui/src/voice.rs` | `voice_card_section` | `let connected_at = call.connected_at;`; title text goes through `crate::mods::call_title(ui, title, connected, connected_at)` (CallTimer) |
| `crates/ui/src/lib.rs` | `MessagingUi::show`, after `show_frame` | `crate::mods::frame(ui.ctx(), state, &commands, &mut self.toasts)`: RelationshipNotifier, draining bridge responses, Spotify/sessions/Decor polling, Ctrl+Shift+F9 and the window |
| `crates/ui/src/lib.rs` | `account_card`, before "Reserved before the avatar" | `crate::mods::spotify_player(ui)` (SpotifyControls) |
| `crates/ui/src/lib.rs` | `composer`, after `self.extensions.composer_bar(...)` in `if !editing_here` | `crate::mods::voice_button(ui, state)` (VoiceMessages) |
| `crates/ui/src/slash_builtin.rs` | `Builtin` enum, `ALL` descriptors, the match in `Invocation` | `Track`, `Album`, `Artist` variants and descriptors; text from `crate::mods::spotify_link("track" / "album" / "artist")?` (SpotifyShareCommands) |
| `crates/ui/src/avatars/cosmetics.rs` | `paint_decoration`, the `else` when the user has no active decoration | `crate::mods::decor_paint(ui, user.id, avatar, size * model::DECORATION_TO_AVATAR)` before `return` (Decor) |
| `crates/client-core/src/lib.rs` | `pub mod` list | `pub mod mods_bridge;` |
| `crates/discord-api/src/lib.rs` | `mod` list | `pub mod mods;` |
| `apps/desktop/src/main.rs` | `mod` list | `mod mods_net;` |
| `apps/desktop/src/connection.rs` | right after `_spotify_task` is spawned | `let _mods_task=AbortTask(tokio::spawn(crate::mods_net::run(api.clone(),wake.clone())));` starts the worker per connection; dropped (aborted) with it |
| `crates/extensions/src/lib.rs` | `InterfaceTweak` enum and `InterfaceTweak::ALL` | One variant per mod |
| `extensions/sdk/src/interface_tweaks.rs` | `InterfaceTweak` enum | Same variants (snake_case on the wire) |
| `apps/desktop/src/updater.rs` | `let supported = false;` | Turns off the in-app updater so it can't replace the modded build |

Every mod is gated by its tweak: `crate::interface_tweaks::on(ctx, extensions::InterfaceTweak::X)`
(in `mods.rs` via the `tweak(ctx, X)` helper). Vencord Tweaks gets a row in `plugins/generate.py`
(`features += [...]`) with Vencord's description and "Needs the Serein Mods build."

## Adding a networked mod: the bridge

UI code never touches the network or the microphone directly. It asks
the worker and reads the answer on a later frame:

1. **`mods_bridge.rs`**: add a `Request` variant (what to do) and a `Response` variant (the
   result, usually `Result<T, String>` with a message the user can read). Put any new data type
   here too, since both sides see this crate.
2. **`discord-api/src/mods.rs`**: add the HTTP call. Discord routes go through
   `discord(api, Method, path, body)` (uses `request_limited`, so auth, rate limits and size caps
   come for free). Other hosts use `client()` (https only, timeouts) and `download(url)` for
   images. Validate anything from the response that ends up in a URL or path.
3. **`mods_net.rs`**: handle the request in `handle()` (each runs in its own tokio task) and
   finish with `reply_now(ctx, Response::...)`, which also wakes the UI. Long blocking work goes
   in `spawn_blocking`; images go through `decode(bytes, max)` to RGBA.
4. **`mods.rs`**: send with `mods_bridge::request(Request::...)`, keep the result in `Mods`, and
   handle the response in `apply()`, which `frame()` calls each frame. Periodic checks live in
   `frame()` with a timestamp in `Mods` and `ctx.request_repaint_after(...)`; poll only while
   the tweak is on, the gateway is connected and not in demo mode.

The queues drop their oldest entry past 256, so don't request every frame: remember what's in
flight (see `decor_inflight`, `spotify_polled`).

## Tips

- Find a spot by its UI text: grep `crates/ui/locales/en-US/main.ftl`, then grep the key in
  `crates/ui/src`.
- Serein already parses a lot it doesn't show (e.g. `ClientPlatforms`, `connected_at`); look for
  existing state before adding new tracking. For one-off UI hooks, prefer a function that takes
  what the call site already has.
- Text in `mods.rs` is plain English. Adding Fluent keys would mean editing all 15
  `locales/*/main.ftl` files, whose ends change in every release, so patches would conflict.
- Alerts go through `toasts.push(crate::design::Level::..., text)` in `frame()` / `apply()`.
- Repaint sparingly (`ctx.request_repaint_after`), as Serein is built to idle near 0% CPU.
- Files the mods keep go under `%LOCALAPPDATA%\Serein\serein-mods\`.
- When refreshing the patch, `git add -N` all four new files (`mods.rs`, `mods_bridge.rs`,
  `discord-api/src/mods.rs`, `mods_net.rs`) or they're left out of the diff.
