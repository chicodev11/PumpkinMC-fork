//! The 26.4 login key exchange (vanilla `net.minecraft.util.crypto`).
//!
//! The server is side A (`SessionKeyExchange.DEFAULT_SERVER_SIDE`), the client side B.

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

/// Peer name of the server, `ServerLoginPacketListenerImpl.handleHello`.
pub const SERVER_NAME: &str = "server";

/// `SessionKeys.DIGEST_SEPARATOR` ('+').
const DIGEST_SEPARATOR: u8 = 43;

/// `SessionKeyExchange.SALT`: three big endian longs.
const SALT: [u8; 24] = {
    let mut out = [0u8; 24];
    let parts = [
        3_195_254_534_265_565_831i64.to_be_bytes(),
        8_302_438_179_253_405_948i64.to_be_bytes(),
        6_794_457_759_077_931_664i64.to_be_bytes(),
    ];
    let mut i = 0;
    while i < 24 {
        out[i] = parts[i / 8][i % 8];
        i += 1;
    }
    out
};

/// DER prefix of an X.509 `SubjectPublicKeyInfo` for X25519 (OID 1.3.101.110).
const X25519_X509_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x03, 0x21, 0x00,
];
pub const X25519_X509_LEN: usize = X25519_X509_PREFIX.len() + 32;

fn x509_encode(key: &PublicKey) -> [u8; X25519_X509_LEN] {
    let mut out = [0u8; X25519_X509_LEN];
    out[..12].copy_from_slice(&X25519_X509_PREFIX);
    out[12..].copy_from_slice(key.as_bytes());
    out
}

fn x509_decode(encoded: &[u8]) -> Option<PublicKey> {
    if encoded.len() != X25519_X509_LEN || encoded[..12] != X25519_X509_PREFIX {
        return None;
    }
    let raw: [u8; 32] = encoded[12..].try_into().ok()?;
    Some(PublicKey::from(raw))
}

type HmacSha256 = Hmac<Sha256>;

fn hmac(key: &[u8; 32]) -> HmacSha256 {
    // HMAC pads a short key with zeros to the block size.
    let mut block = [0u8; 64];
    block[..32].copy_from_slice(key);
    <HmacSha256 as KeyInit>::new(&block.into())
}

/// `SessionCommonInfo`
#[derive(Clone, Copy)]
struct CommonInfo {
    protocol_version: i32,
    salt: i64,
    authentication_requested: bool,
}

/// The server side of one key exchange, `SessionKeyExchange` created by
/// `ServerSideFactory.createServerSide`.
pub struct ServerKeyExchange {
    common: CommonInfo,
    secret: StaticSecret,
    public_x509: [u8; X25519_X509_LEN],
}

impl ServerKeyExchange {
    #[must_use]
    pub fn new(protocol_version: i32, authentication_requested: bool) -> Self {
        let secret = StaticSecret::from(rand::random::<[u8; 32]>());
        let public_x509 = x509_encode(&PublicKey::from(&secret));
        Self {
            common: CommonInfo {
                protocol_version,
                salt: rand::random(),
                authentication_requested,
            },
            secret,
            public_x509,
        }
    }

    #[must_use]
    pub const fn salt(&self) -> i64 {
        self.common.salt
    }

    #[must_use]
    pub const fn authentication_requested(&self) -> bool {
        self.common.authentication_requested
    }

    #[must_use]
    pub const fn public_key_x509(&self) -> &[u8] {
        &self.public_x509
    }

