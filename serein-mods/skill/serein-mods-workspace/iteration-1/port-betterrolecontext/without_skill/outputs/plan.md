# Plan: BetterRoleContext for your Serein

Nothing has been changed yet. This is the plan only.

## What you'll get

Right-click a role and pick **Copy Role Color**. The color goes straight to your clipboard as `#rrggbb`, the same format Vencord copies. There's no Apply prompt. Roles without a color don't get the entry, same as in Vencord.

It works in three places:

| Where | Today in Serein | After the mod |
|---|---|---|
| Role chips in a profile (popout, full profile, member card) | Right-click does nothing unless some plugin adds role actions | Menu with **Copy Role Color** and **Copy Role ID**, then any plugin role actions |
| Role group headers in the member list ("Moderators - 4") | No menu at all | Right-click: **Copy Role Color** and **Copy Role ID** |
| Server Settings > Roles list | Menu already has Copy Role ID | **Copy Role Color** added next to it |

It's a switch in **Vencord Tweaks** called **BetterRoleContext**, like PlatformIndicators and CallTimer.

### Left out, and why

| Vencord feature | Why it's not in this plan |
|---|---|
| Edit Role | Possible later: Serein has its own role editor in server settings. Opening it from a profile chip needs more hooks, so it can be a second step if you want it. |
| View Role Icon | Serein's member-list and profile role data has no role icon. Only the server-settings copy has one. |
| View Role Members | Needs a new popout and member loading. That's too much for a first version. |
| Gradient roles | Vencord copies only the main color, and so will this. If you want, gradient roles can get a second entry that copies all two or three colors. |

## Why it can't be just a plugin

Serein has a role context-menu slot for plugins (`Surface::Role`), and it even passes the role color. But a plugin can only copy text through a **"Replace clipboard text with: #aabbcc" → Apply** confirmation every time, and it only shows on profile chips, not on member-list headers. Your other two mods already work like this: native code in `mods.rs` that Vencord Tweaks switches on with a tweak. That gives a one-click copy, so BetterRoleContext follows the same pattern.

## Before starting: something to fix first

**`serein-mods\patches\` is empty.** Your current mods (PlatformIndicators, CallTimer, the updater switch-off) exist only as uncommitted changes in `serein-src`. The updater runs `git checkout --force` plus `git clean` and then applies `patches\*.patch`. So the next **Update Serein.cmd** would build a Serein **without any of your mods**, and Vencord Tweaks would list PlatformIndicators and CallTimer as "needs the Serein Mods build". Step 1 saves them before anything else.

A Serein build is running in `serein-src` right now. I'll wait until it finishes before touching any file there.

## Steps

### 1. Save the current mods as a patch (backup)
In `G:\ai\DISCORD\serein-src`:
```
git add -N crates/ui/src/mods.rs
git diff > ..\serein-mods\patches\0001-serein-mods.patch
```
I'll also keep a copy as `0001-serein-mods.before-betterrolecontext.patch.bak`. The `.bak` extension keeps the updater from applying it, so you can roll back.

### 2. Add the tweak (two enum lines, same as CallTimer)
- `crates/extensions/src/lib.rs`: add `BetterRoleContext` to `enum InterfaceTweak` with the doc comment `/// Serein Mods (BetterRoleContext): role menus can copy the role's color and ID.`, and add it to `InterfaceTweak::ALL`. Its wire name is `better_role_context`.
- `extensions/sdk/src/interface_tweaks.rs`: add the same variant, so the Vencord Tweaks plugin can request it.

