# Vencord plugins on Serein: compatibility report

Checked against the current `main` of [Vendicated/Vencord](https://github.com/Vendicated/Vencord)
(168 plugins) and [ViceVerse-cz/Serein](https://github.com/ViceVerse-cz/Serein) on 2026-12-06.

## Why Vencord itself can't run on Serein

Vencord is JavaScript injected into Discord's own web app. Almost every plugin works by
rewriting Discord's bundled code and React components as they load ("patches").

Serein is a native Rust app drawn with egui/wgpu. It talks to Discord's servers directly
and never loads Discord's web app, so there is no code for Vencord to patch. It has no
JavaScript engine either. The only browser it uses is a temporary login window.

Serein has its own plugin system: Rust compiled to WebAssembly, run in a sandbox. A plugin
can only read the data and propose the actions its granted permissions allow, and most
actions wait for the user to click **Apply**. Plugins can't draw their own UI, make network
requests or read files. So "making a Vencord plugin work on Serein" always means rewriting
it, and only when Serein offers the permissions it needs.

## Summary

| | Status | Count |
|---|---|---|
| ✅ | Already ported. Install it from Serein's Settings > Extensions catalog | 13 |
| 🟢 | Already built into Serein, no plugin needed | 15 |
| 🔘 | Serein already has the feature as a built-in tweak; only a ~30-line toggle plugin is missing | 15 |
| 🟡 | Can be written as a new Serein plugin today (with the limits noted) | 9 |
| 🟠 | Only part of it can be ported; the rest needs Serein changes | 11 |
| 🔴 | Needs new code in Serein's Rust app (no plugin permission covers it) | 78 |
| ⛔ | Doesn't apply to Serein (web/Electron/devtools/Vencord internals) or can't exist | 27 |
| | **Total** | **168** |

About 52 of the 168 (✅ 🟢 🔘 🟡) are already available on Serein or can be added without
touching Serein's own code. Most of the 🔴 group changes how chat, profiles or the sidebar
look or behave, which only Serein's Rust code can do.

---

## ✅ Already ported (13)

Serein's catalog ships rewrites of these. They're installed and enabled from
**Settings > Extensions**.

| Vencord plugin | Serein package | Differences |
|---|---|---|
| anonymiseFileNames | Anonymise File Names | Same behavior |
| characterCounter | Offline Composer Tools | You run it on demand; no live counter |
| clearURLs | ClearURLs | Same behavior: cleans links as you send |
| copyEmojiMarkdown | Copy Emoji Markdown | Context-menu copy in the emoji picker and reactions |
| customCommands | Text Commands | Up to 8 saved tags |
| customRPC | Custom Rich Presence | Preview SDK; needs a recent Serein build |
| messageLogger | Message delete protector | Keeps deleted messages for the session only; no edit history; nothing saved to disk |
| replaceGoogleSearch | External Search Tools | Opens the search in your browser |
| reverseImageSearch | Reverse Image Search | Google Lens, Bing, Yandex, TinEye, SauceNAO |
| textReplace | Text Commands | Up to 8 rules; you run it on the draft (with Apply), not automatically on send |
| translate | External Search Tools | Opens the translator in your browser; no inline translation |
| unindent | Offline Composer Tools | Run on demand |
| viewRaw | ViewRaw — safe message view | Message text and IDs only, not the full raw object |

## 🟢 Built into Serein already (15)

| Vencord plugin | Serein equivalent |
|---|---|
| alwaysTrust | Turn off **Confirm before opening links** in reading settings |
| arRPC.web | Serein has its own Discord IPC and WebSocket RPC servers |
| clientTheme | Theme shop and declarative themes with color presets |
| directFileDownload | Native Download with a save dialog |
| expressionManager | Native sticker manager and emoji editing in server settings |
| fakeNitro | Partial: emoji and stickers you can't use are sent as image links automatically. No stream-quality unlocks |
| imageZoom | Full-window image viewer with scroll zoom (no magnifier lens) |
| messageLinkEmbeds | Serein renders message links natively |
| musicRichPresence | Run any external music RPC app (Last.fm, etc.); Serein's built-in IPC server picks it up |
| noSystemBadge | Unread badge toggle in notification settings |
| notificationVolume | Notification sound volume setting |
| showConnections | Profile cards already show connections |
| unlockedAvatarZoom | Image viewer zooms past the file's size |
| viewIcons | Avatars open in the image viewer (other icons may not) |
| voiceDownload | Media save/copy context menus (not checked for voice messages specifically) |

## 🔘 Built-in tweak, toggle plugin missing (15)

Serein's app already implements these. A plugin just has to switch the tweak on through the
`interface_tweaks` permission, the same way the ClearURLs package does. Nobody has published
those toggle plugins yet. They're the easiest wins: copy `extensions/plugins/clear-urls`,
change the tweak name, build and package it.

| Vencord plugin | Serein tweak | Covers |
|---|---|---|
| alwaysExpandRoles | `expanded_roles` | Full |
| betterFolders | `single_open_folder` | Only the "close other folders" option, no folder sidebar |
| betterGifPicker | `gif_favorites_first` | Full |
| betterUploadButton | `direct_upload_button` | Full |
| biggerStreamPreview | `large_stream_preview` | Full |
| messageClickActions | `double_click_reply_edit` | Double-click to reply/edit; no click-to-delete |
| noBlockedMessages | `hidden_blocked_messages` | Full |
| noPendingCount | `hidden_request_counts` | Full |
| noProfileThemes | `plain_profiles` | Full |
| noTypingAnimation | `static_typing_indicator` | Full |
| onePingPerDM | `one_ping_per_direct_message` | Full |
| overrideForumDefaults | `forum_list_view` / `forum_gallery_view` / `forum_sort_by_activity` / `forum_sort_by_creation` | Full |
| roleColorEverywhere | `user_mention_role_colors` + `typing_role_colors` | Mentions and typing only (not member list, voice or reactions) |
| silentTyping | `silent_typing` | Full |
| typingTweaks | `typing_role_colors` | Role colors only, no avatars |

Serein also has a `hidden_profile_notes` tweak with no Vencord counterpart.

## 🟡 Portable with today's plugin system (9)

| Vencord plugin | How it would work on Serein | Limits |
|---|---|---|
| betterRoleContext | Role context-menu entry that copies the role color | No role-icon view or quick edit |
| copyUserURLs | User context-menu entry that copies `https://discord.com/users/<id>` | Clipboard write needs Apply |
| gameActivityToggle | Panel button that proposes turning activity sharing on or off | Needs Apply; no title-bar button |
| loadingQuotes | Puts a random quote on the connecting screen | Changes when the plugin activates, not on every load |
| newGuildSettings | Background effect that mutes a newly joined server / suppresses @everyone | Uses the preview `background_effects` permission; whether a "joined server" event reaches plugins is unverified |
| previewMessage | Composer action that shows the draft in a panel | Plain text, not fully rendered markdown |
| sendTimestamps | Composer action that rewrites times in the draft as `<t:…>` timestamps | Needs Apply. You may need to set your UTC offset in the plugin |
| serverInfo | Server context-menu panel: name, ID, creation date (from the ID), icon, loaded channels | No owner, member counts or features |
| userVoiceShow | User context-menu panel showing which voice channel they're in | Only voice channels you can see |

## 🟠 Partial port only (11)

| Vencord plugin | What a plugin can do | What's missing |
|---|---|---|
| autoDndWhilePlaying | Propose switching to Do Not Disturb | Every change needs Apply; can't be automatic |
| imageLink | Serein's "media links" reading setting may cover it | Unverified |
| jumpToTop | Navigate to a message by ID | The oldest message usually isn't loaded, so the plugin has no ID to jump to |
| keepCurrentChannel | — | Unverified whether Serein already reopens your last channel |
| memberCount | Count loaded members (up to 100) | Total and online counts aren't given to plugins |
| pauseInvitesForever | Server settings proposals | Unverified whether "pause invites" is one of them |
| permissionsViewer | Show the permission decisions for the selected channel and members' role labels | No per-role permission breakdown |
| quickMention | — | A message action can't insert text into the composer |
| readAllNotificationsButton | Mark servers read | One Apply per server (plugins can propose one action at a time) |
| relationshipNotifier | Panel listing friends/servers lost since you last checked | Can't notify you in the background |
| volumeBooster | Audio settings expose local playback gain | Unclear whether gain can go past 200% or be set per user |

## 🔴 Needs changes to Serein's Rust code (78)

No plugin permission covers these. Each one needs new code in Serein itself, usually a new
tweak or a new kind of data or action exposed to plugins. Plugins that need network access
are marked †: plugins can't make network requests, so Serein would have to fetch the data.

accountPanelServerProfile · addAttachments · alwaysAnimate · betterGifAltText ·
betterRoleDot · betterSearch · betterSessions · blurNsfw · callTimer · colorSighted ·
copyFileContents · customIdle · dearrow † · decor † · disableCallIdle ·
dontRoundMyTimestamps · editUsers · fakeProfileThemes · favEmojiFirst · fixImagesQuality ·
forceOwnerCrown · friendInvites · fullSearchContext · gifPaste · gifProviderSwitcher ·
greetStickerPicker · hideAttachments · iLoveSpam · ignoreActivities · imageFilename ·
implicitRelationships · ircColors · mentionAvatars · messageLatency · moreQuickReactions ·
mutedServersActivityBadge · mutualGroupDMs · noMosaic · noReplyMention · noServerEmojis ·
noUnblockToJump · oneko · openInApp · petpet † · pictureInPicture · pinDms ·
plainFolderIcon · platformIndicators · quickReply · replyTimestamp · revealAllSpoilers ·
reviewDB † · secretRingTone · serverListIndicators · shikiCodeblocks ·
showAllMessageButtons · showHiddenChannels · showHiddenThings · showMeYourName ·
showTimeoutDuration · silentMessageToggle · sortFriendRequests · spotifyControls † ·
spotifyShareCommands · stickerPaste · streamerModeOnStream · superReactionTweaks ·
typingIndicator · unsuppressEmbeds · userMessagesPronouns · usrbg † · validReply ·
validUser · vcDoubleClick · vcNarrator · voiceMessages · whoReacted · xsOverlay †

Popular ones and why they're blocked:

- **platformIndicators**: plugins only get status strings, not which devices someone is on.
- **showHiddenChannels**: Serein's channel list filters these out; plugins can't add rows to the normal sidebar.
- **typingIndicator**: plugins can read who's typing in the open channel, but can't draw on the channel list.
- **whoReacted**: plugins get reaction counts, not who reacted.
- **shikiCodeblocks / oneko / petpet**: plugins can't draw their own graphics.
- **silentMessageToggle**: sending with the "silent" flag isn't one of the actions plugins can propose.
- **pinDms**: the DM list is drawn by Serein. The `interface_ui` permission can replace a whole pane, but rebuilding the DM list just to pin chats isn't realistic.

## ⛔ Doesn't apply or can't exist (27)

| Plugins | Why |
|---|---|
| webContextMenus.web, webKeybinds.web, webPWA.browser, webScreenShare.browser, webScreenShareFixes.web, noDeepLinks.web | Fixes for Discord in a browser. Serein has native context menus, keybinds and screen share |
| betterYoutubeEmbeds.desktop, fixSpotifyEmbeds.desktop | Fix embedded web players, which Serein doesn't use |
| consoleJanitor, consoleShortcuts, devCompanion.dev, f8break, noDevtoolsWarning, reactErrorDecoder, startupTimings, crashHandler | Tools for Discord's JavaScript console, React or Vencord development |
| experiments | Discord's internal experiment flags only exist in the official client |
| betterSettings, fixCodeblockGap, noOnboardingDelay, themeAttributes, noF1, noMaskedUrlPaste, noMiddleClickPaste | Fix quirks of Discord's own web UI and CSS that Serein doesn't have (Serein themes are declarative, so CSS attributes don't apply) |
| permissionFreeWill | Disables a safety check in the official client's role editor; Serein's editor is its own code |
| vencordToolbox | Vencord's own menu. Serein has its Extensions panel |
| spotifyCrack | Gets around Spotify's premium checks; not something to port |

---

## If you want more later

1. **Easiest:** publish the 15 toggle plugins in the 🔘 group. Each one is the ClearURLs
   package with a different tweak name. No changes to Serein needed.
2. **Next:** write the 9 🟡 plugins with the SDK in `extensions/sdk`.
3. **Biggest:** the 🔴 group means changing Serein's Rust app (or asking its maintainers to add
   the tweak or permission). Under Serein's own rules, anything that sends data or changes
   Discord state goes through the user's Apply step.
