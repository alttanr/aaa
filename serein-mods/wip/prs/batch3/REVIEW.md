# Security review, batch 3 (2026-12-07)

Diffs downloaded from github.com/ViceVerse-cz/Serein pull requests. Each was scanned for new
dependencies, build scripts, process spawning, network addresses, file writes, environment
reads, `unsafe` and DLL loading.

| PR | What | Verdict |
|---|---|---|
| #1251 | Camera fit + fullscreen (ui voice.rs only) | Clean: UI code only. |
| #1345 | Spaced emphasis / bold bullet lists (markdown.rs) | Clean: parser + tests; URLs only in tests. |
| #1252 | Spaced bold, Escape removes staged attachments | Clean. |
| #1357 | Obsidian I theme (merged) | Clean: JSON colours, no capabilities, no actions; PNG preview. |
| #1349 | Composer bypass flag (merged) | Clean: onboarding logic. |
| #1383 | Friends control for plugin UIs (merged) | Clean; its docs/pr-evidence PNGs dropped. |
| #1398 | Fold link previews and media | Clean: settings, locales, folded rows; docs/PNGs dropped. |
| #1340 | Windows AV1 screen share | Clean: `unsafe` only for Media Foundation MFTEnumEx hardware-encoder selection; env `SEREIN_STREAM_CODEC` override; no new crates. |
| #1190 | NVENC H.264/AV1 encode | Adds `mini-cuda =0.2.1`, `mini-nvcodec =0.2.0` (+ `libloading 0.9.1`). Publisher AdrianEddy (Gyroflow author), repo github.com/AdrianEddy/wgpu-interop. Downloaded the exact .crate files: SHA-256 matches the PR's Cargo.lock checksums. No network, no process spawning, no file writes. mini-nvcodec's build.rs is a no-op unless the optional `abi-check` feature is on. At run time they load only NVIDIA driver DLLs (`nvcuda.dll`, `nvEncodeAPI64.dll`). mini-cuda's NVRTC loader also searches Python venv folders, but Serein's code never calls NVRTC (only the driver API and NVENC). Verdict: safe. |
