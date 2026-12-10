<div align="center">

<img src="pheme-src/packaging/windows/serein.png" alt="Pheme Logo" width="112" height="112" />

# Pheme

**A fast, native, open-source Discord desktop client for Windows — built in Rust.**

[![Latest Release](https://img.shields.io/github/v/release/alttanr/aaa?style=for-the-badge&color=ec4899&label=Release)](https://github.com/alttanr/aaa/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0ea5e9?style=for-the-badge&logo=windows)](https://github.com/alttanr/aaa/releases)
[![Built With Rust](https://img.shields.io/badge/Built%20With-Rust-f97316?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Auto Updates](https://img.shields.io/badge/Updates-Delta%20Patches-22c55e?style=for-the-badge)](https://github.com/alttanr/aaa/blob/main/CHANGELOG.md)

[Download](https://github.com/alttanr/aaa/releases/latest) •
[Why Pheme?](#-why-pheme) •
[Highlights](#-highlights) •
[Quick Start](#-quick-start) •
[Building from Source](#-building-from-source)

</div>

---

## ⚡ Why Pheme?

Discord's official desktop client runs inside **Electron (Chromium + Node.js)** — shipping an entire web browser just to render chat and voice. **Pheme** replaces that stack with **pure native Rust** (`egui` + `wgpu`), giving you:

| | Official Discord Client | **Pheme** |
| :--- | :--- | :--- |
| **Engine** | Electron (Chromium + JavaScript) | **Native Rust (`egui` + GPU-accelerated `wgpu`)** |
| **Memory & Footprint** | Heavy multi-process browser RAM usage | **Single lightweight native binary** |
| **Startup & Switching** | Browser boot + JS hydration | **Instant launch & snappy DM / channel switching** |
| **CPU / Idle Usage** | Background web workers & DOM reflows | **Minimal idle wakeups & bounded caches** |
| **Updates** | Full-client installer downloads | **Tiny binary delta patches** |

> [!NOTE]
> Pheme is an independent, unofficial open-source project built on [Serein](https://github.com/ViceVerse-cz/Serein), and is not affiliated with Discord or the Serein developers. Using third-party Discord clients is against Discord's Terms of Service — use at your own risk.

---

## 🎯 Highlights

### 🎙️ Voice, Video & Screensharing
- **Fast Screenshare Startup:** Instant keyframe requests and low-latency audio-video sync so streams appear without delay.
- **Smooth Floating PiP & In-Grid Watching:** Watch streams right in the call grid without forced fullscreen, or drag the floating mini-player and watch it glide smoothly to any corner.
- **High-Fidelity Media:** AV1 & H.264 screensharing, 192 kb/s stereo screen audio, DeepFilterNet neural noise suppression, and Discord DAVE end-to-end encryption.
- **Quick Voice Reconnect:** Jump straight back into your previous voice channel with one click.

### ⚡ Native Performance vs. Official Discord
- **Zero Electron Overhead:** Runs natively in Rust with GPU-accelerated rendering — no bundled Chromium browser, no heavy JS runtime, and dramatically lower RAM usage.
- **Instant Channel & DM Switching:** Cached sidebars, non-blocking media workers, and lightweight layout keep switching DMs, servers, and long chat histories responsive.
- **Low Idle CPU & Fast Startup:** Launches immediately from a single portable executable with minimal background wakeups.

### 🎨 Native UI & Customization
- **Built-In Themes & `.theme.css` Import:** Ships with *Dark*, *Light*, *Ash*, and *Onyx* presets, plus direct `.theme.css` / `.css` theme importing (including BetterDiscord themes) in **Settings → Extensions → Themes**.
- **Power-User Extensions & Tweaks:** Built-in toggle cards for Spotify Controls (with automatic token refresh), Platform Indicators, Call Timer, Relationship Alerts, Voice Messages, Decor, and Locked Hidden Channels.
- **Full Discord Polish:** Online & offline role colors, role icons, custom status emojis, Developer Mode (`Copy ID`), and an in-app **Changelog** viewer.

---

## 🚀 Quick Start

1. **Download** the latest `pheme-<version>.zip` from the [**Releases page**](https://github.com/alttanr/aaa/releases/latest) and extract `pheme.exe`.
2. **Run `pheme.exe`** and sign in with Discord.
   - If Windows SmartScreen appears (*"Windows protected your PC"*), click **More info → Run anyway** (the binary is not code-signed).
3. **Automatic Delta Updates:** Pheme checks for updates on launch and every 6 hours, downloads compact binary delta patches quietly in the background, and applies them on close or via **Restart to update**.

> **Isolated Data:** Pheme stores its session, settings, and extensions in `%LOCALAPPDATA%\aaa`, completely separate from any other client.

---

## 🛠️ Building from Source

**Prerequisites (Windows 11 x64):**
- Visual Studio 2022 (Desktop development with C++)
- Rust toolchain (pinned in `pheme-src/rust-toolchain.toml`)
- CMake + Ninja, and LLVM/`libclang` (e.g. `C:\MinGW\bin`)

```powershell
# Verify compilation and run tests
pheme-mods\tools\verify-serein.cmd

# Build Pheme
$env:SEREIN_MODS_AAA = '1'
$env:SEREIN_MODS_OFFICIAL_PROFILE = '1'
pheme-mods\tools\build-serein.cmd pheme-src "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" C:\MinGW\bin
```

<details>
<summary>Publishing a release</summary>

```powershell
powershell -ExecutionPolicy Bypass -File pheme-mods\tools\publish-aaa.ps1 -Notes "- Summary of changes"
```

Automatically bumps the `1.x.x` semver tag, builds `pheme.exe`, generates a binary delta patch from the previous release via `aaa-delta`, writes `SHA256SUMS.txt`, and triggers the GitHub Actions release workflow.

</details>