    /// `SessionKeyExchange.createSessionKeys`. None for a key that is not X25519
    /// or a degenerate shared secret (Java's `KeyAgreement` rejects both).
    #[must_use]
    pub fn create_session_keys(self, client_key: &[u8], client_name: &str) -> Option<SessionKeys> {
        let client_public = x509_decode(client_key)?;
        let shared = self.secret.diffie_hellman(&client_public);
        if !shared.was_contributory() {
            return None;
        }

        // A = server, B = client
        let auth_params = format!("a={SERVER_NAME};b={client_name}");
        let connection_params = format!("{auth_params};protocol={}", self.common.protocol_version);

        let mut salt = Vec::with_capacity(8 + SALT.len());
        salt.extend_from_slice(&self.common.salt.to_be_bytes());
        salt.extend_from_slice(&SALT);
        let kdf = Hkdf::<Sha256>::new(Some(&salt), shared.as_bytes());

        let mut a_to_b = [0u8; 16];
        let mut b_to_a = [0u8; 16];
        let mut auth = [0u8; 32];
        let mut integrity = [0u8; 32];
        kdf.expand(
            format!("a_to_b;{connection_params}").as_bytes(),
            &mut a_to_b,
        )
        .ok()?;
        kdf.expand(
            format!("b_to_a;{connection_params}").as_bytes(),
            &mut b_to_a,
        )
        .ok()?;
        kdf.expand(format!("authenticate;{auth_params}").as_bytes(), &mut auth)
            .ok()?;
        kdf.expand(format!("verify;{auth_params}").as_bytes(), &mut integrity)
            .ok()?;

        Some(SessionKeys {
            common: self.common,
            server_public: self.public_x509,
            client_public: client_key.into(),
            client_name: client_name.to_owned(),
            a_to_b,
            b_to_a,
            auth,
            integrity,
        })
    }
}

/// `SessionKeys`
pub struct SessionKeys {
    common: CommonInfo,
    server_public: [u8; X25519_X509_LEN],
    client_public: Box<[u8]>,
    client_name: String,
    a_to_b: [u8; 16],
    b_to_a: [u8; 16],
    auth: [u8; 32],
    integrity: [u8; 32],
}

impl SessionKeys {
    /// `inboundStreamKey(A)`: client to server.
    #[must_use]
    pub const fn inbound_stream_key(&self) -> &[u8; 16] {
        &self.b_to_a
    }

    /// `outboundStreamKey(A)`: server to client.
    #[must_use]
    pub const fn outbound_stream_key(&self) -> &[u8; 16] {
        &self.a_to_b
    }

    /// `computeIntegrityDigest`
    #[must_use]
    pub fn integrity_digest(&self) -> [u8; 32] {
        let mut mac = hmac(&self.integrity);
        // SessionCommonInfo.addToDigest
        mac.update(&self.common.protocol_version.to_be_bytes());
        mac.update(&[DIGEST_SEPARATOR]);
        mac.update(&self.common.salt.to_be_bytes());
        mac.update(&[DIGEST_SEPARATOR]);
        mac.update(&[if self.common.authentication_requested {
            1
        } else {
            2
        }]);
        mac.update(&[DIGEST_SEPARATOR]);
        // PublicPeerInfo.addToDigest for A, then B
        mac.update(SERVER_NAME.as_bytes());
        mac.update(&[DIGEST_SEPARATOR]);
        mac.update(&self.server_public);
        mac.update(&[DIGEST_SEPARATOR]);
        mac.update(self.client_name.as_bytes());
        mac.update(&[DIGEST_SEPARATOR]);
        mac.update(&self.client_public);
        mac.finalize().into_bytes().into()
    }

    /// Whether the client's signature matches, `MessageDigest.isEqual` (constant time).
    #[must_use]
    pub fn verify_integrity(&self, signature: &[u8; 32]) -> bool {
        self.integrity_digest()
            .iter()
            .zip(signature)
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
    }

    /// `computeKeysAuthenticationDigest`: the server id for `hasJoined`.
    #[must_use]
    pub fn authentication_digest(&self) -> String {
        let mut mac = hmac(&self.auth);
        mac.update(&self.server_public);
        mac.update(&[DIGEST_SEPARATOR]);
        mac.update(&self.client_public);
        let digest = mac.finalize().into_bytes();
        base32_hex(&digest[..25])
    }
}

