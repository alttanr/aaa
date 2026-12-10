---
name: serein-mods
description: Port Vencord plugins to Serein and keep the user's local Serein Mods build working. Serein Mods (G:\ai\DISCORD) is a patched build of the native Rust Discord client Serein plus the "Vencord Tweaks" plugin. Use this skill whenever the user mentions Serein, Serein Mods, Vencord Tweaks, porting or adding a Vencord (or Equicord/BetterDiscord) plugin or feature to Serein, Update-Serein.ps1, a Serein update that broke the mods, a patch that "no longer fits", a failed Serein build, or anything in G:\ai\DISCORD, even if they don't say "skill" or name the folder.
---

# Serein Mods

The user runs **Serein**, a native Rust/egui Discord client (github.com/ViceVerse-cz/Serein),
with their own Vencord-style extras. Vencord itself can never run on Serein: Vencord patches
Discord's web app at runtime, and Serein never loads that web app. So every "Vencord plugin"
here is a rewrite, done in one of three layers (cheapest first):

1. **A switch Serein already has**: an `InterfaceTweak` built into Serein. Only the Vencord
   Tweaks plugin needs to request it.
2. **A Serein plugin**: Rust compiled to WebAssembly against Serein's extension SDK. It can read
   bounded app data, show native panels and propose actions the user applies. It cannot draw
   UI, use the network or read files.
3. **A mod**: a change to Serein's own source, carried as a patch and rebuilt for every
   release by `Update-Serein.ps1`.

## Ground rules (from the user)

- **Everything stays local in `G:\ai\DISCORD`.** Never push, open pull requests, or commit to
  any GitHub repository. Local-only git operations in `serein-src` (checkout, apply, diff) are
  fine because the updater depends on them.
- Serein already sends emoji and stickers you can't use as image
  links, so point to that instead.
- Keep changes to Serein's own files to **small hooks**. Put the real code in
  `crates/ui/src/mods.rs`. Every line touched in an upstream file is a place where a Serein
  update can stop the patch from applying.
- Installing replaces `%LOCALAPPDATA%\Programs\Serein\serein.exe`. The updater waits for
  Serein to close and keeps backups. Don't force-close Serein for the user.

## Layout

```
G:\ai\DISCORD
├─ serein-src\                      Serein source (git, managed by the updater; tags vX.Y.Z-nightly.YYYYMMDD.N)
└─ serein-mods\
   ├─ Update-Serein.ps1             fetch newest tag → apply patches → build → install (-Force, -Restore, -NoInstall, -Tag, -Stable)
   ├─ Update Serein.cmd             double-click wrapper
   ├─ patches\0001-serein-mods.patch  every source change, as one git diff against the release tag (installed version)
   ├─ wip\                          next patch while it's untested, plus NEXT.md (notes)
   ├─ tools\build-serein.cmd        loads Visual Studio env, Ninja, libclang, faster profile, cargo build
   ├─ plugins\                      Cargo workspace of Wasm plugins (SDK = ..\..\serein-src\extensions\sdk)
   │  ├─ generate.py                generates every plugin from tables (edit here, not the generated code)
   │  ├─ vencord-tweaks\            the all-in-one plugin the user has installed
   │  ├─ packages\*.serein-extension
   │  └─ tests\vencord_toggles.rs   host-runtime tests
   ├─ vencord-on-serein-report.md   every Vencord plugin classified (start here when porting)
   ├─ backups\  logs\  state.json
   └─ README.md
```

## Porting a Vencord plugin

Work out which layer fits before writing anything. Most of the effort is in deciding.

1. **Read what the Vencord plugin actually does.** Read its `definePlugin` description and
   settings, not just its name. If no Vencord checkout exists, clone
   github.com/Vendicated/Vencord into the scratchpad (read only). Note its exact `description`
   string, because Vencord Tweaks shows it to the user.
