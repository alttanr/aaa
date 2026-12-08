# Plan: ShowMeYourName for Serein Mods

Status: **plan only**. Nothing has been edited, built or installed. Waiting for your go-ahead.

## What you'll get

In chat, every message header shows the person's **username next to their nickname**, the
way Vencord's ShowMeYourName does by default:

```
cool_dude42 (Dave the Server Nick)      12:31
```

The username is shown first, in the usual name colour and Nitro name style. The nickname
follows in grey, in brackets. If someone's nickname and username are the same (ignoring
case), only one name is shown. It's a new **ShowMeYourName** checkbox in Vencord Tweaks, with
an order picker:

- **Username then nickname**: Vencord's default, shown above.
- **Nickname then username**: `Dave the Server Nick (cool_dude42)`.

Turning the checkbox off gives you Serein's normal header back.

## Why this has to be a mod (layer 3)

- **Vencord's plugin** (`src/plugins/showMeYourName/index.tsx`): description *"Display
  usernames next to nicks, or no nicks at all"*. It patches Discord's message username
  component. Its settings are: mode (user-nick (default) / nick-user / user / nick), friend
  nicknames (DMs only (default) / always / fallback), display names in place of usernames
  (off), and also in reply previews (off).
- **`vencord-on-serein-report.md`** lists `showMeYourName` as 🔴 (needs Serein code).
- **Checked against the current source** (`v1.0.0-nightly.20261205.116`). Serein doesn't have
  it built in: no "username" text in `main.ftl` relates to message headers. There's no
  `InterfaceTweak` for it either. A plugin can't help, because plugins can't draw in the
  message list.
- **Serein already has the data**, so no new tracking or network code is needed:
  - `model::User::username` is filled from the gateway/API (`discord-protocol/src/lib.rs`
    `UserDto::into_model`).
  - `State::message_author_name` (`client-core/src/user_actions.rs:413`) already works out the
    nickname: server nick, then friend nickname, then display name.
  - `crate::profiles::known_username` (`ui/src/profiles.rs:932`) is a fallback for messages
    loaded from Serein's local cache. Those have no username, because Serein keeps usernames
    in memory only.

## ⚠ Before anything else: your existing mods aren't saved in a patch yet

`serein-mods\patches\` is **empty**. PlatformIndicators, CallTimer and "updater off" exist
only as uncommitted changes in `serein-src`: 6 modified files plus the untracked
`crates/ui/src/mods.rs`. `Update-Serein.ps1` runs `git checkout --force <tag>` and
`git clean -fd`, and then applies `patches\*.patch`. **Running the updater now would wipe
those mods and build plain Serein.** Step 1 below fixes this first. Until then, don't run
`Update Serein.cmd`.

(Also noticed: there's no `state.json` yet, and the last build log,
`logs\build-v1.0.0-nightly.20261205.116.log`, finished compiling in 7m 04s. The plan doesn't
depend on either.)

## Steps

### 1. Save the current mods as a patch (no source change)
```bash
cd /g/ai/DISCORD/serein-src
git add -N crates/ui/src/mods.rs
git diff > ../serein-mods/patches/0001-serein-mods.patch
```
Check the patch applies to a clean `v1.0.0-nightly.20261205.116` worktree with
`git apply --check`. Use a temporary `git worktree` so your live checkout isn't touched.

### 2. Add the tweaks (small hooks in upstream files)
Add two variants, each with a doc comment, after `CallTimer`:
- `crates/extensions/src/lib.rs`: in `enum InterfaceTweak` and in `InterfaceTweak::ALL`.
- `extensions/sdk/src/interface_tweaks.rs`: in `enum InterfaceTweak`.

| Variant | Wire name | Meaning |
|---|---|---|
| `ShowMeYourName` | `show_me_your_name` | Show username with nickname (username first) |
| `ShowMeYourNameNickFirst` | `show_me_your_name_nick_first` | Put the nickname first instead (only matters when `ShowMeYourName` is on) |

That's 3 lines in each enum and 2 in `ALL`. `HostInfo::current()` advertises `ALL`, so
Vencord Tweaks detects the modded build automatically.

### 3. Feature code in `crates/ui/src/mods.rs` (new code only goes here)
- `fn names(ctx, state, message) -> Option<(Cow<str>, Cow<str>)>` returns `(primary, suffix)`,
  or `None` when the feature should stay out of the way:
  - the tweak is off (`crate::interface_tweaks::on(ctx, InterfaceTweak::ShowMeYourName)`);
  - the author is a webhook (it has no real username);
  - no username is known (`message.author.username`, then
    `crate::profiles::known_username(state, id)`);
  - nickname == username, ignoring case (Vencord does the same).

  `nick = state.message_author_name(message)`. That keeps Serein's own server-nick /
  friend-nick / display-name order, so a display name counts as the "nick", just like
  Vencord. The order comes from `ShowMeYourNameNickFirst`.
- `pub(crate) fn author_name<'a>(ctx, state, &'a Message) -> Cow<'a, str>` returns the
  primary name, or `state.message_author_name(message)` unchanged when `names` is `None`.
- `pub(crate) fn author_suffix_width(ui, state, message) -> f32` returns the width to reserve
  for the gap and `(suffix)`. It's capped (about 40% of the row) so the main name always keeps
  a readable share, and it's 0 when hidden.
- `pub(crate) fn author_suffix(ui, state, message)` paints `(suffix)` in
  `design::palette(ui).muted` at a slightly smaller size. It shortens with "…" to the reserved
  width, and hovering shows the full text. No repaint requests (Serein idles at 0% CPU).
- Hover and tooltip text is plain English, with no Fluent keys (see `references/mods.md`).

