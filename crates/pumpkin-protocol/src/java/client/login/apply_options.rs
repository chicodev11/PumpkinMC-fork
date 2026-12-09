use pumpkin_data::packet::clientbound::login::APPLY_OPTIONS;
use pumpkin_macros::java_packet;
use pumpkin_util::version::JavaMinecraftVersion;

use crate::{
    ClientPacket, ServerPacket,
    ser::{NetworkReadExt, NetworkWriteExt, ReadingError, WritingError},
};

/// `ConnectionOptionsPacket.FLAG_ENCRYPTION`
pub const CONNECTION_OPTION_ENCRYPTION: u8 = 1;
/// `ConnectionOptionsPacket.FLAG_COMPRESSION`
pub const CONNECTION_OPTION_COMPRESSION: u8 = 2;

/// Vanilla `ClientboundApplyOptionsPacket`: asks the client to switch on the
/// flagged connection options; it answers with `SOptionsApplied`.
#[java_packet(APPLY_OPTIONS)]
pub struct CApplyOptions {
    pub options: u8,
}

impl CApplyOptions {
    #[must_use]
    pub const fn new(options: u8) -> Self {
        Self { options }
    }
}

impl ClientPacket for CApplyOptions {
    fn write_packet_data(
        &self,
        mut write: impl std::io::Write,
        _version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        write.write_u8(self.options)
    }
}

impl<'a> ServerPacket<'a> for CApplyOptions {
    fn read(read: &mut &'a [u8], _version: &JavaMinecraftVersion) -> Result<Self, ReadingError> {
        Ok(Self {
            options: read.get_u8()?,
        })
    }
}
