use pumpkin_data::packet::serverbound::login::KEY;
use pumpkin_macros::java_packet;
use pumpkin_util::version::JavaMinecraftVersion;

use crate::{
    ServerPacket,
    java::client::login::MAX_X509_XDH_PUBLIC_KEY_SIZE,
    ser::{NetworkReadExt, NetworkWriteExt, ReadingError, WritingError},
};

/// Vanilla `ServerboundKeyPacket`: the client's X25519 public key and the
/// HMAC integrity digest of the exchange.
#[java_packet(KEY)]
pub struct SKey {
    /// X.509 encoded X25519 public key.
    pub client_key: Box<[u8]>,
    /// `fixedSizeByteArray(32)`
    pub signature: [u8; 32],
}

impl<'a> ServerPacket<'a> for SKey {
    fn read(read: &mut &'a [u8], _version: &JavaMinecraftVersion) -> Result<Self, ReadingError> {
        let len = usize::try_from(read.get_var_int()?.0)
            .map_err(|_| ReadingError::Message("Negative key length".into()))?;
        if len > MAX_X509_XDH_PUBLIC_KEY_SIZE {
            return Err(ReadingError::Message("Public key too large".into()));
        }
        let mut client_key = vec![0u8; len];
        read.read_bytes_to_buf(&mut client_key)?;
        let mut signature = [0u8; 32];
        read.read_bytes_to_buf(&mut signature)?;
        Ok(Self {
            client_key: client_key.into_boxed_slice(),
            signature,
        })
    }
}

impl crate::ClientPacket for SKey {
    fn write_packet_data(
        &self,
        mut write: impl std::io::Write,
        _version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        write.write_var_int(&crate::VarInt(self.client_key.len() as i32))?;
        write.write_all(&self.client_key)?;
        write.write_all(&self.signature)?;
        Ok(())
    }
}
