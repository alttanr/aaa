# Plan: make `0001-serein-mods.patch` fit Serein v1.0.0-nightly.20261207.118

Nothing below has been run yet. This is the order I would do it in.

## What the error means

`Update-Serein.ps1` checks out the new release tag in `serein-src`, then runs
`git apply --3way patches\0001-serein-mods.patch`. That failed, so at least one hunk in the
patch hooks into lines that Serein changed between v...116 (the last release the patch was
made for) and v...118. The script then reset `serein-src` (`git checkout --force` and
`git clean -fd`) and stopped before building. Nothing was installed, so the Serein you have
still works.

The fix is to move the mods to the new code (re-place the hooks that no longer match),
regenerate the patch, and run the updater again.

## What I found in the setup (read-only)

- **The patch touches 6 Serein files and adds 1.** All the mod code is in the new
  `crates/ui/src/mods.rs`. The hooks are:
  | File | Hook | Likely to conflict because |
  |---|---|---|
  | `apps/desktop/src/updater.rs` | `let supported = false;` (turns off the in-app updater) | upstream edits updater logic often |
  | `crates/extensions/src/lib.rs` | `PlatformIndicators`, `CallTimer` added after `ReverseImageSearch` in `enum InterfaceTweak` and in the `ALL` list | **most likely**: any new upstream tweak lands in the same spot |
  | `extensions/sdk/src/interface_tweaks.rs` | same two variants after `ReverseImageSearch` | same as above |
  | `crates/ui/src/lib.rs` | `mod mods;`, plus DM-list `trailing` width and `platform_indicators` call | DM row layout changes |
  | `crates/ui/src/categories.rs` | member-list `trailing` width and `user_platform_indicators` call | member row layout changes |
  | `crates/ui/src/voice.rs` | `connected_at` and `crate::mods::call_title(...)` in the call panel title | call panel changes |
- `mods.rs` also uses Serein internals that a release can rename even when every hunk applies:
  `profiles::presence`, `profiles::shown_status`, `profiles::presence_color`,
  `icons::Icon::DeviceMobile` / `Globe`, `interface_tweaks::on`, and `call.connected_at`.
  Those show up as build errors rather than "patch no longer fits".
- Tweaks are serialized by name (`snake_case`), not by position, so adding upstream's new
  variants next to ours doesn't break the Vencord Tweaks plugin package.
