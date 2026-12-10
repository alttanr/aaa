# Next batch (start after 0001-0056 are built and installed)

Ready as patches here (move into patches\ after the install, check they still apply):
- 0060-obsidian-theme (PR #1357, merged upstream)
- 0061-composer-bypass-flag (PR #1349, merged upstream)
- 0062-spaced-emphasis (PR #1345)
- 0063-spaced-bold-escape-attachments (PR #1252)
- 0064-camera-fit-fullscreen (PR #1251, hand-merged with 0014 stream zoom: kept our code, renamed screen_focused -> video_focused and cover_image -> fit_camera, kept both tests)

Still to add (security-checked in ..\prs\batch3\REVIEW.md unless noted):
- PR #1398 fold link previews / media
- PR #1383 Friends control for plugin UIs (drop docs/pr-evidence)
- PR #1340 Windows AV1 screen share
- PR #1190 NVENC (mini-cuda 0.2.1, mini-nvcodec 0.2.0 reviewed)
- PR #1394 message menu rows stay put (fixes issue #1366): clean, UI only; must be merged by hand into our 0049 message_actions rewrite (use select::menu_copy, decide the Copy row once when the menu opens)
- Issue #1391: videos fail with no audio output device. apps/desktop/src/video.rs ~629: `output::open(...)?` -> fall back to silent playback (None) when it fails; check what happens to decoded audio when output is None.
- Issue #1230: same account in voice on another device kicks this PC out. crates/discord-gateway/src/voice.rs ~1052: `moved` fires for any own VOICE_STATE_UPDATE in another channel; ignore updates whose session_id differs from our active_session (another device). Keep `changed_session` for the same channel.
- Up arrow in an empty message box edits your last message (Discord native; Serein has none).
- Own Discord-parity work: more shortcuts (Ctrl+P pins, Ctrl+I inbox, Ctrl+U members, Shift+Esc mark server read, Ctrl+B previous channel, Ctrl+Shift+U upload), channel topic + bell (drop Reload), uploads like Discord (rename/alt text, full-window drop overlay), 16 px chat text.

Not affected: RUSTSEC-2026-0620 (curve25519-dalek 4.1.3, AVX-512 backend only; the user's Ryzen 7 3700X has no AVX-512 and the stable compiler doesn't build that backend). sha2 here is 0.11.3, not the yanked 0.11.2.
