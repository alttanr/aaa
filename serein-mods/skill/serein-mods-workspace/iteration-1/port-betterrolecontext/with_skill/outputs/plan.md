# Plan: BetterRoleContext on Serein ("Copy Role Color")

Status: **plan only, nothing changed yet.** Checked against `serein-src` at
`v1.0.0-nightly.20261205.116` (with your current mods in the working tree) and Vencord's
`src/plugins/betterRoleContext/index.tsx`.

## What you'll get

Right-click a role in someone's profile (the role chips under "Roles") → **Copy Role Color**
→ Serein shows "Replace clipboard text with: #3498db" → **Apply: Copy text** → the hex code is
in your clipboard.

It is one extra click compared to Vencord: Serein makes every plugin clipboard write wait for
Apply. If you want it to be a single click, see "Option B" below. That one needs a mod.

## What Vencord's plugin does, and what Serein can do

Vencord description (shown in Vencord Tweaks word for word):
"Adds options to copy role color / edit role / view role icon when right clicking roles in the
user profile or in the member list"

| Vencord feature | Where in Vencord | On Serein with this plan |
|---|---|---|
| Copy Role Color | profile role menu + member-list role headers | **Yes**, on profile role chips (with Apply). Member-list headers only with Option B |
| Copy Role ID | member-list role header menu | Optional, same mechanism (see questions) |
| Edit Role (if you can manage roles) | both menus | Not planned. A plugin could only open Server Settings › Roles (not that role), needs the broad `server_control` permission and an Apply |
| View Role Icon | both menus | No. Plugins can't load images; would need a mod |
| View Role Members popout | member-list header menu | No. Serein has Server Settings › Roles › Members for admins, but a plugin can't open one specific role there |
| Turns on Developer Mode | on start | Not needed on Serein |

Other honest limits:
- Roles with no color: Vencord hides the entry. Serein's plugin menu entries are fixed, so
  the entry still shows and says "This role has no color" instead of copying.
- Gradient roles: Serein only passes the role's main color to plugins, so you get the first
  color (same as Vencord's `colorString`).
- Role chips today only react to clicks when some plugin offers a role action. After this,
  chips open the menu on left-click as well as right-click (and Shift+F10). That's Serein's
  own behavior, not something I add.

## Which layer, and why

1. **Built into Serein?** No. `main.ftl` has "Copy Role ID" only in Server Settings › Roles,
   and nothing copies a role color anywhere. The report (`vencord-on-serein-report.md`) lists
   betterRoleContext as 🟡 "portable with today's plugin system".
2. **Interface tweak?** No tweak exists for it.
3. **Plugin (chosen, Option A).** Serein's SDK has a `role` context-menu surface: the
   invocation gets `menu_target = {kind: "role", guild_id, role_id, user_id, name, color}`
   with `color` as `0xRRGGBB` (0 = no color). `HostEffect::CopyText` with the
   `clipboard_write` permission copies it after Apply. It goes into **Vencord Tweaks**, not
   a new package, so you still import one thing.
   - Upside: no change to Serein's source, no patch change, no Serein rebuild. It also works
     on the official Serein.
   - Cost: two new permissions (`context_menus`, `clipboard_write`), so Serein asks you to
     approve Vencord Tweaks again. And there's the Apply step.

## Before anything else: your mods aren't saved in a patch file (blocker)

While checking I found that `serein-mods\patches\` is **empty** (no
`0001-serein-mods.patch`) and there's no `state.json`. Your PlatformIndicators, CallTimer and
"updater off" changes currently exist **only** as uncommitted edits in `serein-src`
(`mods.rs` plus hooks in 6 files).

If `Update Serein.cmd` ran now, it would `checkout --force` + `clean` the source, find no
patches, and build and install a plain Serein. That would drop both mods and turn Serein's
in-app updater back on. This plan's Option A doesn't need the patch, but I'd fix this first
(with your OK) once the Serein build that's running now has finished:

```bash
cd /g/ai/DISCORD/serein-src
git add -N crates/ui/src/mods.rs
git diff > ../serein-mods/patches/0001-serein-mods.patch
```

Then check it applies to the clean tag (after the build, since it briefly stashes the tree):
`git stash -u && git apply --check ../serein-mods/patches/0001-serein-mods.patch && git stash pop`.
Until then, please don't run the updater.

## Steps (Option A: Vencord Tweaks plugin)

All edits are in `G:\ai\DISCORD\serein-mods\plugins\generate.py` (the generated plugin
code is never edited by hand). Then regenerate.

1. **Feature row.** Add BetterRoleContext to the bundle's `features` list with no tweaks
   (like OverrideForumDefaults), so its checkbox never says "needs the Serein Mods build":
   - Vencord line: the exact description above.
   - "On Serein:" line: *Right-click a role in a member's profile → Copy Role Color, then
     Apply to copy it (e.g. #3498db). Edit role, role icons, role members and the member-list
     role headers aren't available on Serein.*
2. **Manifest** (`vencord-tweaks/manifest.json` from the generator):
   - capabilities: `interface_tweaks`, `storage`, **`context_menus`**, **`clipboard_write`**
   - new action: `{"id": "copy-role-color", "label": "Copy Role Color", "surface": "role",
     "placement": "top"}`. `placement: top` puts it straight in the menu instead of under
     Extensions › Vencord Tweaks. Optionally I add my own simple palette SVG `icon` (not
     Vencord's, to keep "no Vencord code used" true).
   - (if you want Copy Role ID: a second action `copy-role-id` the same way)
3. **Bundle code (`BUNDLE_RS`):**
   - `Input` gets `#[serde(default)] menu_target: Option<MenuTarget>`.
   - The handler returns a small `Reply` (`AppOutput` flattened + `interface_tweaks`) so one
     handler can return both tweaks and `effects`.
   - `copy-role-color` action:
     - BetterRoleContext unticked in "Choose Vencord plugins": no effect, short text "Copy
       Role Color is turned off in Vencord Tweaks." (the entry can't be hidden per checkbox,
       since manifest actions are fixed)
     - `color == 0`: no effect, text "<role> has no color."
     - else: `effects: [CopyText { text: format!("#{:06x}", color) }]` (lowercase like
       Vencord) plus text "<role>: #3498db".
   - Tweak requests are unchanged; the feature adds no tweak.
