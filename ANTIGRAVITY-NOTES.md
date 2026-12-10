# Antigravity Session Notes (2026-12-09)

Handoff notes for Claude / future sessions in `G:\ai\DISCORD\aaa` (`alttanr/aaa`, local + personal GitHub only).

---

## 1. Releases Published
- **`v1.20261209.1`**: Pulled `origin/main` through `78242f9` (`0089` + VS build script fix + `0090`), built and published via `serein-mods/tools/publish-aaa.ps1` (62.9 MB zip, 12.0 MB delta patch from `v1.20261208.4`).
- **`v1.20261209.2`**: Built and published patches `0091`–`0094` (63.0 MB zip, 16.5 MB delta patch from `v1.20261209.1`), and cleaned up temporary `aaa-release-*` folders.

---

## 2. New Patches Added (`serein-mods/patches/`)

### `0091-reconnect-last-vc.patch` — Reconnect to Last Voice Channel
- **Files:** `serein-src/crates/ui/src/mods.rs`, `serein-src/crates/ui/src/voice.rs`, `serein-src/crates/ui/src/lib.rs`
- **Behavior:**
  - Tracks the active voice channel (`channel`, `guild`, `channel_name`, `guild_name`) inside the **existing** per-account `%LOCALAPPDATA%\aaa\serein-mods\sessions-<id>.txt` file as a `last_voice\t...` line (no extra file created on disk; `save_sessions` preserves `last_voice\t...` lines).
  - If the call ends normally while the app is running (`state.voice.active` becomes `None` after `was_in_call == true`), the `last_voice` line is removed.
  - If `aaa` restarts or crashes while in voice, once authenticated and gateway-connected (`!state.demo && state.voice.active.is_none()`), `reconnect_last_voice_section` renders a **Last voice channel** card above the account row with **Reconnect** (rejoins via `request_call_audio` + `open_once_started`) and **Dismiss (`×`)** buttons.
- **Tests:** 3 unit tests in `crates/ui/src/mods.rs` (`mods::last_voice_tests`).

### `0092-upstream-gif-frame-pool-still.patch` — Upstream PR #1409
- **Source:** `ViceVerse-cz/Serein#1409` (`fix(ui): keep visible GIFs on screen when the inline frame pool is full`)
- **Files:** `serein-src/crates/ui/src/avatars/media.rs`
- **Behavior:** When the 128 MiB inline frame pool evicts an animation, it drops only the animation frames and keeps the still texture instead of reverting to the black placeholder.

### `0093-nitro-profile-live-updates.patch` — Live Nitro Profile Invalidation on `USER_UPDATE`
- **Files:** `serein-src/crates/client-core/src/user_actions.rs`
- **Problem found:** `ProfileCache` caches profiles for 15 minutes (`CACHE_TTL`), and `USER_UPDATE` (`FriendProfile`) did not invalidate `profile_cache` or refresh an open profile card.
- **Fix:** `Event::FriendProfile` now calls `self.profile_cache.forget(user)` and `self.refresh_open_profile(user)`, and marks `self.own_profile.reload_required = true` when `user` is the signed-in account (and not currently saving).
- **Remaining gap for Claude to check later:** `GUILD_MEMBER_UPDATE` in `crates/discord-gateway/src/lib.rs` (`2640`) currently only emits `Permissions::Member` for `owner_id`. Non-owner members who change their per-server Nitro avatar/banner/nick will still keep their cached server profile until `CACHE_TTL` (15 min) expires unless `GUILD_MEMBER_UPDATE` is wired to invalidate `profile_cache` for any updated member.

### `0094-krisp-deepfilternet-label.patch` — Krisp (DeepFilterNet) UI Label
- **Files:** `serein-src/crates/ui/src/voice.rs`
- **Research (`Vencord/Vesktop`):** Discord's `discord_krisp.node` is proprietary, DRM-protected native code unavailable to third-party/Electron clients like Vesktop. Serein already ships **DeepFilterNet 3** (`crates/deepfilternet`), a local neural-network noise suppressor.
- **Change:** Labeled `NoiseSuppression::DeepFilterNet` as `"Krisp (DeepFilterNet)"` in Voice & Video settings and updated the `Automatic` hint to note local Krisp-style neural noise suppression.

