# Serein Mods

> **Archived.** These are the old working notes and tools from when this project was called Serein Mods. Pheme is no longer developed and has moved to Discord Phoenix with [Sunbird](https://sunbird.tools/); see the [main README](../README.md).

Vencord-style extras for Serein, kept on your PC and rebuilt automatically for each new
Serein release. Nothing here is uploaded or pushed anywhere.

```
G:\ai\DISCORD
├─ serein-mods\          this folder
│  ├─ Update Serein.cmd  double-click: build the newest Serein with your mods and install it
│  ├─ Update-Serein.ps1  the updater (run with -Force, -Restore, -NoInstall, -Tag, -Stable)
│  ├─ patches\           the mods, as changes to Serein's source (the installed version)
│  ├─ wip\               copy of the latest patch while working on new mods
│  ├─ plugins\           Vencord Tweaks and the single toggle plugins (Rust → Wasm)
│  ├─ tools\             build-serein.cmd, verify-serein.cmd, serein-profiles.toml
│  ├─ backups\           serein-official.exe (first install) and serein-previous.exe
│  └─ logs\              one build log per release
└─ serein-src\           Serein's source, managed by the updater
```

## Status

All eight mods are built, installed (release v1.0.0-nightly.20261205.116, 2026-12-06) and in `patches\`. Checked live: the Serein Mods window (Ctrl+Shift+F9) loads your devices, and Vencord Tweaks 1.4.0 sees every mod. Not yet tried live: sending a voice message, the Spotify player and controls, Decor, RelationshipNotifier alerts.

**Fix patches.** `0002-voice-endpoint-path.patch` fixes "Invalid Discord voice endpoint" when screen sharing or joining voice (upstream issue #1365, taken from PR #1361). The updater skips it automatically once a Serein release contains the same change; if a release fixes it differently, the updater stops and says to delete the patch. `0003-screen-share-jitter.patch` (upstream PR #1317) fixes choppy Windows screen share. `0004-live-stream-settings.patch` (upstream PR #1363) changes source and quality of a live stream on Windows, and `0005-stream-menu.patch` adds Discord's stream menu to the screen-share button (arrow beside it, or right-click): Stop Streaming, Change Stream, Stream Quality, Share Stream Audio (restarts the stream), Report Problem. `0006-call-options-menu.patch` makes the call's More options (⋯) menu like Discord's: Invite to Voice, Grid View, Show My Own Camera, Show Non-Video Participants (these reset when Serein restarts) and Voice & Video Settings. Upstream fixes: `0007-mic-stays-open.patch` (#1356, mic no longer reopens every 5 s), `0008-push-to-talk-alt-tab.patch` (#1324), `0009-voice-move-credentials.patch` (#1319, moved into another voice channel no longer hangs). `0010-watch-stutter.patch` (Serein Mods) smooths watching other people's streams: a lost packet near a big keyframe, a decoder hiccup or a small clock correction no longer throws frames away and freezes the picture until the next keyframe, and up to 24 decoded frames (was 8) wait to be shown, so 60 fps streams stop skipping. `0011-memory.patch` (Serein Mods) lowers memory use on Windows: the exe gets a manifest that turns on the segment heap, which hands freed memory back to Windows, and the GIF and image caches are capped at 64 MB each (were 96-128 MB). `0012-discord-look.patch` (Serein Mods) uses Discord's own colours, read from Discord's web app CSS (saved in `..\discord-ref`): Default is Discord Dark (Light in light mode), Ash and Onyx are Discord's Ash and Onyx themes (they were called Slate and Eclipse), the accent is blurple #5865f2, status colours, links, mentions and fallback avatar colours are Discord's, and the server rail is Discord's 72 px. A custom accent colour or extension theme still wins. `0013-call-pip-popout.patch` (Serein Mods) adds Discord's floating call preview: away from the call screen, a watched stream (or else someone's camera) floats over the app. Drag it and it snaps to the nearest corner, drag its inner corner to resize, click it or the call name to go back, and hover for Pop Out, mute and disconnect. Pop Out (also on the call bar beside fullscreen when a stream is enlarged) opens the video in its own window: double-click for fullscreen, close it to put the video back. Discord features from upstream pull requests (each checked for malicious code before adding; their docs and screenshots were dropped): `0014-stream-zoom.patch` (#1247, zoom and pan a watched stream), `0015-gif-hover-play.patch` (#1353, GIFs play on hover or when opened with Animate GIFs off), `0016-inline-link-videos.patch` (#1384, link-embed videos play in chat, fetched only through Discord's media proxy), `0017-stage-channels.patch` (#1364, Discord Stage channels; merged by hand with 0003's DM-stream cleanup). Discord features written for Serein Mods (not compiled yet): `0018-role-icons.patch` (role icon next to names in chat and the member list), `0019-streamer-mode.patch` (Streamer Mode in the Serein Mods window, Ctrl+Shift+F9: hides your username, notes and invite codes, mutes sounds and notifications, can turn on automatically when OBS/Streamlabs/XSplit runs; purple pill in the title bar), `0020-active-now.patch` (Active Now column on the Friends page). `0021-inbox.patch` (Discord Inbox button in the channel header: recent mentions with Jump and remove, and an Unreads tab). More upstream Discord-parity PRs, security-checked before adding (docs dropped): `0022-switcher-prefixes.patch` (#1370, Ctrl+K # ! @ filters; Stage channels count as voice), `0024-wider-emoji-picker.patch` (#1302; its demo-example change dropped), `0025-blurred-spoilers.patch` (#1381), `0026-remove-group-member.patch` (#1371), `0028-hide-server-list.patch` (#1354). `0027-voice-clicks.patch` (Serein Mods): one click joins a voice channel; clicking a LIVE streamer in the channel list watches them. Skipped because they were written for an older Serein and would need rewriting: #1011 friend nicknames (settings database clash), #1017 stream viewers (single-stream design), #1040 sharp emoji. `0029-status-emoji.patch` (Serein Mods): emoji in custom statuses, shown everywhere the status is and settable from the status editor. `0030-compile-fixes.patch`: build fixes for the patches above. Patches 0001-0030 were built and installed on 2026-12-07. `0031-call-bar-fit.patch`, `0032-spotify-player-layout.patch`, `0033-account-card-like-discord.patch` (Serein Mods UI fixes). From Serein's main branch (merged upstream, not yet released; security-checked): `0034-serde-json-security.patch` (serde_json 1.0.157, RUSTSEC-2026-0649/0650), `0035-embed-channel-links.patch` (#1341), `0036-copy-embed-links.patch` (#1328), `0037-search-arrow-keys.patch` (#1329), `0038-profile-message-focus.patch` (#1359), `0039-switcher-stable-order.patch` (#1372). Unmerged PRs: `0040-unbind-shortcuts.patch` (#1337), `0041-account-standing.patch` (#1009). `0042-merge-fixes.patch`: a test fix from merging. Skipped #1330 (leave-call shortcut): 29 clashes with the push-to-talk fix. `0043-test-fixes.patch`: updates Serein's own tests for the changes above. Patches 0001-0043 were built, passed 1215 unit tests and were installed on 2026-12-07. #1238 and #1151 were left out: they no longer apply to this release. `0044-account-card-discord-layout.patch` (Serein Mods): the account card is laid out like Discord's popout: 300 px wide, 80 px avatar, the custom status (or "What's on your mind?") in a thought bubble beside the avatar that opens the status editor, badges after the username, the start of your About Me, an "In voice" card with Join, and rows Edit Profile / status, then Switch Accounts / Copy User ID, with lines between rows. `0045-remember-screen-share-settings.patch` (Serein Mods): the screen-share picker remembers your last quality, frame rate, cursor and audio choices and the screen or window you shared, between calls and restarts (saved in serein-mods/screen-share.txt under Serein's local app data folder). More Discord parity (Serein Mods): `0046-group-seven-minutes.patch` (one person's messages group for 7 minutes, like Discord, instead of 5), `0047-discord-unread-divider.patch` (the new-messages line is red across with a red NEW tag at its right end; on a new day the date sits on the same line; day dividers follow the date-order setting), `0048-discord-hover-toolbar.patch` (32 px toolbar buttons; quick reactions, Add Reaction, Edit on your messages or Reply on others', Forward and Create Thread without holding Shift, More; Translate only with Shift), `0049-discord-message-menu.patch` (right-click menu in Discord's order with Discord-style rows: Add Reaction submenu with quick reactions and View More, Edit, Reply, Forward, Create Thread, then copy, pin, unread and link entries, then Delete and Report Message (opens Discord's support form and copies the message link), then Copy Message ID; unusable entries are hidden), `0050-developer-mode.patch` (Settings > General > Advanced > Developer Mode, off by default; while off, every Copy ID entry is hidden like in Discord; saved in serein-mods/developer-mode.txt), `0051-channel-hover-buttons.patch` (hovering or selecting a server channel shows Invite and Edit Channel icons; category headers get a + to create a channel in them, for people who may manage channels). Also `0052-category-menu-member-list.patch` (category right-click: Collapse/Expand Category and Collapse All Categories, no Copy Link or invite; member list 264 px wide with "Online — 5" headers), `0053-reaction-add-button.patch` (a + after a message's reactions while hovering it, opening the emoji picker), `0054-dm-list-like-discord.patch` (full-width "Find or start a conversation" bar and a full-width Friends row; an X on a hovered DM closes it), `0055-server-menus-like-discord.patch` (server right-click and dropdown: Mute/Unmute Server (no durations: Serein can only turn a server mute on or off), Hide/Show Muted Channels, Edit Per-server Profile; the dropdown also has Create Channel and Create Category), `0056-incoming-call-popup.patch` (a ringing call shows Discord's centred popup with the caller's avatar in a pulsing ring and round Decline / Answer buttons; joining a call already running in the open DM keeps the strip). `0057-hover-only-tools-test-fixes.patch`: the channel Invite/gear icons, the DM close X and the category + show only under the mouse; a test screen made taller. Patches 0001-0057 were tested (1213 of 1215 passed; the 2 failures were fixed in 0057, not re-run) and installed on 2026-12-07 17:25. Batch 3, installed 2026-12-07 22:00 with 0001-0077: 0060 Obsidian I theme (#1357), 0061 composer bypass flag (#1349), 0062 spaced emphasis (#1345), 0063 spaced bold + Escape removes staged files (#1252), 0064 camera fit + fullscreen (#1251), 0065 fold link previews (#1398), 0066 Friends control for plugin UIs (#1383), 0067 message menu rows stay put (#1394, merged into 0049), 0068 videos play silently without an audio device (issue #1391), 0069 Windows AV1 screen share (#1340, merged by hand with 0004), 0070 upstream's voice endpoint test, 0071 Discord shortcuts (Ctrl+P pins, Ctrl+Shift+I inbox, Ctrl+Shift+L member list, Shift+Esc mark server read, Ctrl+Shift+U upload, Ctrl+Shift+A voice channel, Ctrl+Enter answer), 0072 merge fixes, 0073 16 px chat text and names, 0074/0077 test updates, 0075 channel topic + notification bell (Reload only while disconnected), 0076 Modify File (rename + alt text) and full-window drop overlay. Skipped: NVENC #1190 (user's choice), issue #1230 (Discord allows one voice connection per account). Written after that install, not built yet: `0078-show-hidden-channels-tweak.patch` (ShowHiddenChannels switch for Vencord Tweaks 1.5.0) and `0079-phone-video-rotation.patch` (issue #1389: phone camera and screen-share video is turned the right way up, from Discord's native RTP extension 4, urn:3gpp:video-orientation).

## What the mods add

Features Serein's plugin system can't do on its own, added as new interface tweaks so
Vencord Tweaks switches them on and off like Serein's built-in ones:

| Feature | What it does |
|---|---|
| **PlatformIndicators** | Desktop, mobile, web and VR icons after names in the member list, the DM list and chat message headers, in the person's status colour. Hover an icon for its name. |
| **CallTimer** | The call panel reads "Voice Connected · 00:12:34" while you're in a call. |
| **RelationshipNotifier** | An alert when a friend removes you, or a server or group removes you (kick, ban, server deleted). Removals you make yourself stay quiet. Only while Serein is open. |
| **BetterSessions** | **Ctrl+Shift+F9** opens the Serein Mods window: your logged-in devices with exact last-used times and names you give them (log devices out in Discord's own Devices settings). Alerts you about new logins, checked every 10 minutes. Names and known devices are kept in `%LOCALAPPDATA%\Serein\serein-mods\sessions.txt`. |
| **SpotifyControls** | A player above the account panel for the Spotify account linked in Discord: cover, title, artist, seek bar, play/pause, previous/next, shuffle, repeat. The controls need Spotify Premium (Spotify's rule). |
| **SpotifyShareCommands** | `/track`, `/album` and `/artist` send the link to what's playing on that Spotify account. |
| **Decor** | Shows other people's Decor decorations (from decor.fieryflames.dev) when they have no Discord decoration. Still images only (the first frame). Setting your own Decor isn't supported. |
| **VoiceMessages** | A microphone button beside the attach button: click to record, click again to send, right-click to discard. Uses your default microphone and sends a real voice message (Ogg Opus). |

Streaming in 1080p/1440p/60fps needs no mod: Serein's quality picker already allows it
without Nitro.

UI code lives in `crates/ui/src/mods.rs`. Mods that need the network or the microphone ask an
app-side worker through a small request/response bridge (`crates/client-core/src/mods_bridge.rs`
→ `apps/desktop/src/mods_net.rs`, with the Discord, Spotify and Decor calls in
`crates/discord-api/src/mods.rs`). Serein's own files only get short hooks. Small hooks are
what keep Serein updates from breaking the mods.

## Updating Serein

The modded build turns off Serein's in-app updater, because an official update would replace
it and drop the mods. Instead, double-click **Update Serein.cmd** when you want the newest release:

1. It asks GitHub for the newest Serein release (nightlies included; add `-Stable` for full releases only).
2. It applies `patches\*.patch` to that release's source.
3. It builds Serein as the official Windows release (same data folder, so your login,
   settings and extensions stay as they are), but with faster build settings: thin LTO and 16
   codegen units instead of fat LTO and 1. That cuts update builds from close to an hour to a
   fraction of that, and the app is typically only a few percent slower. To build exactly like
   official releases, set `SEREIN_MODS_OFFICIAL_PROFILE=1` before running the updater.
   It also skips the 278 MB debug-info file (crash reports lose file and line numbers) and
   links with the lld linker that ships with Rust (set `SEREIN_MODS_MSVC_LINKER=1` to use
   MSVC's link.exe again). `-Quick` builds with the `modfast` profile from
   `tools\serein-profiles.toml` instead (no LTO, incremental): much faster to rebuild after a
   small patch, a few percent slower to run; meant for trying patches. Each build writes
   `target\cargo-timings\cargo-timing.html` showing what took how long.
4. It waits for Serein to close, keeps the old `serein.exe` in `backups\`, installs the new
   one and reopens Serein if it was open.

**If an update changes the code a patch hooks into**, the patch won't apply. The updater then
stops before building, installs nothing and says which patch needs updating. Your current
Serein keeps working. The same goes for a failed build: see `logs\build-<release>.log`.

To go back to the official Serein: `.\Update-Serein.ps1 -Restore`.

**Checking patches without installing:** `tools\verify-serein.cmd <serein-src> <vcvars64.bat>
[libclang folder]` runs `cargo check` on the app (compile errors in about a minute), then the
unit tests in the `modfast` profile, so re-running them after a small change recompiles
little. Set `SEREIN_MODS_TEST_CRATES` (e.g. `ui client-core`) to test only some crates.
A Windows Defender exclusion for `serein-src\target` usually speeds builds up further; that is
a security setting you add yourself (Windows Security > Virus & threat protection settings >
Exclusions).

## Vencord Tweaks

`plugins\packages\vencord-tweaks.serein-extension` has the Vencord features. Most are built
into every Serein; the mods above need this modded build. On an official Serein it simply
leaves those out instead of failing. The package is version 1.5.0 (24 features, 9 of them
mods), built 2026-12-07; 1.5.0 adds ShowHiddenChannels, which needs patch 0078 in the
installed Serein (built with the 1.100.1 toolchain, the one with the wasm32 target). Import it in
**Settings > Extensions** (or update the one you already have) and choose features with
**Choose Vencord plugins**.

To rebuild the plugins: `python plugins\generate.py`, then
`cargo build --release --target wasm32-unknown-unknown` in `plugins\` (inside a Visual Studio
build environment), then pack each one with `serein-src\extensions\pack.py`.

## Adding another mod

1. Make the change in `serein-src` (new code in `crates/ui/src/mods.rs`, as few hooks as possible
   elsewhere). If it needs the network, add a request and a response to `mods_bridge.rs` and
   handle it in `mods_net.rs` instead of calling the network from the UI. If it should be
   switchable, add an `InterfaceTweak` variant in both `crates/extensions/src/lib.rs` and
   `extensions/sdk/src/interface_tweaks.rs`.
2. Refresh the patch from `serein-src`:
   `git add -N crates/ui/src/mods.rs crates/client-core/src/mods_bridge.rs crates/discord-api/src/mods.rs apps/desktop/src/mods_net.rs`
   then `git diff HEAD --output=../serein-mods/patches/0001-serein-mods.patch`
   (`HEAD` includes changes a three-way apply staged; `--output` avoids PowerShell's `>`
   writing UTF-16, which `git apply` rejects.) Keep a copy in `backups\`.
3. Run `Update-Serein.ps1 -Force`.

## Requirements

Visual Studio 2022 C++ build tools, Rust (via rustup; the pinned version installs itself),
Git, and libclang + CMake + Ninja (currently from `C:\MinGW\bin`).

## aaa.exe (a copy to give to other people)

`G:/ai/DISCORD/aaa.exe` is Serein with every patch, built with the environment variable
`SEREIN_MODS_AAA=1` (patches 0080 and 0081 only act when it is set; normal builds are unchanged):

- its own data folder `%LOCALAPPDATA%/aaa` (Serein uses `%LOCALAPPDATA%/serein`), own mods
  folder `%LOCALAPPDATA%/aaa/serein-mods`, own saved login in Windows Credential Manager
  (`cz.viceverse.serein.aaa`), own single-instance lock and own start-with-Windows entry, so it
  never touches an installed Serein and every person starts clean;
- Vencord Tweaks 1.6.0 baked in: installed and switched on once per account on first sign-in
  (marker `%LOCALAPPDATA%/aaa/extensions/vencord-tweaks-baked.txt`); removing it keeps it removed.
  An installed copy with an older version (even one imported by hand) is updated in place,
  keeping its saved choices (patch 0082). The package is copied into
  `serein-src/extensions/plugins/packages/` by patch 0081; after rebuilding the plugin
  (`cargo +1.100.1 build --release --target wasm32-unknown-unknown -p vencord-tweaks`, then
  `serein-src/extensions/pack.py`), refresh that copy and the patch.
- Patch 0082 adds `Element::PluginCard` and the `plugin_cards` host marker: Vencord Tweaks shows
  each plugin as a card with a switch (Extensions-page style) on hosts that list the marker.
- Nothing personal is built in; Developer Mode and Streamer Mode start off.

To rebuild it: apply the patches (Update-Serein.ps1 -Force -NoInstall), then in PowerShell
set `$env:SEREIN_MODS_AAA='1'`, run `tools/build-serein.cmd <serein-src> <vcvars64.bat> C:/MinGW/bin`,
and copy `serein-src/target/release/serein.exe` to `aaa.exe`.