4. **Texts:** bump `VERSION` 1.2.0 → 1.3.0 (Serein only offers the update with a new
   version). Update `description.txt` and the bundle README ("18 Vencord plugins", add
   BetterRoleContext, mention the two new permissions and that it only copies when you click
   Apply).
5. **Docs here:** move betterRoleContext from 🟡 to the ported list in
   `vencord-on-serein-report.md` and add it to `serein-mods\README.md` (17 → 18).
6. **Build plugins** (after the running Serein build finishes; same SDK path):
   `python generate.py`, `cargo fmt`, `cargo build --release --target wasm32-unknown-unknown`,
   `cargo clippy ... -D warnings`, pack with `serein-src\extensions\pack.py`, validate with
   `catalog.validate` (commands in the skill's build-and-test reference). A few minutes. **No
   Serein rebuild or install** for Option A.
7. **Tests** (`plugins/tests/vencord_toggles.rs`, run through Serein's real package parser
   and Wasm runtime):
   - checkbox count 17 → 18; tweak count stays `16 + modded`.
   - `copy-role-color` with a role target `color: 0x3498db` → exactly one `CopyText "#3498db"`.
   - `color: 0` → no effect; BetterRoleContext saved as off → no effect.
   - the manifest parses with the new permissions and a `role` action.
   Run it the usual way (copy into `serein-src/crates/extensions/tests/`, `cargo test -p
   extensions --test vencord_toggles`, then delete the copy so it never ends up in the patch).
8. **Install:** you re-import `plugins\packages\vencord-tweaks.serein-extension` (Settings >
   Extensions > Import package…), turn on the two new permission switches, Enable.

What I can test: the build, clippy, the host-runtime tests above. What I can't: actually
right-clicking a role in your live Serein. That's for you to try (any server profile with a
colored role).

## Option B (only if you want it): a mod, for one click and member-list headers

Instead of (or in addition to) the plugin action:
- New interface tweak `RoleContext` (`role_context`) in `crates/extensions/src/lib.rs` (enum +
  `ALL`) and `extensions/sdk/src/interface_tweaks.rs`; logic in `crates/ui/src/mods.rs`.
- Hooks: in `profiles.rs` `role_chips`, make the chip menu open when the tweak is on, and add a
  built-in "Copy Role Color" (and "Copy Role ID") that copies at once, with no Apply.
  Optionally in `lib.rs` at the member-list role group header (`MemberSlot::Group`), make the
  header right-clickable with the same menu, the other place Vencord has it.
- Vencord Tweaks' BetterRoleContext checkbox then maps to that tweak ("needs the Serein Mods
  build" on official Serein), and the plugin action/permissions from Option A are dropped.
- Cost: about 4–6 hook lines in two more upstream files (`profiles.rs` is new to the patch;
  `lib.rs` already has the PlatformIndicators hook), so Serein updates are more likely to break
  the patch. Needs the patch fixed first (above), a Serein rebuild (several minutes plus linking,
  longer if much changed) and the updater with `-Force` to install.

## Questions for you

1. Option A (plugin, works now, one Apply click) or Option B (mod, one click, also member-list
   headers)? My recommendation: **A**. It's the cheapest and survives Serein updates without
   touching the patch.
2. Add "Copy Role ID" to the same menu? It's cheap, but Serein already has it in Server
   Settings › Roles.
3. OK to restore `patches\0001-serein-mods.patch` from your current source first?
