<div align="center">

<img src="pheme-src/packaging/windows/serein.png" alt="Pheme Logo" width="112" height="112" />

# Pheme

**Pheme is no longer developed. It has moved to Discord Phoenix with [Sunbird](https://sunbird.tools/).**

[![Latest Release](https://img.shields.io/github/v/release/alttanr/aaa?style=for-the-badge&color=ec4899&label=Last%20release)](https://github.com/alttanr/aaa/releases/latest)
[![Status](https://img.shields.io/badge/Status-Discontinued-64748b?style=for-the-badge)](#-pheme-has-moved-to-sunbird)

[What happens now](#-pheme-has-moved-to-sunbird) •
[Switching](#-switching-to-sunbird) •
[Removing Pheme by hand](#-removing-pheme-by-hand) •
[What Pheme was](#-what-pheme-was)

</div>

---

## 🐦 Pheme has moved to Sunbird

Discord now has its own native app, **Discord Phoenix**, built in Rust like Pheme was.
**Sunbird** adds plugins, themes and quality-of-life tweaks to it, the way Pheme did, and
updates itself. So this project ends here.

The last update, **Pheme 1.2.14**, handles the switch for you. It arrives on its own if you
already use Pheme (or click **Check for updates** in Settings → Updates).

> [!NOTE]
> Pheme was an independent, unofficial project built on [Serein](https://github.com/ViceVerse-cz/Serein).
> It isn't affiliated with Discord, Serein or Sunbird. Phoenix is in early access, and
> Sunbird is a third-party client mod: like Pheme, that's against Discord's Terms of Service,
> so use it at your own risk.

---

## 🔀 Switching to Sunbird

After updating to 1.2.14, Pheme shows **"Pheme is moving to Sunbird"** each time it starts.

- **Switch now** does everything:
  1. Downloads the Discord Phoenix setup (about 270 MB) and the Sunbird launcher.
  2. Checks both against the exact sizes and SHA-256 checksums Sunbird publishes. If either
     doesn't match, nothing is run.
  3. Runs the Discord Phoenix setup. Follow its window until it finishes.
  4. Starts Sunbird. It installs itself to `%LOCALAPPDATA%\Sunbird`, adds its own shortcuts
     and opens Discord with plugins.
  5. Closes Pheme, then **removes Pheme completely** (see below).
- **Later** hides the message until Pheme starts again.

You'll sign in again in the new app. Afterwards, open Discord through the **Sunbird**
shortcut. Settings → Sunbird inside Discord has the plugins and themes.

### What gets removed

Once Pheme has closed, a small hidden helper deletes everything Pheme left on your PC:

- `pheme.exe` itself, plus the update leftovers and webview data next to it
- Pheme's data folders: `%LOCALAPPDATA%\aaa` (settings, cache, avatars, logs) and
  `%LOCALAPPDATA%\pheme`
- Pheme's saved logins in Windows Credential Manager
- Pheme's "start with Windows" entry
- Pheme's clipboard temp files
- Shortcuts to Pheme on the desktop, in the Start menu and pinned to the taskbar
- The downloaded setup files, once they're used

If Pheme opened `discord://` links, they go back to whatever opened them before.
Nothing outside Pheme is touched. Your Discord account, messages and servers live on
Discord, so nothing there is lost.

### Doing it yourself instead

You don't need Pheme to switch. On [sunbird.tools](https://sunbird.tools/), pick Windows and
follow its steps: install Discord Phoenix from the link it gives (compare the SHA-256 it
lists), then run `sunbird-windows-x86_64.exe` from
[Sunbird's latest release](https://github.com/sunbird-tools/sunbird/releases/latest). Then
remove Pheme by hand as below.

---

## 🧹 Removing Pheme by hand

If you'd rather not update, or something was left behind:

1. Close Pheme (right-click its tray icon → Quit).
2. Delete `pheme.exe`, and any `.serein-update…` files or folders next to it.
3. Delete the folders `%LOCALAPPDATA%\aaa` and `%LOCALAPPDATA%\pheme` (paste each into the
   File Explorer address bar to find it).
4. Open **Credential Manager → Windows Credentials** and remove the entries ending in
   `cz.viceverse.serein.aaa`.
5. If you'd turned on "start with Windows", open **Task Manager → Startup apps** and remove
   the `aaa` entry.
6. Delete any Pheme shortcuts you made.

---

## 📜 What Pheme was

Pheme was a fast, native Discord desktop client for Windows, written in Rust (`egui` + `wgpu`)
instead of Electron. It added Discord-style voice, video and screen sharing, Vencord-style
plugins and themes, and tiny delta-patch updates on top of
[Serein](https://github.com/ViceVerse-cz/Serein).

Everything that changed, version by version, is in [CHANGELOG.md](CHANGELOG.md). Old releases
stay on the [Releases page](https://github.com/alttanr/aaa/releases), and the source stays in
this repository.

Thanks to everyone who used it, and to the Serein developers whose work it was built on.

<details>
<summary>Building from source</summary>

**Prerequisites (Windows 11 x64):** Visual Studio 2022 (Desktop development with C++), the
Rust toolchain pinned in `pheme-src/rust-toolchain.toml`, CMake + Ninja, and LLVM/`libclang`.

```powershell
$env:SEREIN_MODS_AAA = '1'
$env:SEREIN_MODS_OFFICIAL_PROFILE = '1'
pheme-mods\tools\build-serein.cmd pheme-src "<path to vcvars64.bat>" "<libclang folder>"
```

</details>