### `0095-remove-update-lock-on-cleanup.patch` — Remove `.serein-update.lock` After Update
- **Files:** `serein-src/apps/desktop/src/updater_install.rs`
- **Cause:** `create_stage()` opened and locked `.serein-update.lock` in the installation folder, then dropped the lock without removing the file.
- **Fix:** In `cleanup(directory)`, after `fs::remove_dir(directory)` succeeds, acquire `try_lock()` on `.serein-update.lock` (to avoid racing with an active updater) and remove the file. Also deleted the stale `G:\ai\DISCORD\.serein-update.lock`.

### `0096-upstream-text-field-menu-key.patch` — Upstream PR #1392
- **Source:** `ViceVerse-cz/Serein#1392` (`fix(ui): open the text field menu with the Menu key or Shift+F10`)
- **Files:** `crates/ui/src/forum.rs`, `crates/ui/src/lib.rs`, `crates/ui/src/select.rs`, `crates/ui/src/text_menu.rs`

### `0097-upstream-fakeip-dns-downloads.patch` — Upstream PR #1369
- **Source:** `ViceVerse-cz/Serein#1369` (`fix(extensions): allow FakeIP DNS answers in download checks`)
- **Files:** `apps/desktop/src/extensions.rs` (exempts `198.18.0.0/15` only)

### `0098-upstream-forum-edit-tags.patch` — Upstream PR #1411
- **Source:** `ViceVerse-cz/Serein#1411` (`feat(ui): add an Edit Tags submenu to forum post menus`, docs/screenshots stripped)
- **Files:** `apps/desktop/src/channel_demo.rs`, `crates/client-core/src/channel_actions.rs`, `crates/client-core/src/forum.rs`, `crates/discord-api/src/channel_actions.rs`, `crates/ui/src/post_menu.rs`, `crates/ui/locales/*/main.ftl`

### `0099-ignore-key-repeat-on-toggle.patch` — Ignore Key Repeat on Voice Toggles
- **Files:** `serein-src/crates/ui/src/keybinds.rs`, `serein-src/crates/ui/src/lib.rs`
- **Fix:** Added `pressed_no_repeat` and used it for `ToggleMute` and `ToggleDeafen` in `voice_toggle_pressed`, preventing OS key-repeat from toggling mute and unmute back-to-back on a single hold.

### `0100-custom-app-logo.patch` — Custom Glitch Chat-Bubble App Logo
- **Files:** `serein-src/packaging/windows/serein.png` (256×256), `serein-src/packaging/windows/Serein.ico` (multi-size), `serein-src/assets/brand/serein-1024.png` (1024×1024).

### `0101-in-app-changelog.patch` — In-App Changelog on Updates Page
- **Files:** `serein-src/crates/ui/src/updates.rs`
- **Behavior:** `update_log` only shows when `self.updates.log` is non-empty (when an update is pending). Added `aaa_changelog` right below it on `update_settings` so users can expand and read all past `aaa` releases and patches even when up to date.

### `0102-reconnect-last-vc-top-banner.patch` — Top Notice Banner for Reconnect to Last VC
- **Files:** `serein-src/crates/ui/src/lib.rs`, `serein-src/crates/ui/src/voice.rs`
- **Behavior:** Moved `reconnect_last_voice_section` from the bottom-left account dock to `reconnect_last_voice_banner` (`egui::Panel::top("serein-mods-reconnect-vc")`, 34 px blurple bar right under the title bar / streamer mode banner).

### `0103-rename-app-to-pheme.patch` — Rename Display Name to Pheme
- **Files:** `serein-src/apps/desktop/src/main.rs`, `serein-src/apps/desktop/src/updater.rs`, `serein-src/crates/ui/src/updates.rs`, `serein-src/crates/ui/src/settings.rs`, `serein-src/crates/platform/src/tray.rs`
- **Behavior:** Updates user-facing brand strings (`Serein` / `aaa`) to `Pheme` when `SEREIN_MODS_AAA` is set, while preserving `APP_FOLDER`, `AAA_REPO`, and `aaa.exe` release asset names so delta/zip auto-updates keep working seamlessly.

