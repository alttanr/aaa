# Plan: make the Serein Mods patch fit Serein v1.0.0-nightly.20261207.118

**What the message means:** Serein .118 changed one or more places in its own code where the
mods attach. The updater found this before building, so it installed nothing, and the Serein
you have now still works. Nothing is urgent. The fix is to re-attach the small hooks where the
new release moved that code, then let the updater build and install as usual.

Nothing below has been run yet. Everything stays local in `G:\ai\DISCORD`: no pushes, no pull
requests. The only network access is the tag fetch the updater already does.

---

## 0. What I found on disk first (read-only check)

| Check | Found | Why it matters |
|---|---|---|
| `serein-mods\patches\` | **Empty.** `0001-serein-mods.patch` isn't there. | The mods currently exist **only** as uncommitted changes in `serein-src`. |
| `serein-src` | At `v1.0.0-nightly.20261205.116`, with 6 changed files plus the untracked `crates/ui/src/mods.rs` (162 lines) | This is the only copy of the mod code. `git checkout -f` + `git clean -fd`, which the repair steps and the updater both run, **would delete `mods.rs` for good**. |
| `serein-mods\logs\build-v1.0.0-nightly.20261205.116.log` | A build of .116 is still compiling. `target\release\serein.exe` doesn't exist yet. | Don't touch `serein-src` until this build has finished. |
| `state.json`, `backups\` | Both missing | No modded build has been installed yet. The `serein.exe` in `%LOCALAPPDATA%\Programs\Serein` is still the official one. |

This doesn't match the updater message: after a failed patch, the updater runs
`checkout --force` and `clean`, which would have removed `mods.rs`. Maybe the patch file was
moved or deleted afterwards, or the message came from another copy. Either way, **step 1
secures the mods before anything resets `serein-src`.** If you have a
`0001-serein-mods.patch` somewhere else, I'd compare it with the working tree first and keep
whichever is newer.

The mods the patch contains, i.e. the hooks that may now be in the wrong place:

| Hook | File in Serein (`serein-src`) | Hook lines |
|---|---|---|
| Module | `crates/ui/src/lib.rs` (top) | `mod mods;` |
| PlatformIndicators, member list | `crates/ui/src/lib.rs`, `show_name` name row (around line 2508) | `+ crate::mods::platform_width(ui, status, clients)` added to `trailing`; `crate::mods::platform_indicators(ui, status, clients);` after the server tag |
| PlatformIndicators, DM list | `crates/ui/src/categories.rs` (around line 1419) | `+ crate::mods::user_platform_width(ui, state, user.id)`; `crate::mods::user_platform_indicators(ui, state, user.id);` |
| CallTimer | `crates/ui/src/voice.rs`, `voice_card_section` | `let connected_at = call.connected_at;` and the title becomes `crate::mods::call_title(ui, title, connected, connected_at)` |
| Tweak switches | `crates/extensions/src/lib.rs` (enum `InterfaceTweak` and `ALL`), `extensions/sdk/src/interface_tweaks.rs` | `PlatformIndicators`, `CallTimer` |
| In-app updater off | `apps/desktop/src/updater.rs` | `let supported = false;` |
| Feature code | `crates/ui/src/mods.rs` (new file) | Never conflicts, but may stop compiling if Serein's APIs changed |

## 1. Wait for the running build, then secure the mods

1. Let the .116 build finish (watch the end of `logs\build-v1.0.0-nightly.20261205.116.log`).
   I won't stop it.
2. Save the working tree as the patch (from `serein-src`, in PowerShell):
   ```powershell
   git -C G:\ai\DISCORD\serein-src add -N crates/ui/src/mods.rs
   git -C G:\ai\DISCORD\serein-src diff > G:\ai\DISCORD\serein-mods\patches\0001-serein-mods.patch
   ```
   Check that the patch covers 7 files, `mods.rs` included (`diff --git a/crates/ui/src/mods.rs`).
   If PowerShell's `>` writes UTF-16, `git apply` rejects the file. So write it with
   `git diff --output=...` or from cmd/Git Bash instead.
3. Keep a second copy **outside** `patches\`, because the updater applies every `*.patch` in
   that folder: `serein-mods\backups\0001-serein-mods.v116.patch.bak` plus a copy of `mods.rs`.
4. Check that the patch reproduces the mods on a clean .116 without touching `serein-src`'s
   tree. Use a throwaway worktree in the scratchpad:
   `git -C serein-src worktree add --detach <scratch>\wt116 v1.0.0-nightly.20261205.116`, then
   `git -C <scratch>\wt116 apply --check <patch>`, then `git worktree remove`.

## 2. See what .118 changed before applying anything

1. Make sure the tag exists locally (the updater may already have fetched it):
   `git -C serein-src fetch --force origin "refs/tags/v1.0.0-nightly.20261207.118:refs/tags/v1.0.0-nightly.20261207.118"`
2. See which hunks fail, still in a worktree at .118:
   `git apply --check -v <patch>`
3. See what upstream did in the hooked files:
   ```
   git log --oneline v...116..v...118 -- apps/desktop/src/updater.rs crates/extensions/src/lib.rs crates/ui/src/categories.rs crates/ui/src/lib.rs crates/ui/src/voice.rs extensions/sdk/src/interface_tweaks.rs
   git diff v...116 v...118 -- <same files>
   ```
   Also check whether Serein now ships either feature itself. Grep
   `crates/ui/locales/en-US/main.ftl` and `InterfaceTweak` for platform/device icons or a call
   timer. If it does, **drop that mod** instead of porting it, and change its row in
   `plugins/generate.py` to point at the built-in setting.

## 3. Re-attach the hooks on .118 (the skill's repair procedure)

Run in `G:\ai\DISCORD\serein-src`, only after step 1 is done:

1. `git checkout -f v1.0.0-nightly.20261207.118` and `git clean -fd -e target`
2. `git apply --3way G:\ai\DISCORD\serein-mods\patches\0001-serein-mods.patch`
3. Resolve each conflict. Keep the **new upstream code** around the hook and add back only
   our hook line. Don't copy old .116 code back in.
   - **Enum / `ALL` / SDK enum:** usually upstream added new tweaks after `ReverseImageSearch`.
     Keep theirs and put `PlatformIndicators` and `CallTimer` after them in all three lists.
     Check that the snake_case wire names don't collide.
   - **Member list / DM list rows:** find the row again with `server_tag_width` /
     `hide_clan_tags` / `account_badge::name`. Add our width to whatever now computes the
     trailing space, and call the indicators right after the server tag.
   - **Voice card:** find the title label (grep `voice_card_section`, `semibold(ui, title`, or
     the "Voice Connected" text in `main.ftl`). Keep `connected_at`, wrap the title in
     `call_title`.
   - **Updater:** find where `view.supported` is now set and force it to `false`.
   - **`mods.rs`:** if Serein renamed something it uses (`model::ClientPlatforms`,
     `profiles::presence`, `Call::connected_at`, `client_core::State`), fix it **in `mods.rs`**,
     not with more edits to Serein's files. While there, replace the deprecated `ui.id()`
     (warning at `mods.rs:89`) with `ui.scope_id()`, before a future egui makes it an error.
4. Check that no conflict markers are left: grep `<<<<<<<|>>>>>>>` and run `git diff --check`.
5. If a hooked spot is gone entirely (for example Serein redesigned the voice card), I'll stop
   and ask you. One option is to ship the other mod now and leave that one switched off until it
   can be re-hooked.

## 4. Build and test

1. A quick compile check first, inside vcvars (from PowerShell/cmd, not Git Bash):
   `cargo check -p serein --no-default-features`. Fix errors from the first `error`.
2. Full build in the background:
   ```powershell
   & "G:\ai\DISCORD\serein-mods\tools\build-serein.cmd" "G:\ai\DISCORD\serein-src" "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" "C:\MinGW\bin"
   ```
   It's an incremental build after .116, so expect a few minutes plus linking (not the
   tens of minutes a full rebuild takes). If it fails, check the known Windows failures in
   `references/build-and-test.md` (linker, Ninja generator mismatch, libclang, toolchain).
3. Host-runtime tests: copy `serein-mods\plugins\tests\vencord_toggles.rs` to
   `serein-src\crates\extensions\tests\`, set `TOGGLE_PACKAGES=G:\ai\DISCORD\serein-mods\plugins\packages`,
   run `cargo test -p extensions --test vencord_toggles`, then **delete the copied test** so
   it doesn't end up in the patch.
4. If .118 changed the extension SDK or `InterfaceTweak`, rebuild the plugins too:
   `python generate.py`, `cargo build` plus `clippy` for wasm32, pack with `pack.py`,
   validate with `catalog.validate`, and rerun the tests.

## 5. Regenerate the patch

`git apply --3way` stages files in the index, so a plain `git diff` would leave parts of the
patch out. Unstage everything first:

```
git -C serein-src reset -q
git -C serein-src add -N crates/ui/src/mods.rs
git -C serein-src diff --output=G:\ai\DISCORD\serein-mods\patches\0001-serein-mods.patch
```

Check: 7 files, only the small hook lines in Serein's files, and a clean `git apply --check`
against a fresh .118 worktree.

## 6. Install through the updater

`powershell -ExecutionPolicy Bypass -File G:\ai\DISCORD\serein-mods\Update-Serein.ps1 -Force`
(or add `-Tag v1.0.0-nightly.20261207.118`). The updater re-checks out .118, applies the
patch, which proves it fits, builds and then **waits for you to close Serein**. I won't
force-close it. Because this is the first modded install, it also saves the official exe to
`backups\serein-official.exe` (for `-Restore`) and writes `state.json`.

## 7. What you'll check afterwards

- Member list and DM list: device icons after names, in the status colour, with a tooltip on hover.
- In a call, the call panel reads "Voice Connected · 00:12:34".
- Settings shows no in-app update prompt (the modded build has it off).
- Vencord Tweaks only needs re-importing (Settings > Extensions > Import package…) if step 4.4
  changed the package.

What I can test: compile, build, host-runtime tests, and that the patch applies to a clean .118.
What I can't: seeing the icons and the timer in a live chat. That's for you after installing.

If anything goes wrong, your current Serein is untouched until the very last step, and
`Update-Serein.ps1 -Restore` brings back the official build after a modded install.