### 4. Hook it into the message header (`crates/ui/src/timeline.rs`, upstream file)
Serein draws message headers in two places. The hooks are the same in both:

| Header | Where (current tag) | Changes |
|---|---|---|
| Compact mode | ~line 4278–4320 | `trailing` gets `+ crate::mods::author_suffix_width(ui, state, message)`; `state.message_author_name(message)` becomes `&crate::mods::author_name(ui.ctx(), state, message)`; after `surface.keep(&author);` add `crate::mods::author_suffix(ui, state, message);` (before the server tag) |
| Cozy mode | ~line 4399–4448 | the same three changes. `48.0 + tag_trailing` gets the width added |

That's about 6 touched lines in `timeline.rs`. Reply previews (~line 4023), thread or forum
cards (~797, ~972), notifications and the typing indicator stay unchanged, which matches
Vencord's default ("also in reply previews" is off).

### 5. Vencord Tweaks (`plugins/generate.py`, not the generated code)
- Add a `features` row:
  `("show-me-your-name", "ShowMeYourName", <about>, ["ShowMeYourName"])` with:
  > Vencord: Display usernames next to nicks, or no nicks at all
  >
  > On Serein: Message headers show the username next to the nickname, in the order chosen
  > below. Needs the Serein Mods build. Vencord's "username only", friend-nickname and
  > display-name options and reply previews aren't available.
- In `BUNDLE_RS`, copy how OverrideForumDefaults does it:
  - add a `nick_first: bool` setting;
  - add an `Element::Select` "Name order" (`Username then nickname` / `Nickname then
    username`) under the checkbox;
  - add `ShowMeYourNameNickFirst` in `Settings::tweaks` when it's chosen;
  - read it in `"save"`.

  A missing value keeps the saved choice, so older saved settings still load.
- Bump `VERSION` 1.2.0 → 1.3.0 so Serein offers it as an update. Update the "17 Vencord
  plugins" text in `description.txt` and `README.md` to 18 and add ShowMeYourName.
- **No new capabilities** (still `interface_tweaks` + `storage`), so there's no new
  permission to approve.
- On the official Serein the checkbox reads "ShowMeYourName (needs the Serein Mods build)" and
  is left out safely.
- `plugins/tests/vencord_toggles.rs`:
  - add `show_me_your_name` to the `modded` lists;
  - expect 18 checkboxes;
  - add a case: picking "Nickname then username" requests `ShowMeYourNameNickFirst`, but only
    on a host that lists it.

### 6. Build, test, refresh the patch, install (commands from `references/build-and-test.md`)
1. **Plugins:** `python generate.py`, `cargo fmt`, a wasm32 release build, `clippy -D
   warnings`, pack every package with `pack.py`, then validate with `catalog.validate`.
2. **Host-runtime tests:** copy `vencord_toggles.rs` into `serein-src/crates/extensions/tests/`
   and run `cargo test -p extensions --test vencord_toggles`. Then delete the copy. This runs
   against the modded host and should also pass against an unmodified checkout.
3. **Serein:** run `tools\build-serein.cmd` from PowerShell in the background. Only `ui`,
   `extensions` and the binary change, so expect several minutes plus linking, not a full
   rebuild. Fix any warning in the new code.
4. **Refresh the patch:**
   `git add -N crates/ui/src/mods.rs && git diff > ../serein-mods/patches/0001-serein-mods.patch`,
   then `git apply --check` it against a clean tag worktree.
5. **Install:** `Update-Serein.ps1 -Force`. It waits for you to close Serein and backs up the
   old exe; I won't force-close it. Then re-import
   `plugins\packages\vencord-tweaks.serein-extension` (Settings > Extensions > Import
   package…), open **Choose Vencord plugins**, and check that ShowMeYourName is ticked.
6. **Docs:**
   - `serein-mods\README.md`: a feature table row, and "18 Vencord features".
   - `vencord-on-serein-report.md`: move `showMeYourName` from 🔴 to "ported via Serein Mods"
     with its limits.
   - `skill/.../references/mods.md`: add the new hook to "Current hooks" so future updates know
     where to re-attach it.

Everything stays in `G:\ai\DISCORD`: no commits, no pushes.

## What will differ from Vencord (I'll say so in the plugin text too)

- Only **Username then nickname** and **Nickname then username** are offered. "Nickname only"
  is simply the feature turned off. "Username only" is left out to keep the hooks small, but
  it's easy to add if you want it.
- **Friend nicknames:** Serein's own rule decides (server nick first, then your friend
  nickname). Vencord's default instead uses friend nicknames only in DMs. "Use display names
  in place of usernames" isn't offered.
- **Reply previews, the typing indicator and mentions** stay as they are (Vencord's default
  also leaves reply previews alone).
- **Messages restored from Serein's cache** right after start-up may show only the nickname
  until the username is known from the live gateway, a loaded profile or your friends list.
  Serein deliberately doesn't save usernames to disk.
- **Bot and app accounts:** the grey part appears after the BOT/APP badge, not before it.
- I can test the generated plugin, the host-runtime tests and a successful build. I can't see
  it in a live chat; you'll need to check that one.

## Risk to future Serein updates

There are about 6 new hook lines in `timeline.rs`. Serein's message header changes fairly
often, so this is the hook most likely to make "0001-serein-mods.patch no longer fits" appear
after an update. If it does, the fix is re-attaching the same three calls to wherever the
header's `account_badge::name(...)` call moved.

## Questions before I start

1. Is **Username then nickname** (Vencord's default) the right default, or should the
   nickname come first?
2. Should I also do reply previews (Vencord's optional "inReplies")? That's one more hook.
