# Plan: add ShowMeYourName to Serein Mods

Status: **plan only. Nothing in `G:\ai\DISCORD` has been changed, built or run.**

## Goal

In chat message headers, show a person's account username next to the name Serein shows
(server nickname, friend nickname or display name), the way Vencord's ShowMeYourName does.
It can be switched on and off from **Vencord Tweaks > Choose Vencord plugins**, like
PlatformIndicators and CallTimer.

## What I found (read-only)

- **ShowMeYourName can't be a plugin.** `vencord-on-serein-report.md` lists it as 🔴 (needs
  Serein Rust changes). It has to be a Serein Mods patch, the same way PlatformIndicators and
  CallTimer are: code in `crates/ui/src/mods.rs`, a few small hooks, and a new `InterfaceTweak`.
- **Vencord's behaviour** (`src/plugins/showMeYourName/index.tsx` in the Vencord checkout):
  - The default mode is "Username then nickname": `username (Nickname)`. The username uses the
    normal name colour. The nickname is muted and in brackets.
  - The other modes are nick-then-username, username only and nickname only. Options cover
    friend nicknames, display names in place of usernames, and reply previews (off by default).
  - When the username and nickname match (ignoring case), only one name is shown.
  - Vencord's "nick" falls back to the display name, so it also applies to people with no
    server nickname whose display name differs from their username.
- **Where Serein draws author names:** `crates/ui/src/timeline.rs`. Two call sites matter, and
  both call `crate::account_badge::name(..., state.message_author_name(message), ..., trailing)`:
  - the cozy header (around line 4401–4419, `trailing = 48.0 + tag_trailing`)
  - the compact header (around line 4279–4296, `trailing = server_tag.map_or(0.0, tag_width)`).
    It sits in a narrow column: `compact_author_width` is 72–150 px.

  Other places use `message_author_name` but are not chat headers, and Vencord leaves them
  alone by default: the reply preview (around line 4023), the thread card or starter row (797,
  972), `archives.rs`, `typing.rs` and notifications.
- **Data:**
  - `model::User.name` is the display name (`global_name` or the username).
  - `model::User.username: Option<Box<str>>` is the account handle. It's `#[serde(skip)]`, so
    authors loaded from the local message cache at startup can have `None`.
  - `crate::profiles::known_username(state, id)` already provides a fallback: a cached profile,
    then friends, then pending requests.
  - `State::message_author_name` already picks a nickname the same way Discord does.
- **Tweak plumbing:**
  - `InterfaceTweak` uses `#[serde(rename_all = "snake_case")]`, so the new variant's wire name
    is `show_me_your_name`.
  - It must be added to the enum and to `ALL` in `crates/extensions/src/lib.rs`, and to the enum
    in `extensions/sdk/src/interface_tweaks.rs`. The host advertises `ALL` through `HostInfo`
    (`discovery.rs`).
  - The Vencord Tweaks bundle only requests tweaks the host lists, so an official Serein just
    shows "(needs the Serein Mods build)".