### `0104-center-reconnect-vc-button.patch` — Center Reconnect Banner Content
- **Files:** `serein-src/crates/ui/src/voice.rs`
- **Behavior:** Centers the icon, disconnect text, and **Reconnect** button horizontally in the top notice bar, with `×` on the far right.

### `0105-dm-button-pheme-logo.patch` — Use New Pheme Logo on DM Button & Updates Badge
- **Files:** `serein-src/crates/ui/src/icons.rs`, `serein-src/crates/ui/src/notifications.rs`, `serein-src/crates/ui/src/updates.rs`
- **Behavior:** Added `paint_pheme_logo` (decoding `packaging/windows/serein.png` into an `egui` temp texture) and used it for the server-rail Direct Messages tile, compact DM button, and Updates page badge when `SEREIN_MODS_AAA` is set.

### `0106-semver-changelog.patch` & `1.x.x` Release Versioning
- **Files:** `.github/workflows/publish-aaa.yml`, `serein-mods/tools/publish-aaa.ps1`, `CHANGELOG.md`, `serein-src/crates/ui/src/updates.rs`
- **Behavior:** Switched `publish-aaa.ps1` and `publish-aaa.yml` from `1.YYYYMMDD.N` to `1.X.Y` (`-Major` bumps the first `x` to `1.(X+1).0`; default bumps the second `x` to `1.X.(Y+1)`), and reformatted `CHANGELOG.md` and `AAA_CHANGELOG` to `1.x.x`. Note: existing installs running `1.20261209.x` treat `20261209 > 1`, so switching to `1.1.0` requires a one-time manual swap of `aaa-new.exe` (or removing the old `v1.202612*` tags + swapping once).

### `0107-updater-ignore-legacy-date-tags.patch` — Ignore Legacy Date Tags in `select_release`
- **Files:** `serein-src/apps/desktop/src/updater.rs`
- **Bug fixed:** `1.20261209.6 > 1.1.0` in semver, which would cause `v1.1.0` to offer/apply a downgrade to `v1.20261209.6`. When `AAA` is set and `current.minor < 10_000`, `select_release` now filters out `version.minor >= 10_000`.

### `0108-banner-exact-semibold-measure.patch` — Exact Semibold Width in Reconnect Banner
- **Files:** `serein-src/crates/ui/src/voice.rs`
- **Bug fixed:** Replaced `FontId::proportional` measurement with `WidgetText::into_galley` on the `design::semibold` `RichText` so the centered banner label and **Reconnect** button width match the rendered font.

### `0109`–`0112` — Upstream `ViceVerse-cz/Serein` Merged Fixes & Features (2026-12-09)
- `0109-upstream-double-click-upload.patch` (`#1415`): Double-click `+` button opens the file picker.
- `0110-upstream-windows-processes-no-tasklist.patch` (`#1417`): Native Windows process enumeration without spawning `tasklist.exe`.
- `0111-upstream-banner-server-name-color.patch` (`#1419`): Light server name color and consistent shadows with server banners.
- `0112-upstream-tray-taskbar-theme.patch` (`#1403`): Tray icon follows system taskbar theme.
### `0114-pheme-tray-icon.patch` — Windows Tray Icon Based on Pheme Logo
- **Files:** `serein-src/crates/platform/src/tray.rs`
- **Behavior:** Uses a 32×32 downscale of `packaging/windows/serein.png` for `unmuted_dark_taskbar` and `unmuted_light_taskbar` (with separate `HICON` handles so `Drop` never double-destroys), adds a bright green speaking ring + brightness boost for `VoiceState::Speaking`, and keeps the red mute/deafen icons.

### `0115-custom-glitch-tray-icons.patch` — 4-State Concept-1 Glitch Bubble Tray Icons
- **Files:** `serein-src/crates/platform/src/tray.rs`, `serein-src/assets/brand/tray-pheme-*.png`, `serein-src/crates/ui/src/updates.rs`
- **Behavior:** Replaces the dark-squircle tray icons with the isolated Concept-1 glitch speech bubble (`idle`, `speaking` with emerald outer glow, `muted` with crimson mic-slash badge, `deafened` with crimson headphones-slash badge).

