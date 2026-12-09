use pumpkin_data::packet::clientbound::login::KEY;
use pumpkin_macros::java_packet;
use pumpkin_util::version::JavaMinecraftVersion;

use crate::{
    ClientPacket, ServerPacket,
    ser::{NetworkReadExt, NetworkReadSliceExt, NetworkWriteExt, ReadingError, WritingError},
};

/// Vanilla `ByteBufCodecs.X509_XDH_PUBLIC_KEY` size limit.
pub const MAX_X509_XDH_PUBLIC_KEY_SIZE: usize = 128;

/// Vanilla `ClientboundKeyPacket`: starts the 26.4 X25519 key exchange.
#[java_packet(KEY)]
pub struct CKey<'a> {
    /// Mixed into the key derivation and the integrity digest.
    pub salt: i64,
    /// `stringUtf8(20)`, vanilla always sends "server".
    pub server_id: &'a str,
    /// The server's X25519 public key, X.509 encoded.
    pub public_key: &'a [u8],
    pub should_authenticate: bool,
}

impl<'a> CKey<'a> {
    #[must_use]
    pub const fn new(
        salt: i64,
        server_id: &'a str,
        public_key: &'a [u8],
        should_authenticate: bool,
    ) -> Self {
        Self {
            salt,
            server_id,
            public_key,
            should_authenticate,
        }
    }
}

impl ClientPacket for CKey<'_> {
    fn write_packet_data(
        &self,
        mut write: impl std::io::Write,
        _version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        write.write_i64_be(self.salt)?;
        write.write_string_bounded(self.server_id, 20)?;
        write.write_var_int(&crate::VarInt(self.public_key.len() as i32))?;
        write.write_all(self.public_key)?;
        write.write_bool(self.should_authenticate)?;
        Ok(())
    }
}

impl<'a> ServerPacket<'a> for CKey<'a> {
    fn read(read: &mut &'a [u8], _version: &JavaMinecraftVersion) -> Result<Self, ReadingError> {
        let salt = read.get_i64_be()?;
        let server_id = read.get_str_bounded_borrowed(20)?;
        let len = usize::try_from(read.get_var_int()?.0)
            .map_err(|_| ReadingError::Message("Negative key length".into()))?;
        if len > MAX_X509_XDH_PUBLIC_KEY_SIZE {
            return Err(ReadingError::Message("Public key too large".into()));
        }
        let public_key = read.read_slice_borrowed(len)?;
        let should_authenticate = read.get_bool()?;
        Ok(Self {
            salt,
            server_id,
            public_key,
            should_authenticate,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_roundtrip() {
        let packet = CKey::new(-5, "server", &[1, 2, 3], true);
        let mut buf = Vec::new();
        let version = JavaMinecraftVersion::V_26_4;
        packet.write_packet_data(&mut buf, &version).unwrap();
        let mut slice = buf.as_slice();
        let read = CKey::read(&mut slice, &version).unwrap();
        assert_eq!(read.salt, -5);
        assert_eq!(read.server_id, "server");
        assert_eq!(read.public_key, &[1, 2, 3]);
        assert!(read.should_authenticate);
        assert!(slice.is_empty());
    }
}
