# Patch notes

> **Pheme is no longer developed.** 1.2.14 is the last release: it moves you to Discord Phoenix with [Sunbird](https://sunbird.tools/) and then removes Pheme. See the [README](README.md).

Everything changed in this project, newest first. Patch numbers (0001, 0002, …) match the files
in `serein-mods/patches`, and "#1234" means a pull request or issue on upstream Serein.

---

## 2026-12-11

### 1.2.14 (Patches 0151–0152)
- **Moving to Sunbird (Patch 0151):** Pheme is no longer developed. At every launch it offers to switch to Discord Phoenix (Discord's own new native app) with Sunbird (https://sunbird.tools/), which adds plugins and themes to it. Nothing downloads until you click Switch now. It downloads the Discord Phoenix setup from the mirror sunbird.tools links to, and the Sunbird 0.8.1 launcher from Sunbird's GitHub release, and checks both against the exact sizes and SHA-256 checksums Sunbird publishes before running anything. It runs the Phoenix setup and waits for it to finish, then starts Sunbird, which installs itself and opens Discord, and Pheme closes. Both downloads are deleted afterwards. Later hides it until the next launch. Nothing of Pheme's is kept (Patch 0152 adds the program and the last traces): once Pheme has closed, a hidden helper deletes its data folders (settings, cache, avatars, logs), its saved logins in Windows Credential Manager, its Windows startup entry, pheme.exe itself with the update leftovers and webview data beside it, its clipboard temp files, and shortcuts to it on the desktop, Start menu and taskbar (yours and all users'). discord:// links go back to whatever opened them before. Every location comes from the PC it runs on, not fixed paths. You sign in again in the new app.

## 2026-12-10

### 1.2.13 (Patches 0149–0150)
- **Automatic updates switch (Patch 0150):** Settings > Updates > Automatic updates now works in Pheme. On (the default), new versions download by themselves. Off, Pheme still says when a new version is out, but only downloads it when you choose Download update, so you can stay on any version you went back to. Earlier builds forced the switch on. It is saved in its own setting, because the shared one had been saved as off by builds that ignored it.
- **Go back to an older version (Patch 0149):** Settings > Updates lists recent releases from GitHub under "Go back to an older version". Install asks first, then downloads that version and installs it when Pheme restarts. Going back one version uses a small reverse patch (each new release now publishes one); further back uses that release's full download. Every file is checked against its release's checksums, and everything downloaded is deleted afterwards, as with updates.
- **Staying on it (Patch 0149):** After going back, newer versions are not installed by themselves until you choose Return to latest. Versions before 1.2.13 don't know about this and update themselves back; the list says so.
- **Full-download updates fixed (Patch 0149):** When small patches can't be used, Pheme falls back to the full download, pheme-<version>.zip. The installer only accepted a zip containing aaa.exe, so this fallback always failed. It now accepts pheme.exe too.
- **Leftover downloads (Patch 0149):** A download dropped while another one was being thrown away is now deleted at once instead of waiting for the next launch.

### 1.2.12 (Patches 0143–0148)
- **From upstream Serein (nightly 2026-12-10), checked for anything malicious first:**
  - **Server tag info (Patch 0143, #1346):** Clicking a server tag next to someone's name shows that server's info, like Discord.
  - **serde 1.0.230 (Patch 0144, #1418):** Library update; its checksums match crates.io.
  - **Sticker button (Patch 0145, #1421):** A sticker button in the message box and a sticker icon in the picker.
  - **Middle-click scrolling (Patch 0146, #1325):** Middle-click autoscroll works in every list and settings page, with a switch in the reading settings (on by default on Windows).
  - **1 GiB uploads (Patch 0147, #1426):** Upload, playback and download limits go from 100 MiB to 1 GiB, uploads follow your Nitro tier, and interrupted downloads pick up where they stopped. Pheme's own drag-and-drop overlay now says 1 GB.
  - Merged by hand where they overlapped Pheme's changes: account standing, the emoji picker width setting and the drop overlay are all kept.
- **Video crash guard (Patch 0148):** Video frames and posters whose pixels are not laid out on a 4-byte boundary are copied instead of crashing the app. A test hit this by chance while checking the ports.

### 1.2.11 (Patch 0142)
- **No fake pickup sound on private calls (Patch 0142):** When you place a private call, your side connects while it is still ringing, and Pheme played the Call Joined sound right then, so it sounded like someone had answered. It now waits until the other person picks up. Joining a call someone is already in, and server voice channels, sound as before.

### 1.2.10 (Patches 0140–0141)
- **Fullscreen game capture (Patch 0141):** When you share a whole screen and a fullscreen program is in front on it, Pheme switches to Windows Desktop Duplication, which reads the screen directly. Some fullscreen games skip the part of Windows the normal capture reads from, so it saw few of their frames. Pheme switches back when you tab out or the game leaves fullscreen, and keeps the normal capture if Desktop Duplication can't start. The mouse cursor is drawn in when Show cursor is on.
- **Fullscreen game capture switch (Patch 0141):** New in the screen share options (Windows): when it's on, whole-screen shares always use Desktop Duplication. It applies during a live share too and is remembered with the other share settings.
- **Smoother screen sharing of fullscreen games (Patch 0140):** Frame timing and encoder polling are back to upstream Serein's settings. Patches 0124/0125 made Windows hold back frames that arrived slightly early and made Pheme check the encoder less often, which made fullscreen games choppy.
- **Screen sharing while gaming (Patch 0140):** While sharing, Pheme's frame copies run at high priority on the graphics card, reuse one buffer instead of making a new one every frame, and skip a frame instead of freezing when a copy runs late.

### 1.2.9 (Patches 0138–0139)
- **Large GIFs play (Patch 0138):** GIFs over 16 MB, longer than 600 frames, or slow to download or decode used to stay still pictures. The limits are now 64 MB, 6,000 frames, 90 seconds to download and 20 seconds to decode. One GIF may use 112 MB of memory (was 40 MB) and all playing chat GIFs 256 MB (was 64 MB), so large ones are also sharper and smoother. The memory is freed about 5 seconds after they stop playing.
- **`discord://` links are a setting (Patch 0139):** Settings > General > "Open Discord links in Pheme", off by default. Since 0126 Pheme took these links over at every launch without asking; this version undoes that. Turning the setting off gives links back to the app that had them. Links now also work while Pheme is already open.
- **Confirmations (Patch 0139):** Pheme asks before deleting an AutoMod rule or event, unbanning someone, using or removing a boost, and removing your banner. Delete on an event only shows if you can manage events.
- **Speaking colour (Patch 0139):** The saved colour loads correctly after a restart.
- **Themes (Patch 0139):** Switching from one custom theme straight to another updates every colour.
- **Watching two streams (Patch 0139):** Opening a second stream shows both side by side again (broken since 0127).
- **Updating from older versions (Patch 0139):** Saved data gets its missing tables and columns again at launch (skipped since 0132).
- **Smaller fixes (Patch 0139):** Small avatars stay smooth after a quick minimize. Sticker search ignores capitals in every language. Channels no longer go missing from `#` suggestions while permissions load. The 0135 font change is undone.
- Updated older tests that did not match intended changes in 0103–0132.

### 1.2.8 (Patches 0136–0137)
- **GIFs play again (Patch 0136):** The memory limits lowered in 0119 were smaller than one large GIF needs, so those GIFs stayed frozen. The shared limits now always fit the largest GIF, and the build fails if they are ever set too low again. GIF frames are still freed 5 seconds after they stop playing.
- **Hovering always plays a GIF (Patch 0136):** When too many GIFs are on screen to play at once, the one under the pointer starts right away and another one pauses. This works with Animate GIFs on or off.
- **Animations come back after minimizing (Patch 0136):** Animated pictures dropped by 0135 while the window was hidden are now marked to load again when shown.
- **No files left after an update (Patch 0137):** `.serein-update.lock` is deleted as soon as it is no longer needed. The `.serein-update-<number>` folder is also removed after a failed or interrupted update, unless it holds the only copy of the program. About 20 seconds after launch, Pheme also clears leftovers from older versions.
- Updated four old tests that still expected the 2-stream watch limit (now 16) and the emoji and sticker sizes from before 0127.

### Project tidy-up (no app change)
- The README now tells people to download `pheme-<version>.zip` and run `pheme.exe` instead of `aaa.exe`.
- `.gitignore` now uses the `pheme-src` / `pheme-mods` folder names, so old build logs, patch backups and the local state file are no longer tracked. The files stay on disk.

### 1.2.7 (Patches 0133–0135)
- **Sticker display fix (Patches 0133–0134):** Fixed `budget(key)` giving `anim:sticker-` / `embed:sticker-` the `256px` / `512 KB` avatar budget (`Budget::legacy(320) < ui::EMBED_EDGE`), which rejected 320x320 Discord stickers; raised `encoded_limit` for `embed:sticker-` to `MAX_ANIMATED_ENCODED`; and added a midpoint frame fallback in `render_lottie` when `in_point` (frame 0) is completely transparent.
- **Lower idle & font RAM usage (Patch 0135):** Immediately purged transient CPU image buffers (`sources`, `fits`, and idle animation frames) when hidden to tray or minimized, and avoided duplicating heavy fallback font faces (CJK/Noto/default) in `fonts::add_on_accent`.

### 1.2.6 (Patch 0132)
- **Windows `mimalloc` & runtime tuning (Patch 0132):** Enabled `mimalloc` global allocator on Windows to eliminate `HeapAlloc` lock contention across audio, video, JSON, and UI threads; scaled Tokio worker threads (`2..=4`) and capped `max_blocking_threads(24)`; suppressed hidden-to-tray background `request_repaint_after` wakes.
- **UI hot-loop & memory optimizations (Patch 0132):** Added `thread_local!` caches for `design::palette`, 0-arg Fluent i18n lookups, and hour-bucketed `UtcOffset`; cached compact clock column width and gated `time_width` layout on `server_tag.is_some()`; eliminated per-frame `Vec`/`InterfaceNode` clones in `show_frame` and `extension_bridge`; removed `icons.rs`'s permanent 1.7 MB `ColorImage` `OnceLock`; replaced `avatars.rs` `fits.clear()` cliff with oldest-pass eviction; cleared idle `slot.blurred` textures.
- **Audio, video, Gateway & store optimizations (Patch 0132):** Deferred `Playback::render_at` `Instant` math to `pull()` and moved 3.8 KB zero-fill to underrun only; skipped 200 Hz `Devices` cloning and redundant `unpark()` calls; switched `StreamAudio` to `VecDeque`, fast-pathed `wanted == 960` stream audio, removed redundant `SoftClip`, preserved `Jitter` capacity, and skipped `DeepFilterNet` dead writes on the lowest `FILTERED` bins; short-circuited `Picture::to_rgba` at `0°` rotation and moved `Picture::scaled` to `rayon::scope`; gated `LocalStore` legacy `pragma_table_info` checks behind `version < NATIVE_SCHEMA`; pre-sized Gateway zlib output and replaced `READY` O(R×F) friend scan with a `HashSet`.

### 1.2.5 (Patch 0131)
- **Window drag on launch/update restart fix (Patch 0131):** Allowed `ViewportCommand::StartDrag` on Windows without requiring `window.has_focus()` (which is only needed on X11), so dragging the title bar works immediately after launch or update restart without clicking another window first.

## 2026-12-09

### 1.2.4 (Patch 0130)
- **Compact in-app changelog (Patch 0130):** The Updates page now shows only the newest 3 versions by default, with a toggle button to view the full changelog history.
- **Lower fullscreen CPU usage (Patch 0130):** Routes `steady_refresh_rate` repaints through `paint_only_requester` instead of full UI layout/tessellation passes, disables desktop transparency and blur while fullscreen to allow Windows direct scanout, and skips hidden `paint_backdrop` passes in fullscreen.
- **Smoother window motion on captured screens (Patch 0130):** Widened WGC `on_frame_arrived` early-arrival tolerance to `interval / 4` when `MinimumUpdateIntervalSettings` is active so paced frames at 15–60 FPS are not dropped to half frame rate.

### 1.2.3 (Patch 0129)
- **Voice message input/output device fix (Patch 0129):** Wired Voice & Video's selected `voice_input` and `voice_output` devices into voice message recording (`mods_net.rs`) and audio playback (`audio/streaming.rs`) instead of always opening the OS default device.

### 1.2.2 (Patch 0128)
- **Stream viewer bubbles (Patch 0128):** Decoded `viewer_ids` from `STREAM_CREATE`/`STREAM_UPDATE`/`STREAM_DELETE` in `discord-protocol`/`discord-gateway`/`client-core` and rendered Discord-style overlapping viewer avatar bubbles with a hover name list next to each `LIVE` stream badge.

### 1.2.1 (Patch 0127)
- **Emoji & sticker resource optimizations (Patch 0127):** Enabled `paint_only` animation fast path for `custom_emoji` and `share_image` stickers; reused the resident Twemoji atlas cell on emoji/reaction hover instead of per-hover `resvg` SVG rasterization; switched static custom emojis to `.webp?size=48`; capped sticker decode edge at `320px`; replaced `.to_lowercase()` allocations in `stickers::matches` with zero-alloc ASCII matching; and removed per-frame `String`/layout allocations in `reactions::estimated_height` and `widget_info`.
- **Multi-stream watching (Patch 0127):** Raised `MAX_WATCHED_STREAMS` from `2` to `16` and generalized `transport.rs` and `apps/desktop/src/voice.rs` stream-audio channels so users are not capped at 2 simultaneous streams.

### 1.2.0 (Patch 0126)
- **Encrypted saved logins (Patch 0126):** Wrapped Windows Credential Manager tokens in per-user DPAPI + app entropy (`CryptProtectData` / `CryptUnprotectData`) and disabled plaintext login fallback on Windows.
- **New features (Patch 0126):** Added **Server Settings > Bans** (view/filter/unban), **AutoMod** (list/toggle/create/delete keyword rules), **Server Boosts** (tier/count/apply/remove), **Scheduled Events** (upcoming events + Interested/Uninterested RSVP + delete in Pheme Mods), **Profile Theme** two-color Nitro gradient & banner removal, and `discord://` URL protocol registration + deep-link navigation.
- **Obscure bug & interaction fixes (Patch 0126):** Fixed `GUILD_MEMBER_UPDATE` dropping role updates when `timeout_until` is absent; cleared `Calls::followed` on join/leave/abandon/takeover/reset; fixed BetterDiscord CSS `@import "..."`, `@media` blocks, `data:` URLs, and descendant selectors; allowed modifier/F-key `ToggleMute`/`ToggleDeafen`/`PTT`/`PTM` chords while typing; excluded hidden channels from `admit_call` in `CHANNEL_CREATE`/`UPDATE`/`GUILD_CREATE`; preserved guild `name`/`icon`/`banner` on `GUILD_CREATE` refresh; filtered `#` channel autocomplete by `can_view` and included voice/stage channels; reserved `:emoji:` autocomplete slots for standard Unicode emojis.

### 1.1.9 (Patch 0125)
- **Voice channel drag/move confirmation fix (Patch 0125):** Updated `connection.rs` to track `voice::Event::Moved` and update `voice_request` to the destination channel, fixing `"Call confirmation expired; no action was sent"` (`queue_confirmation` / `ring_action`) when dragged into any voice channel.
- **Screenshare capture rate cap (Patch 0125):** Tightened Windows Graphics Capture's `MinimumUpdateIntervalSettings` to `1 / (fps + 2)` seconds so capture only requests at most ~2 fps above the selected share FPS.

### 1.1.8 (Patches 0123–0124)
- **Moved hidden/no-permission voice channel fix (Patch 0123):** `remove_channels` in `client-core` now preserves the active voice call when `self.placed_in(id)` is true, preventing `Event::Unavailable` for a moved-into hidden/locked channel from wiping `voice.active` and disconnecting the call.
- **Screenshare DWM & encoder CPU fix (Patch 0124):** Scaled Windows Graphics Capture's `MinimumUpdateIntervalSettings` to `~90%` of the target share FPS instead of `1 ms` (preventing DWM from delivering capture frames at full monitor refresh rate), and added adaptive `1→2→4 ms` backoff to Media Foundation `GetEvent` polling.

### 1.1.7 (Patches 0121–0122)
- **Cleaner Updates page (Patch 0121):** Removed the duplicate **Update log** section in Pheme builds, keeping only the in-app **Changelog**.
- **Smooth window dragging & DWM performance fix (Patch 0122):** Restored primary-GPU selection on `Automatic` (eliminating cross-adapter iGPU→dGPU DWM copies) and switched `wgpu` surface presentation from synchronous 1-frame `Fifo` to `AutoVsync` with 2-frame latency.

### 1.1.6 (Patch 0120)
- **BetterDiscord / ClearVision `.theme.css` import fix (Patch 0120):** Fixed `:is(.theme-dark, .theme-light .theme-dark)` selector classification, added ClearVision & BetterDiscord CSS variable mappings (`--normal-text`, `--muted-text`, `--background-shading`, `--card-shading`, `--success-color`, `--danger-color`, etc.) with RGBA surface compositing, and automatically fetches `@import` CSS sheets and `--background-image` wallpapers when importing a theme.

### 1.1.5 (Patch 0119)
- **RAM, CPU & binary optimizations (Patch 0119):** Trimmed avatar/media/viewer/decode-channel budgets (`RESULT_BYTES` 128→32 MiB, `SOURCE_BYTES` 48→16 MiB, `VIEWER_BYTES` 128→48 MiB, `INLINE_*`/`TEXTURE_*`/`ANIMATION_*` 64→24 MiB), halved `resident::Windows` (`16→8 MiB`), replaced `HashMap<String, _>` in `shortcode_emoji` with `Cow<'static, str>`, cached `compact_header` baseline metrics, fast-pathed ASCII `emoji::presentation`, and deduplicated the bundled `serein.png` logo.
- **Composer `@mention` alignment fix (Patch 0119):** Text pills (`@user`, `#channel`, `@role`) now use `TextStyle::Body` with `extra_letter_spacing` instead of `emoji::inline_format`, keeping `@mentions` cleanly on the typing baseline.
- **`Krisp (Experimental)` noise suppression (Patch 0119):** Added an opt-in **Krisp (Experimental)** mode in Voice & Video settings featuring a 75 Hz Butterworth high-pass filter, asymmetric ERB gain smoothing + per-band gain floor, `28 dB` default cap, and soft-knee capture limiting.
- **Legacy updater compatibility (Patch 0119):** Release pipeline now ships both `pheme-<ver>.zip` (`pheme.exe`) and `aaa-<tag>-Windows-X64.zip` (`aaa.exe`) + `.patch` files so older `aaa.exe` installs auto-update cleanly.

### 1.1.4 (Patches 0116–0117)
- **Improved Direct Message icon (Patch 0116):** Switched both the server-rail DM tile and compact header DM button to the isolated transparent Pheme glitch speech bubble (`pheme-dm.png`) with animated hover, click/press, and active-DM glow.
- **Faster DMs, screenshares & codebase polish (Patch 0116):** Stopped invalidating `ChannelCache` on DM selection, cached the Friends `Pending` tab, cut initial screenshare audio-wait from `200ms` to `50ms`, flushed RTCP PLI immediately on `op: 12`, removed per-frame `egui::Style` clones, and moved `Recording::finish()` into `spawn_blocking`.
- **Spotify 401 auto-retry & GIF polish (Patch 0117):** Refreshes expired Spotify tokens once on `401` before showing an error, and hides redundant `Open link…` text under inline GIFs.
- **Hidden channel `__hidden__` & offline role colors (Patch 0117):** Treats `__hidden__` / `___hidden___` placeholders like empty obfuscated names so known names stay preserved, and keeps role colors visible on offline member rows.
- **Non-fullscreen Watch Stream & smooth PiP (Patch 0117):** Clicking **Watch Stream** opens the stream in the call grid without fullscreening, and releasing the floating PiP glides smoothly to the nearest corner.
- **Speaking glow, lit mute/deafen & CSS themes (Patch 0117):** Bottom-left profile lights up when speaking, mute/deafen buttons glow when active, added a persisted **Speaking glow color** picker in Settings → Appearance and Voice & Video, and added BetterDiscord/Vencord `.theme.css` / `.css` theme importing.
- **Overlay-friendly GPU & Pheme packaging (Patch 0117):** Uses DirectComposition (`DxgiFromVisual`) and `prefer_integrated` on Windows to avoid NVIDIA/Medal game-overlay detection, swapped remaining `Serein` strings to `Pheme`, and ships as `pheme.exe` / `pheme-<version>.zip`.

### 1.1.3 (Patch 0115)
- **Custom 4-state glitch tray icons (Patch 0115):** Switched the Windows tray icon to the isolated Concept-1 glitch speech bubble across all 4 states: Idle/Unmuted, Speaking (bright green glow), Muted (crimson slashed-mic badge), and Deafened (crimson slashed-headphones badge).

### 1.1.2 (Patches 0109–0114)
- **Pheme tray icon (Patch 0114):** Windows tray icon now uses the new Pheme logo when idle/unmuted, lights up with a green speaking ring when talking, and keeps the red mute/deafen icons.
- **Double-click `+` to upload (Patch 0109, #1415):** Double-clicking the composer `+` button opens the file picker directly.
- **Faster Windows process detection (Patch 0110, #1417):** Enumerates Windows processes natively without spawning `tasklist.exe`.
- **Server banner header contrast (Patch 0111, #1419):** Uses light server-name text and consistent shadows when a server banner is enabled.
- **System taskbar theme tray icon (Patch 0112, #1403):** Tray icon now follows the system taskbar light/dark theme.

### 1.1.1 (Patches 0107–0108)
- **Ignore legacy date tags on 1.x.x (Patch 0107):** `select_release` now ignores legacy `1.YYYYMMDD.N` releases when running a `1.x.x` build so `v1.1.0+` never tries to downgrade to `v1.20261209.6`.
- **Exact semibold banner measurement (Patch 0108):** Measures the Reconnect to Last VC banner label and button using the actual `design::semibold` font so text is centered accurately without clipping.

### Pheme 1.1.0 (Patches 0100–0105)
- **Rebranded to Pheme (Patches 0103, 0105):** Updated the window title, tray menu/tooltip, Settings version label, Updates page, Direct Messages button, and custom glitch chat-bubble logo (Patch 0100).
- **Top Reconnect to Last VC banner (Patches 0102, 0104):** Centered full-width top notice bar under the title bar after a crash or restart.
- **In-app changelog (Patch 0101):** Added a collapsible **Changelog** section directly on the Updates settings page so past releases, fixes, and patches remain readable even when already up to date.

### 1.0.5 (Patches 0096–0099)
- **Ignore key repeat on Mute/Deafen toggles (Patch 0099):** Prevents holding a Toggle Mute or Toggle Deafen keybind past the OS key-repeat delay from firing mute and unmute back-to-back.
- **Edit Tags in forum post menus (Patch 0098, #1411):** Adds an **Edit Tags** submenu to forum post context menus so moderators/authors can toggle forum post tags directly.
- **FakeIP DNS support for extension downloads (Patch 0097, #1369):** Allows extension downloads when DNS resolves to `198.18.0.0/15` (used by FakeIP DNS proxies like sing-box / Mihomo) while still blocking all private/loopback/link-local addresses.
- **Keyboard text-field context menu (Patch 0096, #1392):** Pressing the Menu key or Shift+F10 opens the text field context menu, and Escape closes it without dismissing an open forum draft.

### 1.0.4 (Patch 0095)
- **Cleaner updater cleanup:** `.serein-update.lock` is now removed once the updater finishes cleaning up its staging directory (only when no other updater instance holds the lock).

### 1.0.3 (Patches 0091–0094)
- **Reconnect to last voice channel (Patch 0091):** Your last active channel is stored as a `last_voice` line inside your existing per-account `sessions-<id>.txt` file (no new file created) and cleared automatically when you disconnect normally.
- **Keep visible GIF stills on screen (Patch 0092, #1409):** When the 128 MiB inline animation frame pool fills up, evicted GIFs drop only their animation frames and keep their still image instead of flashing black placeholders.
- **Live Nitro profile updates (Patch 0093):** `USER_UPDATE` now invalidates `profile_cache` and refreshes any open profile card immediately instead of waiting for the 15-minute cache TTL.
- **Krisp (DeepFilterNet) label (Patch 0094):** Labeled `DeepFilterNet` as `Krisp (DeepFilterNet)` in Voice & Video settings (Discord's proprietary `discord_krisp.node` is unavailable in third-party clients, and Serein already ships local DeepFilterNet 3 neural noise suppression).

### 1.0.2 (Patches 0089–0090)
- Delivered hidden-channel names/hover info, hidden-voice-channel move fixes + join-confirmation logging (`0089`), Voice Connected details (`0089`), Visual Studio `(x86)` build-script support, and in-call DAVE stall recovery (`0090`).

### A stalled call-encryption change no longer drops the call (Patch 0090)
- Your log: at 23:09 the call's end-to-end encryption (DAVE) waited 30 seconds for Discord to
  finish a member change, gave up, and rejoined; audio was back 68 seconds after that, so about
  1½–2 minutes of silence.
- **Fix:** the first time this happens in a call, aaa now recovers inside the call instead of
  rejoining, the same way it already handles a broken encryption message: it tells Discord
  (opcode 31), resets its encryption state and offers new keys, then waits another 30 seconds.
  Only if that also stalls does it rejoin, as before. Each recovery counts toward the existing
  limit of 3 encryption resets per call.
- **Unverified:** what Discord's voice server does with that message when no change is in
  progress (aaa sends transition 0 then). If it refuses it, the call rejoins as it did before.
- Covers voice calls; Go Live streams keep their old handling.
- Tests: a new check that the in-call recovery runs once, only while the connection is up, and
  never past the reset limit. Not built or run yet.

## 2026-12-08

### Being dragged into a voice channel you can't see, second fix (Patch 0089)
- Release 4 still failed: your log showed the move followed, the new voice server arrived and
  media connected, but Discord's join was never confirmed within 30 seconds.
- **Fix:** the gateway now remembers the channel Discord moved your session into. While you're
  in it, messages that report that channel unavailable (which a channel you can't see can look
  like) no longer cancel the call. If you really leave or are disconnected, Discord's own voice
  state still ends it.
- **Logging:** the diagnostic log now records exactly why a voice confirmation is refused, and
  every time the gateway clears a call (channel unavailable, your voice state moving elsewhere,
  or a takeover). If a drag into a hidden channel still fails, the log names the cause.
- Tests: 73 gateway tests pass, including a new check that a moved call survives its channel
  reading unavailable.

### Hidden channels show their names and info; Voice Connected shows connection info (Patch 0089)
- **Names:** a hidden channel shows its real name whenever Discord sends one. When Discord
  leaves the name out, it keeps the name it was last known by, from your saved session or from
  before it turned hidden. Only a channel never seen with a name shows "hidden-channel".
  - Fixes a release 4 bug: a channel you could see that turned hidden without a name was
    renamed "hidden-channel", wiping its real name.
- **Info on hover:** hovering a locked channel shows its name (or "Name not shared by
  Discord"), its type, its topic, and which roles can see it ("Everyone", or the
  administrator roles and roles its permission rules let in).
- **Still locked:** a hidden channel keeps its real permission rules now (so the hover card can
  show who can see it), plus a rule on your own account that denies viewing and joining. A rule
  on your own account outranks every role rule, so it can never be opened or joined.
- **Voice Connected:** clicking it shows Discord's Connection Info:
  - the ping graph, average ping and last ping, as before;
  - **outbound packet loss rate**, read from Discord's own reports on your voice packets (Serein
    received them before, but only used them for video);
  - **server**, the voice server's name;
  - **encryption**: the transport encryption (XChaCha20-Poly1305) and whether end-to-end
    encryption (Discord's DAVE) is on, with the voice privacy code.

### Fixed: hidden channels, and being moved into one (Patch 0088)
- **What was wrong:** Discord sends channels you can't see with a "hidden" flag, and often no
  real name. Serein treated every flagged channel as gone, which caused two problems:
  - **Hidden channels never showed**, even with ShowHiddenChannels on, because they were
    dropped before reaching the list.
  - **Being dragged into a voice channel you can't see failed after 30 seconds.** Discord's
    update about that channel arrived flagged, Serein dropped the channel from the call, and
    the call's setup could never finish. Your diagnostic log showed exactly this: "media
    started", then "Discord did not answer the voice join within 30 seconds".
- **Now:** hidden server channels are listed with a lock, under their name if Discord sends
  one, otherwise "hidden-channel". They can be seen but not opened or joined: each gets a
  "nobody may view or join" permission rule, so the lock and the "can't join" checks work as
  for any locked channel.
  - Being moved into one keeps you connected; being connected is what gives you access.
  - Hidden threads and private conversations stay out, as before.
- **Limit:** Discord no longer reveals the real names of most hidden channels to anyone but
  owners and admins (Vencord's ShowHiddenChannels hit the same change), so most will show as
  "hidden-channel".
- Tests: 119 protocol, 253 core and 73 gateway tests pass. The three tests that assumed
  "hidden means gone" now check the new behaviour, including that hidden channels are locked.

### Release 2: aaa 1.20261208.2
- Published with the first patch: 7.1 MB from release 1, instead of the 62.8 MB zip.
- Checked from the public download: release 1's aaa.exe plus the patch rebuilds release 2
  byte for byte, matching its checksum.

### Patching across several versions (Patch 0087)
- **Skipped versions:** if aaa.exe is several versions behind, it now downloads each patch in
  turn (v1→v2→v3…) and applies them in order. Every patch, and every in-between aaa.exe,
  must match its own release's checksum.
- **When it falls back to the zip:** if any link in the chain is missing, if the patches
  together would be as big as the zip, or if it's more than 24 versions behind.
- **Which versions qualify:** this works for any version from release 1 on. Older copies take
  the zip once.
- **Progress bar:** it counts across all the patches.
- **Tests now run:** the update-choice checks (newest release, own repository only, patch
  chains) had sat in a part that only ran in Serein's demo mode, so they never ran in tests.
  They now have a real test.

### Fixed: a server you leave sometimes stayed on screen (Patch 0086)
- **What was wrong:** when Discord said you were no longer in a server, Serein only marked its
  channels unavailable. The server itself was removed only when the app's own leave request
  got a clean answer back. So the server stayed in the list, and its channel stayed open, when:
  - you left on another device;
  - you were kicked or banned, or the server was deleted;
  - the leave request's answer was slow, unclear or lost.
  Rejoining that server later also didn't bring it back until a restart.
- **Now:** as soon as Discord reports you're out of a server, it leaves the server list, its
  channels close, and an open channel of it goes to Home.
  - A temporary Discord outage is told apart and doesn't remove anything.
  - Rejoining shows the server again straight away.
  - RelationshipNotifier now also notices kicks and leaves from other devices, because the
    server list really changes.

### First public release: aaa 1.20261208.1
- Published at https://github.com/alttanr/aaa/releases/tag/v1.20261208.1 (62.8 MB zip). The
  public download was checked against its checksum.
- This is the version to hand out by hand once. Every later version reaches it on its own.

### Smaller updates: patches instead of the whole file (Patch 0085)
- **What changes:** each new release also carries a small patch from the release before it.
  aaa.exe running that previous version downloads only the patch, not the 62.8 MB zip. It then
  rebuilds the new aaa.exe from itself and checks it against the release's checksum before
  swapping.
- **Size:** a patch covering a full day of changes (yesterday's build to release 1) came out at
  9.1 MB. Smaller changes give smaller patches.
- **Fallback:** if aaa.exe isn't exactly the previous release (you skipped a version, or the
  file was changed), or anything about the patch is off, it quietly downloads the full zip
  instead. A wrong patch can never be installed.
- **How patches are made:** `serein-mods/tools/aaa-delta` makes and checks them using zstd's
  patch mode, the same zstd release Serein already uses, so nothing new came from outside.
  `publish-aaa.ps1` keeps every release's aaa.exe in `G:\ai\DISCORD\aaa-releases` and makes
  the patch when it publishes.
- **Publishing fixes found during release 1:**
  - The upload branch now carries the release workflow, because GitHub runs a pushed
    branch's own workflow files.
  - The workflow now signs in to git the same way GitHub's own checkout does.
  - The workflow is always uploaded with Unix line endings.
  - If aaa.exe is running, the new build is saved as `aaa-new.exe` instead of failing.

### aaa.exe updates itself (Patch 0084)
- **How it works:**
  - aaa.exe checks this repository's GitHub releases when it starts and then every 6 hours.
    It doesn't check at any other time, unless you click **Check for updates** in
    Settings > Updates.
  - A newer version downloads quietly in the background and is checked against the release's
    SHA-256 checksum.
  - The new aaa.exe replaces the old one **when aaa closes**, so a call is never cut off. To
    install straight away, click **Restart to update**.
  - If aaa crashes or Windows shuts down first, nothing is replaced; it tries again next time.
  - If the swap fails, the old aaa.exe is put back.
  - It works wherever aaa.exe is and whatever it's called; only that one file is replaced.
- **Safety:** only github.com addresses are trusted, the file must come from this
  repository's own release, and the zip may contain aaa.exe and nothing else.
- **Versions** are numbered `1.YYYYMMDD.N` and shown in Settings > Updates.
- **Serein never updates itself.** Non-aaa builds don't even check upstream Serein for updates
  any more; new Serein versions only come in as patches, ported by hand.
- **Updates page:** in aaa it says "aaa <version>", and the Nightly/Production choice is gone,
  since aaa has a single release channel.
- **Publishing:**
  - `serein-mods/tools/publish-aaa.ps1` picks the next version, builds, zips (about 40-50 MB)
    with SHA256SUMS.txt, and pushes them to a temporary `aaa-release-upload` branch.
  - The new "Publish aaa release" workflow (`.github/workflows/publish-aaa.yml`) checks the
    upload, creates the release and deletes the branch. It uses only git and the GitHub CLI
    that come with the runner, no third-party actions.
  - Size limits: the zip stays under GitHub's 100 MB push limit (the script stops if it ever
    wouldn't), and release files may be up to 2 GiB. aaa.exe itself is never committed.

### Upstream Serein (up to nightly 2026-12-08)
Checked all 25 upstream changes since our base (nightly 2026-12-05). (Patch 0083.)
- **Already in:** Stage channels (#1364), inline link-embed videos (#1384), blurred spoiler
  previews (#1381), hide-server-list setting and shortcut (#1354), GIF on hover (#1353),
  search with arrow keys (#1329), copy links from embeds (#1328), switcher order fix (#1372),
  group DM remove-member (#1371), channel links in embeds (#1341), profile message focus
  (#1359), and the earlier ports of #1349, #1356, #1357, #1361, #1363 and #1383.
- **Ported now:**
  - **Calls survive a voice-server change during a move.** Upstream's final version of #1319
    replaces our early copy (0009). When an admin moves you and Discord names the new voice
    server before reporting the move, Serein now waits up to 2 seconds for the move instead
    of ending the call, and only replays a server meant for the channel you're moving to.
  - A test now checks that the voice address keeps its path through connect and reconnect
    (#1361).
  - The theme catalog points at upstream's newer commit and lists the Obsidian I theme.
  - Security update for the fuzz test lockfile (serde_json 1.0.157, RUSTSEC-2026-0649/0650).
    The app was already on that version.
  - A gateway test fix, and upstream's notes in `docs/`.
- **Skipped:** Intel Mac and Windows ARM release jobs, and the niri tray (Linux).
- Checked for anything malicious: all of it is upstream's own code, and the catalog only links
  to github.com/ViceVerse-cz/Serein.
- One upstream voice test failed now and then because it reused a call that was still closing
  its audio devices. It now uses a fresh one, as upstream did later. Tests: 27 app voice,
  73 gateway and 168 voice-engine tests pass.

### Added
- **Vencord plugins have their own page, like Extensions.** (Patch 0082, Vencord Tweaks 1.6.0.)
  Opening Vencord Tweaks' settings (the gear on its card) now shows every Vencord plugin as its
  own card, in a wide window, instead of a long checkbox list behind four tabs.
  - Each card has the plugin's name, Vencord's short description and an on/off switch. The
    switch takes effect straight away; there's no Save button to press.
  - Cards are split into **Enabled** and **Disabled**, with a count, and there's a search box.
  - Click a card to read Vencord's description and what it does on Serein.
  - Plugins that only work on the Serein Mods build are marked.
  - "Turn all on", "Turn all off" and the forum layout and sort options are still there.
  - On plain Serein, Vencord Tweaks still shows the old checkbox list, because plain Serein
    can't draw the cards.
- **aaa.exe updates an older Vencord Tweaks.** If the installed copy is older than the one
  built in, aaa.exe replaces it on startup and keeps your choices. This includes a copy you
  imported yourself.

### Fixed
- A test that lists every interface tweak hadn't been updated for the mod tweaks, so it
  failed. It's now complete. The Vencord Tweaks package check was also brought up to date.

### Changed
- **Clicking a streamer's name opens their profile again.** In the voice channel list, clicking
  the name of someone who is screen sharing now opens their profile, with the message box. Only
  the red **LIVE** pill opens their stream. (Earlier, the whole row opened the stream.)
- **Dragging people between voice channels feels like Discord.**
  - You can drop someone anywhere on a voice channel's block: its name, or the people listed
    under it. The block lights up green while you hover it, or red if you can't join it.
  - The person you're dragging follows the pointer as a small chip, and their row fades.
  - The channel list scrolls when you drag near its top or bottom.
  - Works for moving yourself, or other people if you have Move Members.
- **Hidden channels are always shown.** Channels you can't open are listed with a lock, like
  Vencord's ShowHiddenChannels. You still can't read them. The "Show hidden channels" setting is
  gone because it's always on.
- **Calls survive short network drops.** If the voice connection drops, Serein now keeps trying to
  reconnect for about 12 seconds (six tries, waiting longer each time) instead of ending the call
  after one failed try. It also allows four reconnects in a row instead of two.
- **Better screen-share audio.** Shared system audio is now sent at 192 kb/s stereo (was 128) with
  the highest-quality encoder settings, the same ones the microphone already used.
- **aaa.exe is 9% smaller: 109.8 MB, down from 120.6 MB.** It's now built with Serein's official
  release settings (full link-time optimisation). Nothing is removed and it runs at least as fast.
  The catch is that this build takes about 51 minutes instead of about 15, because the last step
  can only use one CPU core. About 39 MB of the file is built-in fonts, emoji and the noise-filter
  model, which it needs.

### Checked, no change needed
- **Microphone audio already matches Discord.** It has the same input profiles (Voice Isolation,
  Studio, Custom), echo cancellation, noise suppression and automatic gain on by default, your
  channel's bitrate, and maximum encoder quality. The one difference that can't be closed is
  Krisp, Discord's licensed noise filter; Serein uses DeepFilterNet/RNNoise instead.
- **Stream video bitrates are already higher than Discord's** (up to 16 Mb/s for 1080p 60 fps), with
  automatic back-off on slow connections, so the limits weren't raised.

### Project
- **Switched from the installed Serein to aaa.exe for daily use.** Copied the whole Serein data
  folder (`%LOCALAPPDATA%\Serein`: settings, message cache, avatars, extensions, mod settings,
  device file) into aaa's folder (`%LOCALAPPDATA%\aaa`). The sign-in isn't copied, because Windows
  Credential Manager stores it under Serein's name, so aaa needs one sign-in. Vencord Tweaks
  installs itself on that first sign-in. Serein and its data are left as they were, as a
  fallback, and so is its start-with-Windows entry. aaa's old test folder was renamed
  `aaa-before-port-<date>`.
- The personal Serein build that was started was cancelled, since aaa.exe already has every change.
- Everything now lives in the private GitHub repository `alttanr/aaa`.
- Added a `.gitignore`, and stopped tracking build output, logs, backups and old working copies.
  The files are still on disk; the early commits still contain them in their history.
- Added this changelog and a plain-language README.
- Tests: 664 interface tests and 168 voice-engine tests pass.

---

## 2026-12-07 (night): aaa.exe for other people

### Added
- **aaa.exe**: a single-file build meant for sharing. (Patches 0080, 0081.)
  - It uses its own data folder, saved login, "only one copy running" lock and start-with-Windows
    entry, so it never mixes with an installed Serein, and everyone starts fresh.
  - Vencord Tweaks is built in: installed and switched on once per account at first sign-in.
  - Nothing personal is built in.
- **Phone video is the right way up.** Phone cameras and phone screen shares used to show
  sideways; Serein now reads the rotation phones send with their video. (0079, upstream issue
  #1389.)
- **ShowHiddenChannels switch for Vencord Tweaks** (extension version 1.5.0). (0078.) Superseded
  on 2026-12-08: hidden channels are now always shown.

### Build tools
- Faster build options: a "quick" build profile for trying changes (`Update-Serein.ps1 -Quick`), a
  test script (`tools/verify-serein.cmd`), no debug-info file in normal builds, and a timing report
  for each build.
- The faster lld linker was tried and switched off: it wrote programs to the wrong file.

### Checked upstream
- Nothing new to take: every relevant upstream fix was already included.
- Security advisories checked. serde_json is on the fixed 1.0.157. The curve25519-dalek and
  wasmtime advisories don't affect this build.

---

## 2026-12-07 (evening): batch 3 (0060–0077)

### Added
- Obsidian I theme (#1357).
- "Fold link previews" settings in Settings > Chat: hide link previews, linked media or uploads
  until you click them (#1398).
- Friends button for plugin interfaces (#1383).
- **AV1 screen sharing** on Windows when the graphics card supports it, falling back to H.264
  (#1340, merged by hand with the live-quality change).
- **New shortcuts:**
  - Ctrl+P pinned messages, Ctrl+Shift+I inbox, Ctrl+Shift+L member list;
  - Shift+Esc mark server read, Ctrl+Shift+U upload a file;
  - Ctrl+Shift+A back to your voice channel, Ctrl+Enter answer a call.

  Discord's Ctrl+I and Ctrl+U stay italic and underline. All shortcuts can be changed in
  Settings > Keybinds. (0071.)
- **Channel topic** after the channel name (click it for all of it), and a **notification bell**
  next to Pinned Messages. Reload only appears while disconnected. (0075.)
- **Uploads like Discord**: "Modify File" to rename files and add alt text before sending, and a
  full-window "Upload to #channel" overlay when dragging files in. (0076.)

### Changed
- Chat text and names are 16 px, like Discord (0073).
- Camera video is fitted instead of cropped, and single cameras can go fullscreen (#1251).

### Fixed
- Right-click menu rows no longer jump under the pointer as you click (#1394, issue #1366).
- Videos play silently instead of failing when no speaker is connected (0068, issue #1391).
- Bold and markdown edge cases (#1345, #1252). Escape now removes staged attachments.
- Composer opens correctly with the verification-bypass flag (#1349).

### Not done
- NVENC hardware encoding (#1190) was skipped by choice.
- "Phone kicks PC out of voice" (issue #1230) was not changed. Discord only allows one voice
  connection per account, so changing it would leave a silent ghost call.

---

## 2026-12-07 (afternoon): Discord look and feel (0044–0057)

- **Account card** laid out like Discord's: status bubble, badges, About Me, "In voice" card,
  Edit Profile, Switch Accounts. (0044.)
- **Screen share remembers** quality, frame rate, cursor, audio and the last screen or window.
  (0045.)
- **Messages:**
  - group for 7 minutes (0046);
  - red "NEW" unread line (0047);
  - Discord's hover toolbar (0048) and right-click menu with Add Reaction and Report Message
    (0049);
  - "+" reaction button after reactions (0053).
- **Developer Mode** in Settings > General > Advanced, which hides "Copy ID" entries while off
  (0050).
- **Channel list:** Invite and settings icons on hover, "+" on categories (0051, 0057), Collapse
  Category / Collapse All (0052).
- **Member list** 264 px wide with "Online — 5" headers (0052).
- **DM list:** "Find or start a conversation" bar, Friends row, and an X to close a DM (0054).
- **Server menus:** Mute Server, Hide Muted Channels, Edit Per-server Profile, Create Channel and
  Create Category (0055).
- **Incoming call popup** in the middle of the window (0056).

---

## 2026-12-07 (morning): fixes and upstream updates (0031–0043)

- Call bar buttons fit again; the Spotify player and account card were laid out like Discord's
  (0031–0033).
- Security: serde_json updated to 1.0.157 (RUSTSEC-2026-0649, -0650) (0034).
- From upstream Serein:
  - channel links in embeds (#1341);
  - copy links from embeds (#1328);
  - arrow keys in search (#1329);
  - profile message focus (#1359);
  - steady Ctrl+K list (#1372);
  - unbind shortcuts (#1337);
  - Account Standing (#1009).
- Test fixes for all of the above (0042, 0043).

---

## 2026-12-06 to 2026-12-07: the first mods (0001–0030)

- **Vencord-style mods** (0001):
  - platform indicators, call timer, relationship notifier, better sessions;
  - Spotify controls and share commands;
  - Decor decorations, voice messages.
- **Voice and screen-share fixes:**
  - "Invalid Discord voice endpoint" (0002);
  - choppy screen share (0003);
  - change stream settings while live (0004) and Discord's stream menu (0005);
  - call options menu (0006);
  - mic no longer reopens every 5 s (0007);
  - push-to-talk keeps working after Alt+Tab (0008);
  - moving between channels no longer hangs (0009).
- **Smoother stream watching** (0010).
- **Lower memory use** (0011).
- **Discord's colours and themes** (0012).
- **Floating call preview** with pop-out window (0013).
- **From upstream pull requests:**
  - zoom into streams (#1247);
  - GIFs play on hover (#1353);
  - inline link videos (#1384);
  - Stage channels (#1364);
  - Ctrl+K filters (#1370);
  - wider emoji picker (#1302);
  - blurred spoilers (#1381);
  - remove group members (#1371);
  - hide server list (#1354).
- **New features written for this project:**
  - role icons (0018);
  - Streamer Mode (0019);
  - Active Now (0020);
  - Inbox (0021);
  - one-click voice join (0027);
  - status emoji (0029).
- Build fixes (0030).