### 3. Mod code in `crates/ui/src/mods.rs` (all new logic goes here)
- `role_color_hex(color: u32) -> Option<String>`: `None` for `0` (no color), otherwise `format!("#{:06x}", color & 0xff_ffff)`.
- `better_role_context(ctx) -> bool`: the tweak check (`interface_tweaks::on(ctx, InterfaceTweak::BetterRoleContext)`).
- `role_menu_entries(ui, role_id, color)`: draws **Copy Role Color** (only when there's a color) and **Copy Role ID**. Both call `ui.ctx().copy_text(..)` and `ui.close()`, the same way Serein's own Copy Emoji Markup entry works. Copy Role ID uses Serein's existing translated label `server-roles-list-copy-role-id`. "Copy Role Color" stays in English, like the CallTimer text.
- `role_header_menu(ui, rect, state, guild, group_id)`: for a member-list group header whose id is a role id (not "online" or "offline"). With the tweak on, it makes the header right-clickable and opens a small menu with `role_menu_entries`. Otherwise it does nothing.
- `copy_role_color_button(ui, color)`: just the Copy Role Color entry, for the server-settings role menu.

### 4. Small hooks in Serein's files
1. **`crates/ui/src/profiles.rs`, `role_chips` (around line 2565)**
   - `let menu = has_context_actions(.., Surface::Role)` becomes `... || crate::mods::better_role_context(ui.ctx())`. This makes chips right-clickable when the tweak is on.
   - Inside `popup.show(|ui| ...)`, add `crate::mods::role_menu_entries(ui, role.id, role.color);` before `context_menu_entries(ui, &target)`. Plugin role actions still show underneath.
2. **`crates/ui/src/lib.rs`, member-list `MemberSlot::Group` (around line 2362)**: after the header is drawn, add one line, `crate::mods::role_header_menu(ui, rect, state, guild, id);`.
3. **`crates/ui/src/server_roles.rs`, role list context menu (around line 586)**: one line next to Copy Role ID, `crate::mods::copy_role_color_button(ui, role.colors.primary);`.

That's 3 Serein files touched with about 4 lines, plus the 2 enum files. It's the same small-hook style that keeps your patch applying to new releases.

### 5. Add BetterRoleContext to Vencord Tweaks
In `serein-mods\plugins\generate.py`:
- Add a feature next to platform-indicators and call-timer:
  `("better-role-context", "BetterRoleContext", "Vencord: Adds options to copy role color / edit role / view role icon when right clicking roles in the user profile or in the member list\n\nOn Serein: Right-click a role in a profile, the member list or Server Settings > Roles to copy its color or ID. Needs the Serein Mods build.\n\nEdit Role, View Role Icon and View Role Members aren't available on Serein.", ["BetterRoleContext"])`
- Change "17 Vencord plugins" to 18 in `description.txt` and `README.md`, add BetterRoleContext to the name list, and add it to the "need the Serein Mods build" sentence.
- Raise `VERSION` from `1.2.0` to `1.3.0` so Serein accepts it as an update.

Then regenerate and rebuild the plugin the way the README says: `python plugins\generate.py`, then `cargo build --release --target wasm32-unknown-unknown` in `plugins\` (VS build environment), then pack `vencord-tweaks` with `serein-src\extensions\pack.py` into `plugins\packages\vencord-tweaks.serein-extension`.

New features start switched on in Vencord Tweaks, so BetterRoleContext is on as soon as you update the plugin. On an official Serein it shows as "(needs the Serein Mods build)" and is skipped, just like the other two.

### 6. Refresh the patch and build
- From `serein-src`: `git add -N crates/ui/src/mods.rs`, then `git diff > ..\serein-mods\patches\0001-serein-mods.patch`. This one patch now holds everything: the updater switch-off, PlatformIndicators, CallTimer and BetterRoleContext.
- Run `Update-Serein.ps1 -Force`. It rebuilds the current release with the patch and installs it, keeping the old exe in `backups\`.
- Update the serein-mods `README.md` feature table with a BetterRoleContext row.

### 7. Check it works
1. In **Settings > Extensions**, update Vencord Tweaks, open **Choose Vencord plugins**, and check that BetterRoleContext is listed and ticked.
2. Open someone's profile, right-click a colored role chip and choose **Copy Role Color**. Paste somewhere: you should get e.g. `#1abc9c`.
3. Right-click a role with no color: only **Copy Role ID** shows.
4. Right-click a role header in the member list, and a role in Server Settings > Roles. Both offer Copy Role Color.
5. Untick BetterRoleContext and Save. Role chips go back to doing nothing on right-click, and member-list headers have no menu.
6. Check the build log in `logs\` for new warnings from `mods.rs`.

## Risks

- **Future Serein updates** could move the code around `role_chips`, the member-list group header or the server-roles menu. The updater would then say the patch no longer fits and install nothing, and your current Serein keeps working. Each hook is one line, so it's quick to redo.
- **Clicking a chip:** with the tweak on, a plain left-click on a role chip also opens the menu. Serein already does that whenever a plugin has role actions.
- **Clipboard:** copying uses egui's normal clipboard, the same as Serein's own Copy Role ID, so there's no Apply prompt and nothing leaves your PC.
