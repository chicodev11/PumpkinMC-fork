use std::net::IpAddr;

use pumpkin_data::translation;
use pumpkin_util::text::TextComponent;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::net::GameProfile;

/// The source vanilla reads for an entry without one.
fn unknown_source() -> String {
    "(Unknown)".to_owned()
}

fn reason_message(reason: &str) -> TextComponent {
    if reason.is_empty() {
        TextComponent::translate_cross(
            translation::java::MULTIPLAYER_DISCONNECT_BANNED_REASON_DEFAULT,
            translation::java::MULTIPLAYER_DISCONNECT_BANNED_REASON_DEFAULT,
            [],
        )
    } else {
        TextComponent::text(reason.to_owned())
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BannedPlayerEntry {
    pub uuid: Uuid,
    pub name: String,
    #[serde(with = "format::date", default = "OffsetDateTime::now_utc")]
    pub created: time::OffsetDateTime,
    #[serde(default = "unknown_source")]
    pub source: String,
    #[serde(with = "format::option_date", default)]
    pub expires: Option<time::OffsetDateTime>,
    /// Empty when the ban has no reason.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

impl BannedPlayerEntry {
    #[must_use]
    pub fn new(
        profile: &GameProfile,
        source: String,
        expires: Option<time::OffsetDateTime>,
        reason: String,
    ) -> Self {
        Self {
            uuid: profile.id,
            name: profile.name.clone(),
            created: OffsetDateTime::now_utc(),
            source,
            expires,
            reason,
        }
    }

    /// Vanilla `BanListEntry.getReasonMessage`.
    #[must_use]
    pub fn reason_message(&self) -> TextComponent {
        reason_message(&self.reason)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BannedIpEntry {
    pub ip: IpAddr,
    #[serde(with = "format::date", default = "OffsetDateTime::now_utc")]
    pub created: time::OffsetDateTime,
    #[serde(default = "unknown_source")]
    pub source: String,
    #[serde(with = "format::option_date", default)]
    pub expires: Option<time::OffsetDateTime>,
    /// Empty when the ban has no reason.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

impl BannedIpEntry {
    #[must_use]
    pub fn new(
        ip: IpAddr,
        source: String,
        expires: Option<time::OffsetDateTime>,
        reason: String,
    ) -> Self {
        Self {
            ip,
            created: OffsetDateTime::now_utc(),
            source,
            expires,
            reason,
        }
    }

    /// Vanilla `BanListEntry.getReasonMessage`.
    #[must_use]
    pub fn reason_message(&self) -> TextComponent {
        reason_message(&self.reason)
    }
}

mod format {
    pub mod date {
        use serde::{Deserialize, Deserializer, Serializer};
        use time::OffsetDateTime;

        use crate::data::{format_date, parse_date};

        pub fn serialize<S: Serializer>(
            date: &OffsetDateTime,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            serializer.serialize_str(&format_date(*date))
        }

        /// A date vanilla can't read becomes the current time.
        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<OffsetDateTime, D::Error> {
            let date = String::deserialize(deserializer)?;
            Ok(parse_date(&date).unwrap_or_else(OffsetDateTime::now_utc))
        }
    }

    pub mod option_date {
        use serde::{Deserialize, Deserializer, Serializer};
        use time::OffsetDateTime;

        use crate::data::{format_date, parse_date};

        #[expect(clippy::ref_option)]
        pub fn serialize<S: Serializer>(
            date: &Option<OffsetDateTime>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match date {
                Some(date) => serializer.serialize_str(&format_date(*date)),
                None => serializer.serialize_str("forever"),
            }
        }

        /// `forever`, like any date vanilla can't read, never expires.
        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<OffsetDateTime>, D::Error> {
            let date = String::deserialize(deserializer)?;
            Ok(parse_date(&date))
        }
    }
}