### `0116-dm-icon-and-perf-fixes.patch` — Improved DM Icon, DM/Screenshare Speedups & Audit Fixes
- **Files:** `serein-src/assets/brand/pheme-dm.png`, `serein-src/crates/ui/src/{icons.rs,notifications.rs,categories.rs,friends.rs,lib.rs,updates.rs}`, `serein-src/crates/discord-voice/src/{presentation.rs,video_codec.rs,transport.rs}`, `serein-src/crates/client-core/src/mods_bridge.rs`, `serein-src/apps/desktop/src/{main.rs,mods_net.rs}`
- **Behavior:** Uses the transparent glitch speech bubble on the DM rail tile and header button (lighting up on hover, click, or active DM), stops `ChannelCache` invalidation on DM switches, caches Friends `Pending` tab, cuts `expect_audio` stall to `50ms`, flushes PLI immediately on `op: 12`, removes per-frame `egui::Style` clones, moves `Recording::finish()` off Tokio worker threads, and coordinates close-deferral flags.

### `0117-polish-themes-branding-voice-gpu.patch` — Polish, BetterDiscord CSS Themes, Voice Glow, GPU & Pheme Packaging
- **Files:** `pheme-src/crates/{discord-api/src/mods.rs,model/src/lib.rs,discord-protocol/src/lib.rs,discord-gateway/src/channel_events.rs,extensions/src/{css_theme.rs,lib.rs},platform/src/{save.rs,notifications.rs,hotkeys.rs},ui/src/{design.rs,embeds.rs,extensions_ui.rs,keybinds.rs,lib.rs,mods.rs,screen.rs,settings.rs,streamer_mode.rs,updates.rs,voice.rs,voice/call_pip.rs},ui/locales/en-US/main.ftl}`, `pheme-src/apps/desktop/src/{gpu.rs,updater.rs}`
- **Behavior:** Retries Spotify 401 once before erroring; suppresses redundant `Open link…` under inline GIFs; ignores `__hidden__` channel placeholders; keeps offline role colors; opens Watch Stream in-grid without fullscreen; smoothly glides PiP to corners; lights up bottom-left profile + mute/deafen controls with configurable speaking glow color; adds `.theme.css`/`.css` theme import; uses Windows DirectComposition (`DxgiFromVisual`) + `prefer_integrated` to avoid NVIDIA/Medal game detection; updates remaining `Serein` strings and `updater.rs` for `pheme.exe` / `pheme-<version>.zip`.

---

## 3. Upstream `ViceVerse-cz/Serein` Review Notes
- **Latest upstream release (`v1.0.0-nightly.20261208.122`):** `serein-src` is based on `v1.0.0-nightly.20261205.116`; `serein-mods/patches` already includes nearly all bug fixes from `20261208.122` (`#1349`, `serde_json 1.0.157`, `#1372`, `#1341`, `#1356`, `#1361`, `#1319`).
- **PR #1425 (`fix: role mentions, profile role editing, empty categories`):** Saved in `serein-mods/wip/pr-1425-needs-test-updates.patch` (not active). Applied cleanly, but broke 2 existing unit tests (`permissions_tests::member_requests_survive_guild_hydration_and_follow_current_permissions` and `profiles::tests::biography_message_pill_uses_known_server_and_keeps_original_destination`). Needs test reconciliation before enabling.
- **PR #1413 (`fix(voice): support transport-only encryption on guild Stage channels`):** Conflicts with `0089`/`0090` in `apps/desktop/src/voice.rs`, `apps/desktop/src/watch.rs`, and `crates/discord-voice/src/transport.rs`; needs manual rebase if Stage channels hit 30s DAVE timeouts.
- **PR #1420 (`video call orientation fix`):** Complements `0079-phone-video-rotation.patch` (passes CVO rotation through async hardware decoders too).

---

## 4. Verification
- `cargo check --release --locked -p serein --no-default-features`: passed.
- `cargo test --release --locked --lib -p client-core -p ui`:
  - `client-core`: **253 passed; 0 failed**
  - `ui`: **668 passed; 0 failed; 4 ignored** (includes `mods::last_voice_tests`: 3 passed)
- Note: Running `cargo` with `rust-lld` via `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER` without `-Clinker-flavor=lld-link` leaves `*.rcgu.exe` files in `serein-src/`; MSVC `link.exe` (via `vcvars64.bat`) works cleanly.
