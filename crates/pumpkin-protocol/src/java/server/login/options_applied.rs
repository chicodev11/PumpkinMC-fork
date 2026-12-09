use pumpkin_data::packet::serverbound::login::OPTIONS_APPLIED;
use pumpkin_macros::java_packet;
use pumpkin_util::version::JavaMinecraftVersion;

use crate::{ServerPacket, ser::ReadingError};

/// Vanilla `ServerboundOptionsAppliedPacket`: the client switched on the options
/// of `CApplyOptions`. Sent before the client's own cipher is in use.
#[java_packet(OPTIONS_APPLIED)]
pub struct SOptionsApplied;

impl<'a> ServerPacket<'a> for SOptionsApplied {
    fn read(_read: &mut &'a [u8], _version: &JavaMinecraftVersion) -> Result<Self, ReadingError> {
        Ok(Self)
    }
}

impl crate::ClientPacket for SOptionsApplied {
    fn write_packet_data(
        &self,
        _write: impl std::io::Write,
        _version: &JavaMinecraftVersion,
    ) -> Result<(), crate::ser::WritingError> {
        Ok(())
    }
}