- **⚠ Your current mods are not saved as a patch.**
  - `serein-mods\patches\` is **empty**: there is no `0001-serein-mods.patch`.
  - The PlatformIndicators and CallTimer work exists only as uncommitted changes in
    `serein-src`. That's 6 modified files plus the untracked `crates/ui/src/mods.rs`.
  - `Update-Serein.ps1` runs `git checkout --force <tag>` and `git clean -fdq` before applying
    patches. **The next update run would delete `mods.rs`, revert the hooks and build Serein
    without any mods.** Saving the patch is step 1 below.
- **A build is running right now:** `cargo` started at 2:17 PM and is writing
  `logs\build-v1.0.0-nightly.20261205.116.log`. Also, `mods.rs` was last modified at 2:24 PM,
  after that build started. Editing `serein-src` while cargo is compiling it could give a
  half-modified build, so nothing should be edited until that build has finished and its
  result is known.

## Design (what the user will see)

Default, following Vencord's default "Username then nickname":

```
cozy:     jdoe123 (John)            ← "jdoe123" in role colour, "(John)" muted
compact:  same, or just "John" when the column is too narrow (see below)
```

Rules, matching Vencord:
1. Off unless the `ShowMeYourName` tweak is on.
2. No change for webhooks (their "username" means nothing) or system messages.
3. Username = `message.author.username`, falling back to `profiles::known_username`. If neither
   is known (for example cached messages right after startup), no change.
4. Nickname = what Serein shows today (`state.message_author_name`), so Serein's own friend and
   server nickname order stays the same.
5. If the username equals the nickname ignoring case, no change.
6. **Fitting:** the suffix is shown only if the main name still gets at least 48 px, the same
   rule Serein uses to drop server tags. Otherwise it falls back to Serein's normal name and puts
   the username in the name's hover text, so neither name is lost. This mostly affects the
   compact layout.
7. The suffix is not selectable or clickable. Clicking the name still opens the profile. Its
   rectangle is added to the row's selection surface (`surface.keep`) like the server tag.
8. Header rows keep their fixed height (`MESSAGE_LINE`), so no layout-cache keys change.

Not ported (same as Vencord's defaults, or not possible yet):
- No change to reply previews, thread cards, typing text or notifications.
- No mode picker or "display names instead of usernames" option in the first version (see
  question 1).

## Steps

### 0. Wait
Let the running cargo build finish (and the install, if the updater started it). Check
`logs\build-v1.0.0-nightly.20261205.116.log`, and check that no `cargo` or `rustc` processes
are left. Ask you to confirm before going further.

### 1. Save the current mods as a patch (before touching any code)
In `G:\ai\DISCORD\serein-src`:
```
git add -N crates/ui/src/mods.rs
git diff > ..\serein-mods\patches\0001-serein-mods.patch
```
Then check that the patch lists the 7 files: `updater.rs`, `extensions/src/lib.rs`,
`categories.rs`, `ui/src/lib.rs`, `voice.rs`, `sdk/interface_tweaks.rs` and the new `mods.rs`.
If the change to `mods.rs` at 2:24 PM was something you were still working on, check with you
first. This step protects the existing mods on its own, even if ShowMeYourName is dropped.

### 2. Add the tweak (2 files, 6 lines)
- `crates/extensions/src/lib.rs`: add
  `/// Serein Mods (ShowMeYourName): account usernames next to names in chat. ShowMeYourName,`
  after `CallTimer`, and add `Self::ShowMeYourName,` to `ALL`.
- `extensions/sdk/src/interface_tweaks.rs`: the same variant, after `CallTimer`.

### 3. Add the feature code to `crates/ui/src/mods.rs` (new code only)
```rust
/// ShowMeYourName: what a message header shows for its author.
pub(crate) struct AuthorName<'a> {
    pub name: Cow<'a, str>,          // passed to account_badge::name
    suffix: Option<(String, f32)>,   // muted "(Nickname)" and its width incl. gap
    hover: Option<String>,           // username when the suffix didn't fit
}
impl AuthorName<'_> {
    pub fn trailing(&self) -> f32;               // extra width to reserve after the name
    pub fn paint_suffix(&self, ui, surface);     // muted label + surface.keep
    pub fn hover(&self, response) -> Response;   // on_hover_text(username) when needed
}
pub(crate) fn author_name<'a>(ui: &egui::Ui, state: &client_core::State,
    message: &'a model::Message, width_left: f32) -> AuthorName<'a>;

/// Pure decision, unit-tested: (nickname, username) -> (primary, suffix).
fn arrange<'a>(nick: &'a str, username: Option<&'a str>) -> (&'a str, Option<&'a str>);
```
- The suffix font is the header font size, regular weight, in `design::palette(ui).muted`.
- The width comes from `ui.painter().layout_no_wrap`, the same way `timeline.rs` measures the
  time and the tag.
- Add `#[cfg(test)]` tests for `arrange`:
  - plain case
  - username equal to the nickname ignoring case
  - no username known
  - the webhook guard, in `author_name`.

### 4. Hook it into the two chat headers (`crates/ui/src/timeline.rs`, about 3 lines per site)
At each of the two sites:
1. Compute `let shown = crate::mods::author_name(ui, state, message, <the width the name has>);`
2. Pass `&shown.name` instead of `state.message_author_name(message)`.
3. Add `+ shown.trailing()` to the existing `trailing` argument.
4. Right after `surface.keep(&author);`, call `shown.paint_suffix(ui, &mut surface);`. That's
   before the server tag, so the order is name, (nickname), tag, time.
