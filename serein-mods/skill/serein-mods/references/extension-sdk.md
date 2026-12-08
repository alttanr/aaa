# What a Serein plugin can and can't do

Source of truth: `serein-src/docs/extensions.md` (capability table), `docs/extension-sdk-*.md`,
`extensions/sdk/src/`. Check it there when this summary is not enough; Serein adds capabilities
often.

## Shape

- Manifest (`manifest.json`): `id`, `name`, `version`, `author`, `license`, `source` (must be an
  https URL), `kind: "plugin"`, `capabilities`, `actions` (≤ 16). Action ids: lowercase, digits,
  hyphens. One action per surface for `activation`, `message_event`, `app_event`, `tick`, `draft`.
- Surfaces: `activation` (runs when enabled / account loads), `panel` (buttons in the plugin's
  settings window), `composer`, `message`, `user` / `channel` / `server` / `role` context menus,
  `message_event`, `app_event`, `tick`, `draft`.
- Every invocation is a fresh Wasm instance. Persist with the `storage` capability (one string,
  1 MiB). Input JSON includes `host` (`HostInfo`: `interface_tweaks` names the host supports).
- Output: `panel` (native elements: text, heading, separator, row, button, text_input, checkbox,
  select, slider; ≤ 64 elements), `storage`, `replacement` (composer), `interface_tweaks`
  (activation/panel only), and at most one `effects` entry (needs Apply from the user).

## Useful capabilities

| Capability | Gives |
|---|---|
| `interface_tweaks` | Switch host tweaks on/off (Vencord Tweaks uses this) |
| `storage` | Remember settings |
| `context_menus` | Actions on user/channel/server/role menus; input has `menu_target` (role includes name + color) |
| `clipboard_write` | `HostEffect::CopyText` (Apply) |
| `guild_directory`, `channel_directory` | Loaded server names/icons, channels (no fetch) |
| `voice_state` | Current call + roster of voice users across visible channels |
| `presence`, `members`, `relationships` | Loaded statuses (no device info), members, friends |
| `account_control` | Own presence incl. `share_game_activity`; propose `SetActivitySharing` |
| `composer` | Read the draft, propose a replacement |
| `navigation`, `external_navigation` | Propose opening channels / https URLs |
| `message_events`, `app_events` + `data_events` | React to changes (cannot show notices from events) |

## Cannot

Draw custom UI or overlays, make network requests, read files or media bytes, know wall-clock
time (no clock: `tick_ms` is time since enable), act without Apply except tweaks and the
preview `background_effects` notification/mute changes. Anything needing those is a mod.

## Existing tweaks (Serein + Serein Mods)

`static_typing_indicator, plain_profiles, expanded_roles, hidden_request_counts,
one_ping_per_direct_message, hidden_blocked_messages, hidden_profile_notes, large_stream_preview,
double_click_reply_edit, single_open_folder, forum_list_view, forum_gallery_view,
forum_sort_by_activity, forum_sort_by_creation, silent_typing, typing_role_colors,
user_mention_role_colors, gif_favorites_first, direct_upload_button, clean_outgoing_links,
anonymous_upload_names, copy_emoji_markup, reverse_image_search` + mods: `platform_indicators,
call_timer, relationship_notifier, better_sessions, spotify_controls, spotify_share_commands,
decor, voice_messages`. Re-check the enum; upstream adds
more.
