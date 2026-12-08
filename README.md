# aaa — Serein with mods

**aaa** is a modded build of [Serein](https://github.com/ViceVerse-cz/Serein), a fast, native
Discord client for Windows. On top of Serein it makes the app look and work more like the official
Discord app, adds Vencord-style features, and fixes problems found while using it.

It is an unofficial, personal project. It is not made by, or affiliated with, Discord or the
Serein developers. Using third-party Discord clients is against Discord's Terms of Service, so use
it at your own risk.

---

## Using it

1. Download **`aaa.exe`** from the newest release on the
   [Releases page](https://github.com/alttanr/aaa/releases) (it's inside the zip). It's a single
   file, so there's nothing to install.
2. Double-click it and sign in with Discord.
3. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**. The
   file isn't code-signed, which is why Windows warns about it.

Good to know:

- **It keeps to itself.** aaa.exe keeps its login, settings and data in its own folder
  (`%LOCALAPPDATA%\aaa`). It doesn't touch an installed Serein, and an installed Serein doesn't
  touch it.
- **Vencord Tweaks is built in.** The first time you sign in, the Vencord Tweaks extension is
  installed and switched on for you. To choose which Vencord plugins you want, go to
  **Settings > Extensions** and click the gear on Vencord Tweaks. Each plugin is a card with a
  switch, and there's a search box. If you remove Vencord Tweaks, it stays removed.
- **Nothing personal is built in.** Everyone starts with a clean setup.
- **It updates itself.** aaa checks for a new version when it starts and every 6 hours, and
  downloads it quietly: usually just a small patch with what changed, not the whole file. The
  new version takes over the next time you close aaa, so a call is never cut off. To update
  right away, click **Restart to update**. Settings > Updates shows your version and what's
  new.
- **Moving over from Serein:** close both apps, then copy everything in `%LOCALAPPDATA%\Serein`
  into `%LOCALAPPDATA%\aaa` (rename the old `aaa` folder first if it exists). Your settings and
  extensions come along, but you'll need to sign in once. If you want aaa to start with Windows,
  turn that on in aaa's settings and turn it off in Serein's.

---

## What's different from plain Serein

### Looks and feels like Discord

- Discord's own colours and themes (Dark, Light, Ash, Onyx), blurple accent and 72 px server bar.
- Discord-style account card: click your avatar at the bottom left.
- Message hover bar, right-click menu, "NEW" unread line, 7-minute message grouping and 16 px chat
  text, all as in Discord.
- Channel header with the channel topic and a notification bell.
- Discord-style DM list, server menus, category menu, member list and incoming-call popup.
- Hover a channel for Invite and Edit Channel buttons; hover a category for "+".
- Upload like Discord: rename files and add alt text before sending, and drag files anywhere onto
  the window.
- Discord's keyboard shortcuts, such as Ctrl+P for pins and Ctrl+Shift+U to upload. You can change
  them in Settings > Keybinds.
- Developer Mode (Settings > General > Advanced) shows "Copy ID" in menus, as in Discord.

### Calls and streaming

- A floating call preview you can drag around or pop out into its own window.
- Smoother watching of other people's streams, and zoom into a stream.
- Change your stream's quality while live, from the arrow next to the share button.
- The screen-share window remembers your quality, frame rate and audio choices.
- AV1 screen sharing when your graphics card supports it, with automatic fallback to H.264.
- Phone streams and cameras show the right way up.
- One click joins a voice channel. Click someone's name for their profile, or their red LIVE pill
  to watch their stream.
- Drag people between voice channels (yourself, or others if you have Move Members). Drop them
  anywhere on a channel's block.
- Better-quality screen-share audio (192 kb/s stereo).
- Calls survive short network drops: Serein keeps trying to reconnect for about 12 seconds
  instead of giving up.
- Stage channels, push-to-talk that keeps working after Alt+Tab, and voice fixes from upstream.

### Extra features (Vencord-style)

- **Built into the app:** role icons next to names, an Active Now list, an Inbox for mentions,
  Streamer Mode, emoji in custom statuses, and hidden channels always shown with a lock.
- **Switched on through Vencord Tweaks:** platform indicators, call timer, relationship alerts,
  better sessions, Spotify controls and share commands, Decor, voice messages, and more.

The full list of every change, with dates, is in [CHANGELOG.md](CHANGELOG.md).

---

## Building it yourself

You need Windows 11, Visual Studio 2022 with the C++ tools, Rust (the version pinned in
`serein-src/rust-toolchain.toml`), CMake with Ninja, and LLVM/libclang.

```powershell
# Normal build (your own copy, shares nothing with aaa.exe)
serein-mods\tools\build-serein.cmd serein-src "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" C:\MinGW\bin

# aaa.exe build: its own data folder, Vencord Tweaks built in, smallest size
$env:SEREIN_MODS_AAA = '1'; $env:SEREIN_MODS_OFFICIAL_PROFILE = '1'
serein-mods\tools\build-serein.cmd serein-src "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" C:\MinGW\bin
```

The program ends up in `serein-src\target\release\serein.exe` (rename it to `aaa.exe`).
`serein-mods\tools\verify-serein.cmd` checks that everything compiles and runs the tests without
building the program.

**Releasing an update** (everyone's aaa.exe picks it up by itself):

```powershell
powershell -ExecutionPolicy Bypass -File serein-mods\tools\publish-aaa.ps1 -Notes "- What changed"
```

This picks the next version number, builds aaa.exe with it, zips it (about 63 MB), makes a patch
from the previous release (a few MB; it keeps every release's aaa.exe in
`G:\ai\DISCORD\aaa-releases` for this), writes a checksum file, and pushes them to a temporary
branch. Build the patch maker once with
`cargo build --release` in `serein-mods\tools\aaa-delta`. The repository's "Publish aaa release"
workflow then checks the checksum, creates the GitHub release and deletes the branch. Add
`-Small` for the smaller, much slower build, or `-NoPublish` to only build and zip. Never commit
aaa.exe itself to main: GitHub refuses pushed files over 100 MB (release files can be 2 GB).

## What's in this repository

| Folder | What it is |
|---|---|
| `serein-src` | The full Serein source with every change already applied. This is what gets built. |
| `serein-mods/patches` | Every change as a numbered patch file (0001, 0002, …): a record of what was changed and why. |
| `serein-mods/tools` | Build and test scripts. |
| `serein-mods/plugins` | The Vencord Tweaks extension source. |
| `serein-mods/README.md` | Detailed technical notes for each patch. |
| `discord-ref` | Discord's web styles, used as the reference for colours and sizes. |
| `CHANGELOG.md` | Patch notes: everything that was changed, newest first. |

## Credits and licence

Serein is © its authors and licensed under MIT or Apache-2.0 (see `serein-src/LICENSE-MIT` and
`serein-src/LICENSE-APACHE`). Third-party notices are in `serein-src/THIRD_PARTY_NOTICES.md`.
Some features come from open pull requests to Serein by its contributors; the changelog names each
one. Feature ideas come from Discord and from [Vencord](https://vencord.dev); no Vencord code is
used.