/// Apache Commons `Base32` with the hex table, as `SessionKeys.BASE_32_HEX`.
fn base32_hex(data: &[u8]) -> String {
    const TABLE: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";
    let mut out = String::with_capacity(data.len().div_ceil(5) * 8);
    for chunk in data.chunks(5) {
        let mut buf = [0u8; 5];
        buf[..chunk.len()].copy_from_slice(chunk);
        let bits = buf.iter().fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
        let chars = match chunk.len() {
            1 => 2,
            2 => 4,
            3 => 5,
            4 => 7,
            _ => 8,
        };
        for i in 0..8 {
            if i < chars {
                out.push(TABLE[((bits >> (35 - i * 5)) & 31) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `StreamCryptoUtils.IVPair`
pub struct IvPair {
    pub server_to_client: [u8; 16],
    pub client_to_server: [u8; 16],
}

impl IvPair {
    /// `new IVGenerator(seed).generatePair()`: `java.util.Random` seeded with
    /// `Arrays.hashCode(seed)`.
    #[must_use]
    pub fn from_seed(seed: &[u8]) -> Self {
        let hash = seed.iter().fold(1i32, |h, b| {
            h.wrapping_mul(31).wrapping_add(i32::from(*b as i8))
        });
        let mut random = JavaRandom::new(i64::from(hash));
        let mut server_to_client = [0u8; 16];
        let mut client_to_server = [0u8; 16];
        random.next_bytes(&mut server_to_client);
        random.next_bytes(&mut client_to_server);
        Self {
            server_to_client,
            client_to_server,
        }
    }
}

/// `java.util.Random`
struct JavaRandom(i64);

impl JavaRandom {
    const MULTIPLIER: i64 = 0x5_DEEC_E66D;
    const MASK: i64 = (1 << 48) - 1;

    const fn new(seed: i64) -> Self {
        Self((seed ^ Self::MULTIPLIER) & Self::MASK)
    }

    const fn next_int(&mut self) -> i32 {
        self.0 = (self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(0xB)) & Self::MASK;
        (self.0 >> 16) as i32
    }

    fn next_bytes(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(4) {
            let mut rnd = self.next_int();
            for b in chunk {
                *b = rnd as u8;
                rnd >>= 8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_random_matches_jdk() {
        // new java.util.Random(42).nextInt() == -1170105035
        let mut random = JavaRandom::new(42);
        assert_eq!(random.next_int(), -1_170_105_035);
        assert_eq!(random.next_int(), 234_785_527);
    }

    #[test]
    fn base32_hex_matches_commons() {
        assert_eq!(base32_hex(b"f"), "CO======");
        assert_eq!(base32_hex(b"foobar"), "CPNMUOJ1E8======");
        assert_eq!(base32_hex(&[0xff; 25]).len(), 40);
    }

    #[test]
    fn both_sides_agree() {
        // Server side A and a simulated client side B derive the same keys.
        let server = ServerKeyExchange::new(778, true);
        let server_x509 = server.public_x509;
        let client_secret = StaticSecret::from([7u8; 32]);
        let client_x509 = x509_encode(&PublicKey::from(&client_secret));
        let salt = server.salt();
        let keys = server.create_session_keys(&client_x509, "Steve").unwrap();

        let shared = client_secret.diffie_hellman(&x509_decode(&server_x509).unwrap());
        let mut kdf_salt = salt.to_be_bytes().to_vec();
        kdf_salt.extend_from_slice(&SALT);
        let kdf = Hkdf::<Sha256>::new(Some(&kdf_salt), shared.as_bytes());
        let mut a_to_b = [0u8; 16];
        kdf.expand(b"a_to_b;a=server;b=Steve;protocol=778", &mut a_to_b)
            .unwrap();
        assert_eq!(&a_to_b, keys.outbound_stream_key());
        assert!(keys.verify_integrity(&keys.integrity_digest()));
        assert!(!keys.verify_integrity(&[0; 32]));
        assert_eq!(keys.authentication_digest().len(), 40);
    }

    #[test]
    fn rejects_foreign_keys() {
        let server = ServerKeyExchange::new(778, false);
        assert!(server.create_session_keys(&[0; 44], "Steve").is_none());
    }
}
