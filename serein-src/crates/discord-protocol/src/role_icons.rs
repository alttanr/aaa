//! Role icon fields (Serein Mods). Decoding them never fails, so an odd icon value can never
//! make a role (and with it the server's permissions) unreadable; it is only left out.
use serde::{
	Deserializer,
	de::{IgnoredAny, MapAccess, SeqAccess, Visitor},
};

/// Longer than any valid hash or emoji; such values are dropped before they are copied.
const MAX_TEXT: usize = 256;

/// A string, or `None` for null, an over-long string, or any other JSON type.
pub(crate) fn lenient_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
	struct Text;
	impl<'de> Visitor<'de> for Text {
		type Value = Option<String>;
		fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
			f.write_str("any value")
		}
		fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
			Ok((value.len() <= MAX_TEXT).then(|| value.to_owned()))
		}
		fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
			Ok(None)
		}
		fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
			Ok(None)
		}
		fn visit_some<S: Deserializer<'de>>(self, d: S) -> Result<Self::Value, S::Error> {
			d.deserialize_any(Text)
		}
		fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Self::Value, E> {
			Ok(None)
		}
		fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Self::Value, E> {
			Ok(None)
		}
		fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Self::Value, E> {
			Ok(None)
		}
		fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Self::Value, E> {
			Ok(None)
		}
		fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
			while seq.next_element::<IgnoredAny>()?.is_some() {}
			Ok(None)
		}
		fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
			while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
			Ok(None)
		}
	}
	d.deserialize_any(Text)
}

#[cfg(test)]
mod tests {
	use model::{Id, role_icons::Icon};

	fn icon(role: Id) -> Option<Icon> {
		model::role_icons::with(|icons| icons.get(&role).cloned())
	}

	#[test]
	fn gateway_roles_record_their_icon_and_tolerate_odd_values() {
		let (_, role) = crate::permissions::role(
			br#"{"guild_id":"1","role":{"id":"920001","permissions":"0","icon":"0123456789abcdef0123456789abcdef","unicode_emoji":"\ud83d\udd25"}}"#,
		)
		.unwrap();
		assert_eq!(role.id, Id(920001));
		assert_eq!(
			icon(Id(920001)),
			Some(Icon::Image("0123456789abcdef0123456789abcdef".into()))
		);
		crate::permissions::role(
			br#"{"guild_id":"1","role":{"id":"920001","permissions":"0","icon":null,"unicode_emoji":"\ud83d\udd25"}}"#,
		)
		.unwrap();
		assert_eq!(icon(Id(920001)), Some(Icon::Unicode("🔥".into())));
		// Removing both forgets the icon; malformed values never reject the role.
		crate::permissions::role(
			br#"{"guild_id":"1","role":{"id":"920001","permissions":"0","icon":7,"unicode_emoji":{"x":[1]}}}"#,
		)
		.unwrap();
		assert_eq!(icon(Id(920001)), None);
		crate::permissions::role(
			br#"{"guild_id":"1","role":{"id":"920002","permissions":"0","icon":"../private.png"}}"#,
		)
		.unwrap();
		assert_eq!(icon(Id(920002)), None);
	}
}
