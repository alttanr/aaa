//! Role icons beside member names (Serein Mods): the member's highest role that has one.
use crate::State;
use model::{Id, permissions as p, role_icons::Shown};

impl State {
	/// Icon of the highest role carrying one among `member_roles` in `guild`; `@everyone` and
	/// roles the server no longer lists are ignored.
	pub fn role_icon(&self, guild: Id, member_roles: &[Id]) -> Option<Shown> {
		if member_roles.is_empty() || member_roles.len() > p::MAX_MEMBER_ROLES {
			return None;
		}
		let roles = self.guild_roles(guild)?;
		model::role_icons::with(|icons| {
			let mut best: Option<(&p::Role, &model::role_icons::Icon)> = None;
			for id in member_roles.iter().filter(|id| **id != guild) {
				let Some(icon) = icons.get(id) else {
					continue;
				};
				let Some(role) = roles.iter().find(|role| role.id == *id) else {
					continue;
				};
				if best.is_none_or(|(top, _)| role.cmp_hierarchy(top).is_gt()) {
					best = Some((role, icon));
				}
			}
			best.map(|(role, icon)| Shown {
				role: role.id,
				name: role.name.clone(),
				icon: icon.clone(),
			})
		})
	}
	/// A member list row's role icon.
	pub fn member_role_icon(&self, guild: Id, member: &model::Member) -> Option<Shown> {
		self.role_icon(guild, &member.roles)
	}
	/// A message author's role icon, from the same roles [`Self::message_author_colors`] uses.
	pub fn message_author_role_icon(&self, message: &model::Message) -> Option<Shown> {
		if message.author.webhook {
			return None;
		}
		let guild = self.channel(message.channel)?.guild?;
		let roles = self
			.live_member_roles(guild, message.channel, message.author.id)
			.filter(|roles| !roles.is_empty())
			.unwrap_or(message.author_roles.as_slice());
		self.role_icon(guild, roles)
	}
}

#[cfg(test)]
mod tests {
	use crate::State;
	use model::{Id, permissions as p, role_icons::Icon};

	fn role(id: u64, position: i32) -> p::Role {
		p::Role {
			id: Id(id),
			bits: 0,
			name: format!("role {id}"),
			color: 0,
			secondary_color: None,
			tertiary_color: None,
			position,
			hoist: false,
			managed: false,
		}
	}

	#[test]
	fn the_highest_role_with_an_icon_is_shown() {
		let guild = Id(930_000);
		let mut state = State::default();
		state.permissions.guilds.insert(
			guild,
			p::Guild {
				id: guild,
				owner: None,
				roles: Some(vec![
					role(930_000, 0),
					role(930_001, 1),
					role(930_002, 5),
					role(930_003, 9),
					role(930_004, 7),
				]),
				member: None,
			},
		);
		let hash = "0123456789abcdef0123456789abcdef";
		// `@everyone` never shows an icon, even if one is recorded for it.
		model::role_icons::record(guild, Some(hash), None);
		model::role_icons::record(Id(930_001), None, Some("🔥"));
		model::role_icons::record(Id(930_002), Some(hash), None);
		model::role_icons::record(Id(930_004), None, Some("⭐"));
		// 930003 ranks highest but has no icon.
		let shown = state
			.role_icon(guild, &[guild, Id(930_001), Id(930_002), Id(930_003)])
			.unwrap();
		assert_eq!(shown.role, Id(930_002));
		assert_eq!(shown.name, "role 930002");
		assert_eq!(shown.icon, Icon::Image(hash.into()));
		assert_eq!(state.role_icon(guild, &[guild, Id(930_003)]), None);
		assert_eq!(
			state
				.role_icon(guild, &[Id(930_001), Id(930_004)])
				.map(|shown| shown.role),
			Some(Id(930_004))
		);
		// Roles the server does not list, and other servers, show nothing.
		model::role_icons::record(Id(930_009), None, Some("🔥"));
		assert_eq!(state.role_icon(guild, &[Id(930_009)]), None);
		assert_eq!(state.role_icon(Id(930_100), &[Id(930_001)]), None);
	}
}
