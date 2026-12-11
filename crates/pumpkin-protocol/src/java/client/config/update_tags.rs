use std::io::Write;

use crate::{ClientPacket, WritingError, ser::NetworkWriteExt};

use crate::codec::var_int::VarInt;
use pumpkin_data::packet::clientbound::config::UPDATE_TAGS;
use pumpkin_macros::java_packet;
use pumpkin_util::version::JavaMinecraftVersion;

/// One registry's tags with the network ids of their entries (vanilla
/// `TagNetworkSerialization.NetworkPayload`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryTags {
    /// The registry's id, such as `minecraft:block`.
    pub registry: String,
    pub tags: Vec<(String, Vec<i32>)>,
}

impl RegistryTags {
    pub(crate) fn write_tags(&self, write: &mut impl Write) -> Result<(), WritingError> {
        write.write_list(&self.tags, |p, (name, ids)| {
            p.write_string_bounded(name, u16::MAX as usize)?;
            p.write_list(ids, |p, &id| p.write_var_int(&VarInt(id)))
        })
    }

    pub(crate) fn write_all(
        registries: &[Self],
        write: &mut impl Write,
    ) -> Result<(), WritingError> {
        write.write_list(registries, |p, registry| {
            p.write_string(&registry.registry)?;
            registry.write_tags(p)
        })
    }
}

#[java_packet(UPDATE_TAGS)]
pub struct CUpdateTags<'a> {
    pub tags: &'a [RegistryTags],
}

impl<'a> CUpdateTags<'a> {
    #[must_use]
    pub const fn new(tags: &'a [RegistryTags]) -> Self {
        Self { tags }
    }
}

impl ClientPacket for CUpdateTags<'_> {
    fn write_packet_data(
        &self,
        mut write: impl Write,
        _version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        RegistryTags::write_all(self.tags, &mut write)
    }
}
