use serde::{Deserialize, Serialize};

/// Host-defined interface behavior an activation or panel action may switch on for the whole
/// client. Requires the `interface_tweaks` capability; check `HostInfo::supports_tweak` first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceTweak {
	/// Typing indicators show still dots instead of animating.
	StaticTypingIndicator,
	/// Profiles use the client's colors instead of the member's profile theme.
	PlainProfiles,
	/// A member's roles show in full instead of collapsing into a `+N` chip.
	ExpandedRoles,
	/// Pending friend and message request counts stay off the Home button, the Pending tab
	/// and the message-request list.
	HiddenRequestCounts,
	/// A direct or group conversation alerts once until it is read, instead of for every
	/// message.
	OnePingPerDirectMessage,
	/// Messages from users you blocked are left out of conversations.
	HiddenBlockedMessages,
	/// Profiles leave out your private note about the member; the user menu still edits it.
	HiddenProfileNotes,
	/// The stream preview shown on hovering a live participant is twice as large, up to the
	/// preview image's own resolution.
	LargeStreamPreview,
	/// Double-clicking a message's blank space edits your own message or replies to someone
	/// else's, in place of the double-click reaction.
	DoubleClickReplyEdit,
	/// Close the other expanded server folders when a folder is toggled and several remain open.
	SingleOpenFolder,
	/// Opens forums in list view; takes precedence over `ForumGalleryView`.
	ForumListView,
	/// Opens forums in gallery view.
	ForumGalleryView,
	/// Opens forums ordered by recent activity; takes precedence over `ForumSortByCreation`.
	ForumSortByActivity,
	/// Opens forums ordered by newest post.
	ForumSortByCreation,
	/// Draft edits do not broadcast an outbound typing indicator.
	SilentTyping,
	/// Color names in the typing indicator by their current highest colored role.
	TypingRoleColors,
	/// User mentions take the mentioned member's highest colored role when known.
	UserMentionRoleColors,
	/// The composer GIF button starts a fresh browse on saved GIFs.
	GifFavoritesFirst,
	/// Primary-clicking the composer attachment button chooses files; right-click and keyboard
	/// activation open its menu.
	DirectUploadButton,
	/// Links in messages you send lose known tracking parameters (such as `utm_*`, `fbclid`
	/// or `si`) just before sending; the rest of the text is unchanged.
	CleanOutgoingLinks,
	/// Files you attach are renamed to a random name that keeps the extension.
	AnonymousUploadNames,
	/// Emoji picker cells and reaction chips gain a context-menu entry that copies the emoji
	/// as message markup, such as `<:name:id>` for a custom emoji.
	CopyEmojiMarkup,
	/// Image context menus gain "Search image with" entries that open a reverse image search
	/// for the image's public link in the browser.
	ReverseImageSearch,
	/// Serein Mods (PlatformIndicators): device icons after names in member and DM lists.
	PlatformIndicators,
	/// Serein Mods (CallTimer): how long you have been in the current call.
	CallTimer,
	/// Serein Mods (RelationshipNotifier): alert when a friend, server or group removes you.
	RelationshipNotifier,
	/// Serein Mods (BetterSessions): device list window and new-login alerts.
	BetterSessions,
	/// Serein Mods (SpotifyControls): player above the account panel.
	SpotifyControls,
	/// Serein Mods (SpotifyShareCommands): /track, /album and /artist.
	SpotifyShareCommands,
	/// Serein Mods (Decor): Decor avatar decorations.
	Decor,
	/// Serein Mods (VoiceMessages): record and send voice messages.
	VoiceMessages,
	/// Serein Mods (ShowHiddenChannels): list channels you cannot open, with a lock.
	ShowHiddenChannels,
	/// Serein Mods: marks a host that draws `Element::PluginCard`; requesting it changes nothing.
	PluginCards,
}

/// Activation or panel output that sets the plugin's interface tweaks, preserving `Output`
/// struct literals. `None` keeps the current set; `Some` replaces it, and an empty list turns
/// the plugin's tweaks off. List each tweak once; the host keeps a tweak on while any enabled
/// plugin requests it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceTweaksOutput {
	#[serde(flatten)]
	pub output: crate::Output,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub interface_tweaks: Option<Vec<InterfaceTweak>>,
}

/// Message- or app-event output that applies one allowed notification or mute change without
/// an Apply button, preserving `Output` struct literals. Requires the `background_effects`
/// capability and the action's own capability; only `HostEffect::AppAction` with
/// `SetServerNotifications`, `SetChannelMute`, `SetChannelNotifications`, `SetGuildHideMuted`
/// or `SetConversationMuted` is accepted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundEffectsOutput {
	#[serde(flatten)]
	pub output: crate::Output,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub background_effects: Vec<crate::HostEffect>,
}