- **Things to be careful about right now:**
  1. **`serein-mods\patches\` is empty on disk right now.** There is no
     `0001-serein-mods.patch` in it, and there is no `state.json` or `backups\` either. The
     only copy of the mods I can see is the uncommitted working tree in `serein-src`
     (v...116 plus the 6 modified files and the untracked `mods.rs`). Every updater run does
     `git checkout --force` and `git clean -fd` in `serein-src`, which **deletes that copy**.
     If the updater runs while `patches\` is empty, it builds and installs **plain** Serein
     with no mods, and the in-app updater comes back. So step 1 is to secure the mods.
  2. A `cargo build` of v...116 is running in `serein-src` right now (cargo/rustc processes
     started 14:17, `logs\build-v1.0.0-nightly.20261205.116.log`). Don't touch `serein-src`
     until it finishes. I would do the fix work in a separate git worktree so the live
     checkout is never disturbed.
  3. README step 2 refreshes the patch with `git diff > ...patch`. In Windows PowerShell 5.1,
     `>` can write UTF-16 or add a BOM, and `git apply` then rejects the file. I would use
     `git diff --output=<file>` instead.

## Steps

### 1. Secure the current mods (before anything else runs the updater)
1. Wait for the running v...116 build to finish (watch for the cargo processes to exit or
   the log to stop growing). Don't start the updater.
2. If `patches\0001-serein-mods.patch` exists, copy it to
   `serein-mods\patch-backups\0001-serein-mods.v116.patch`. It must go **outside**
   `patches\`, because the updater applies every `*.patch` in that folder.
3. If it doesn't exist (as on disk now), regenerate it from `serein-src`, which is still at
   v...116 with the mods:
   ```
   git -C G:\ai\DISCORD\serein-src add -N crates/ui/src/mods.rs
   git -C G:\ai\DISCORD\serein-src diff --output=G:\ai\DISCORD\serein-mods\patch-backups\0001-serein-mods.v116.patch
   ```
   Check that it lists the 7 files (`git apply --stat <file>`), then copy it into
   `patches\` as well.
4. As extra insurance, commit the v116 mods on a local branch in `serein-src`
   (`git switch -c mods-v116` then `git add -A`, excluding `target`, then `git commit`).
   This gives a real commit that git can rebase or 3-way merge later. It stays local and is
   never pushed.

### 2. Get v...118 and see exactly which hunks fail
1. Fetch only the new tag (the updater does the same thing, read-only):
   `git -C serein-src fetch origin refs/tags/v1.0.0-nightly.20261207.118:refs/tags/v1.0.0-nightly.20261207.118`
2. Make a separate worktree so the live checkout isn't disturbed:
   `git -C serein-src worktree add ..\serein-fix-118 v1.0.0-nightly.20261207.118`
3. In it, run `git apply --check -v <patch>` and then `git apply --3way <patch>` to see which
   files and hunks fail and to get conflict markers.
4. See what upstream changed in the hooked files:
   `git diff v1.0.0-nightly.20261205.116 v1.0.0-nightly.20261207.118 -- apps/desktop/src/updater.rs crates/extensions/src/lib.rs extensions/sdk/src/interface_tweaks.rs crates/ui/src/lib.rs crates/ui/src/categories.rs crates/ui/src/voice.rs`
   Also check `git log v...116..v...118 --oneline` for related commits, for example new
   interface tweaks, member-list or DM-row rework, call panel changes, or a native
   platform-indicator or call-timer feature.

   Alternative to steps 3–4: in the worktree, `git cherry-pick mods-v116` (the commit from
   step 1.4). That gives normal merge conflicts you can resolve in an editor or merge tool.

### 3. Re-place the hooks (keep them as small as before)
- **InterfaceTweak enums (both files and the `ALL` list):** keep all of upstream's new
  variants and put `PlatformIndicators` and `CallTimer` after the last one. If upstream added
  a tweak with the same name or the same feature, drop ours and point the Vencord Tweaks
  entry at upstream's.
- **updater.rs:** find where v118 decides `supported` (or whatever replaced it) and force it
  to `false` again, with the same comment.
- **lib.rs / categories.rs:** find the new DM-row and member-row code that adds the server-tag
  width to `trailing` and draws the name and badges. Add the `crate::mods::*_width(...)` term
  and the `*_platform_indicators(...)` call at the same spot. Keep `mod mods;`.
- **voice.rs:** find the call-panel title label again. Re-add `connected_at` (check that
  `call.connected_at` still exists and wasn't renamed) and wrap the title with
  `crate::mods::call_title(...)`.
- **mods.rs:** only change it if v118 renamed something it uses (see the list above). The
  compile check in step 4 will show this.

### 4. Check it compiles before touching the real updater
- In the worktree, after the running build has finished, run
  `cargo check --locked -p serein --no-default-features` inside the Visual Studio
  environment (same as `tools\build-serein.cmd`). Setting `CARGO_TARGET_DIR` to
  `serein-src\target` reuses the existing build cache. Don't run it while another cargo is
  using that folder.
- Fix any errors in `mods.rs` or the hooks. Optional: replace the deprecated `ui.id()` with
  `ui.scope_id()` in `mods.rs` (it warns at line 89).

### 5. Regenerate the patch and prove it applies cleanly to v...118
1. In the worktree:
   `git add -N crates/ui/src/mods.rs` then `git diff --output=<scratch>\0001-serein-mods.patch`
   (no PowerShell `>` redirection).
2. Make a second clean worktree at v...118 (or `git stash` in the first one) and run
   `git apply --check` with the new patch. It must pass **without** `--3way`, so a future
   release has the best chance of applying it.
3. Copy the new patch over `serein-mods\patches\0001-serein-mods.patch`. The v116 copy stays
   in `patch-backups\`.

### 6. Run the updater
1. Optional first pass: `.\Update-Serein.ps1 -Tag v1.0.0-nightly.20261207.118 -NoInstall`
   builds without installing. Check `logs\build-v1.0.0-nightly.20261207.118.log`.
2. Then double-click **Update Serein.cmd** (or run `.\Update-Serein.ps1`). It applies the
   patch, builds, waits for Serein to close, backs up the old exe and installs.
   - On the first modded install it saves `backups\serein-official.exe`, which `-Restore`
     needs. That backup doesn't exist yet, so `-Restore` won't work before then.

### 7. Verify
- Settings > Extensions > Vencord Tweaks > Choose Vencord plugins: PlatformIndicators and
  CallTimer are listed and can be switched on.
- Device icons appear after names in the member list and the DM list, and hovering one shows
  its name.
- Joining a call shows "Voice Connected · 00:00:xx" counting up.
- The in-app updater stays off (the modded build reports updates as unsupported).
- The Vencord Tweaks plugin package doesn't need rebuilding, because tweaks are matched by
  name. Only rebuild `plugins\` (`generate.py`, wasm build, pack) if v118 changed
  `extensions/sdk` in a way that breaks the plugins. `plugins\Cargo.toml` builds against
  `serein-src\extensions\sdk`.

### 8. Clean up
- `git -C serein-src worktree remove ..\serein-fix-118` (and the second worktree, if made).
- Keep `patch-backups\` and the `mods-v116` branch until v118 has been used for a while.

## If it can't be fixed quickly
Stay on the current Serein. It keeps working, and a failed patch never installs anything.
Just don't run the updater until the patch is fixed. Another option is to pin the
last good release with `.\Update-Serein.ps1 -Tag v1.0.0-nightly.20261205.116`, using the
secured v116 patch.