5. Chain `shown.hover(...)` onto the author response for the fallback tooltip.

Like the existing hooks, there's no logic in `timeline.rs`. Everything else stays in `mods.rs`,
which keeps the patch easy to re-apply on new releases.

### 5. Refresh the patch
Run the same commands as step 1. `0001-serein-mods.patch` then contains all three mods.

### 6. Vencord Tweaks plugin
Edit `serein-mods\plugins\generate.py`, not the generated `lib.rs`:
- Add a feature next to PlatformIndicators and CallTimer:
  ```
  ("show-me-your-name", "ShowMeYourName",
   "Vencord: Display usernames next to nicks, or no nicks at all\n\nOn Serein: Chat messages "
   "show the account username, with the server or friend nickname after it in brackets. "
   "Needs the Serein Mods build; reply previews and Vencord's display options aren't included.",
   ["ShowMeYourName"]),
  ```
- Change "17" to "18" and add ShowMeYourName to the `description.txt` and README strings in
  `generate.py`. Also mention it next to "CallTimer and PlatformIndicators need the Serein Mods
  build".
- Bump `VERSION` from `1.2.0` to `1.3.0` so the extension can be updated in place.

Then update `plugins\tests\vencord_toggles.rs`:
- Add `"show_me_your_name"` to both modded lists.
- `modded == 2` becomes `modded == 3`.
- The checkbox count goes from 17 to 18.

New features start switched on, because the bundle only stores the ones you turned off.

### 7. Build (only after you say go)
1. `.\Update-Serein.ps1 -Force -NoInstall`
   - It re-checks out the tag, applies the refreshed patch and builds. This also proves the
     patch applies cleanly from scratch.
   - With thin LTO the rebuild should be well under the first build's time.
2. If it passes, run `cargo test -p ui mods`. Optionally also run `cargo test -p extensions`,
   because the SDK and host enums have to stay in sync.
3. Rebuild the plugins:
   - `python plugins\generate.py`
   - then `cargo build --release --target wasm32-unknown-unknown` in `plugins\`, inside a
     Visual Studio build environment
   - then pack `vencord-tweaks` with `serein-src\extensions\pack.py`
   - Run the `vencord_toggles` test with `TOGGLE_PACKAGES` pointing at `plugins\packages`.
4. Install with `.\Update-Serein.ps1 -Force`. It waits for Serein to close, backs up the
   current exe and installs the new one.
5. In Serein, go to Settings > Extensions, update Vencord Tweaks to 1.3.0 and check that
   ShowMeYourName is ticked.

### 8. Check in the app
- In a server where someone has a nickname, the header reads `username (Nick)`.
- Someone with no nickname whose display name equals their username shows one name.
- Webhooks, bots and system messages behave sensibly.
- In compact mode with a narrow window, it falls back to the nickname plus the username tooltip.
- The text selection drag still works across the header.
- Unticking ShowMeYourName and pressing Save turns it off straight away.

### 9. Docs
- `serein-mods\README.md`: add a ShowMeYourName row to "What the mods add", and change
  "17 Vencord features" to 18.
- Optionally move showMeYourName from 🔴 to "done via Serein Mods" in
  `vencord-on-serein-report.md`.

## Rollback
- Anything in `serein-src`: `.\Update-Serein.ps1 -Force` rebuilds from the saved patch. To drop
  only ShowMeYourName, rebuild from the step-1 copy of the patch (kept as
  `0001-serein-mods.patch.bak` until the build checks out).
- An installed build that misbehaves: `backups\serein-previous.exe`, or
  `.\Update-Serein.ps1 -Restore` for the official build.

## Questions for you before I start
1. **Order.** Vencord's default is `username (Nickname)`. You said "usernames next to their
   nicknames", which could also mean `Nickname (username)`. I'd use Vencord's default unless
   you prefer the other. Adding a "Display" dropdown with both orders to the Vencord Tweaks
   panel is possible later: a second tweak variant plus a select, like the forum options.
2. **Step 1 is urgent on its own.** May I save your current mods to
   `patches\0001-serein-mods.patch` first, even before the rest? Right now the next updater run
   would silently throw PlatformIndicators and CallTimer away.
3. Was the 2:24 PM change to `mods.rs` yours, and is it finished? I'll build on top of whatever
   is there.