2. **Check `vencord-on-serein-report.md`.** It says whether the plugin is already ported, built
   into Serein, a Serein tweak, portable, partial, needs a mod, or impossible. Then verify
   against the current source, because Serein changes daily. Grep
   `serein-src/crates/ui/locales/en-US/main.ftl` for the feature's UI text: Serein has
   absorbed many Vencord features, such as Pin DM and "Show hidden channels". If it's built
   in, tell the user where the setting is and stop.
3. **Layer 1: a tweak exists.** See `InterfaceTweak` in `serein-src/crates/extensions/src/lib.rs`.
   Add a row to the `SIMPLE` table (or the `features` list) in `plugins/generate.py`, with the
   Vencord description and an honest "On Serein:" line saying what's missing.
4. **Layer 2: the SDK can do it.** Read `references/extension-sdk.md` for what plugins can and
   can't do. Prefer adding the feature to Vencord Tweaks over a new package, because the user
   wants one import. Every new capability makes Serein ask the user to approve the update again.
5. **Layer 3: a mod.** Read `references/mods.md`. In short: add an `InterfaceTweak` variant in
   both `crates/extensions/src/lib.rs` (enum and `ALL`) and `extensions/sdk/src/interface_tweaks.rs`,
   put the logic in `mods.rs` gated by `crate::interface_tweaks::on(ctx, InterfaceTweak::X)`,
   hook it in with as few lines as possible, and add the feature to Vencord Tweaks. Its checkbox
   says "(needs the Serein Mods build)" automatically when the host doesn't list the tweak.
   Anything needing the network or the microphone goes through the mods bridge to the
   app-side worker, never from UI code (steps in `references/mods.md`).
6. **Finish:** regenerate and build the plugins, refresh the patch, build Serein, run the tests,
   install. The commands are in `references/build-and-test.md`. Afterwards tell the user that
   Vencord Tweaks has to be re-imported (Settings > Extensions > Import package…) to pick up the
   new version, and that new permissions need their approval.

Be honest about partial ports. Say what Vencord did that Serein's version doesn't, both in the
"On Serein:" text and in your reply.

## Maintaining across Serein updates

The modded build turns off Serein's in-app updater; updates come from `Update-Serein.ps1`.

- **Normal update:** run the updater (`Update Serein.cmd`, or the `.ps1` with
  `-ExecutionPolicy Bypass`). It finds the newest release on GitHub, skips the build if
  `state.json` already has that tag, and otherwise builds and installs.
- **"0001-serein-mods.patch no longer fits Serein vX":** Serein changed code a hook touches.
  Nothing was installed and the user's Serein still works. To repair it:
  1. `git -C serein-src checkout -f vX` and `git -C serein-src clean -fd -e target`.
  2. `git -C serein-src apply --3way serein-mods\patches\0001-serein-mods.patch`, then resolve
     the conflict markers. Find where the hooked code moved (for example the member-list name
     row or the voice card title) and re-attach the hook the same way. Don't copy old upstream
     code back in.
  3. Build, test, then regenerate the patch (see `references/build-and-test.md`, which uses
     `git diff HEAD --output=...`) and run `Update-Serein.ps1 -Force`.
- **Before anything resets `serein-src`** (the updater force-checks-out and cleans it), make sure
  every source change is saved in `patches\` (or `wip\` while untested). Uncommitted work
  there is otherwise lost.
- **Build failed:** read `serein-mods\logs\build-<tag>.log` from the first `error`.
  `references/build-and-test.md` lists the Windows build failures already seen on this
  machine, with their fixes.
- **Go back to the official Serein:** `Update-Serein.ps1 -Restore`. Vencord Tweaks keeps
  working there and leaves out the mod-only features.

## Talking to the user

The user cares about results inside Serein, not Rust details. Say what they'll see and where
("right-click a DM → Pin DM", "Voice Connected · 00:12:34"). Report build times honestly: a
full rebuild takes tens of minutes, an update a few minutes plus linking. Say what you tested
(host-runtime tests, a successful build) and what you couldn't (actually seeing it in a live
chat).
