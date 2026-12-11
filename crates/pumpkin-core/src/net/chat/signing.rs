//! Vanilla `SignedMessageChain`: checks the signatures of a player's messages, which are
//! linked by an index within the chat session.

use rsa::RsaPublicKey;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::pkcs8::DecodePublicKey;
use rsa::signature::Verifier;
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

use super::{FilterMask, PlayerChatMessage, SignedMessageBody, SignedMessageLink};
use pumpkin_data::translation;

/// Vanilla `SignedMessageChain.DecodeException`: the player gets the message in red.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    MissingProfileKey,
    ChainBroken,
    ExpiredProfileKey,
    InvalidSignature,
    OutOfOrderChat,
    /// The signed arguments are not those of the command.
    InvalidCommandSignature,
}

impl DecodeError {
    #[must_use]
    pub const fn translation_key(self) -> &'static str {
        match self {
            Self::MissingProfileKey => translation::java::CHAT_DISABLED_MISSINGPROFILEKEY,
            Self::ChainBroken => translation::java::CHAT_DISABLED_CHAIN_BROKEN,
            Self::ExpiredProfileKey => translation::java::CHAT_DISABLED_EXPIREDPROFILEKEY,
            Self::InvalidSignature => translation::java::CHAT_DISABLED_INVALID_SIGNATURE,
            Self::OutOfOrderChat => translation::java::CHAT_DISABLED_OUT_OF_ORDER_CHAT,
            Self::InvalidCommandSignature => {
                translation::java::CHAT_DISABLED_INVALID_COMMAND_SIGNATURE
            }
        }
    }
}

/// Milliseconds since the epoch.
#[must_use]
pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// The chain of one chat session.
pub struct SignedMessageChain {
    session_id: Uuid,
    /// `None` before the client sent a session.
    key: Option<VerifyingKey<Sha256>>,
    expires_at: i64,
    /// `None` once the chain is broken; only a new session starts another.
    next_index: Option<i32>,
    last_time_stamp: i64,
}

impl SignedMessageChain {
    #[must_use]
    pub fn new(session_id: Uuid, public_key: &[u8], expires_at: i64) -> Self {
        Self {
            session_id,
            key: RsaPublicKey::from_public_key_der(public_key)
                .ok()
                .map(VerifyingKey::new),
            expires_at,
            next_index: Some(0),
            last_time_stamp: 0,
        }
    }

    pub const fn set_broken(&mut self) {
        self.next_index = None;
    }

    /// Vanilla `Decoder.unpack`: the message with its place in the chain.
    pub fn unpack(
        &mut self,
        sender: Uuid,
        signature: Option<&[u8]>,
        body: SignedMessageBody,
    ) -> Result<PlayerChatMessage, DecodeError> {
        let (Some(key), Some(signature)) = (&self.key, signature) else {
            return Err(DecodeError::MissingProfileKey);
        };
        let now = now_millis();
        if self.expires_at < now {
            return Err(DecodeError::ExpiredProfileKey);
        }
        let index = self.next_index.ok_or(DecodeError::ChainBroken)?;
        if body.time_stamp < self.last_time_stamp {
            self.set_broken();
            return Err(DecodeError::OutOfOrderChat);
        }
        self.last_time_stamp = body.time_stamp;

        let link = SignedMessageLink::new(index, sender, self.session_id);
        let valid = Signature::try_from(signature)
            .is_ok_and(|signature| key.verify(&signed_bytes(&link, &body), &signature).is_ok());
        if !valid {
            self.set_broken();
            return Err(DecodeError::InvalidSignature);
        }

        let message = PlayerChatMessage::new(
            link,
            Some(signature.into()),
            body,
            None,
            FilterMask::PassThrough,
        );
        if message.has_expired_server(now) {
            tracing::warn!(
                "Received expired chat: '{}'. Is the client/server system time unsynchronized?",
                message.signed_content()
            );
        }
        self.next_index = index.checked_add(1);
        Ok(message)
    }
}

/// Vanilla `PlayerChatMessage.updateSignature`: what the client signs.
fn signed_bytes(link: &SignedMessageLink, body: &SignedMessageBody) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(64 + body.content.len() + body.last_seen.len() * 256);
    bytes.extend_from_slice(&1i32.to_be_bytes());
    bytes.extend_from_slice(link.sender.as_bytes());
    bytes.extend_from_slice(link.session_id.as_bytes());
    bytes.extend_from_slice(&link.index.to_be_bytes());
    bytes.extend_from_slice(&body.salt.to_be_bytes());
    bytes.extend_from_slice(&body.time_stamp.div_euclid(1000).to_be_bytes());
    bytes.extend_from_slice(&(body.content.len() as i32).to_be_bytes());
    bytes.extend_from_slice(body.content.as_bytes());
    bytes.extend_from_slice(&(body.last_seen.len() as i32).to_be_bytes());
    for signature in &body.last_seen {
        bytes.extend_from_slice(signature);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(time_stamp: i64) -> SignedMessageBody {
        SignedMessageBody::new("hi".to_string(), time_stamp, 5, vec![vec![7; 256].into()])
    }

    #[test]
    fn signed_bytes_follow_vanilla_order() {
        let link = SignedMessageLink::new(3, Uuid::from_u128(1), Uuid::from_u128(2));
        let bytes = signed_bytes(&link, &body(12_345));
        assert_eq!(bytes[..4], 1i32.to_be_bytes());
        assert_eq!(bytes[4..20], *Uuid::from_u128(1).as_bytes());
        assert_eq!(bytes[20..36], *Uuid::from_u128(2).as_bytes());
        assert_eq!(bytes[36..40], 3i32.to_be_bytes());
        assert_eq!(bytes[40..48], 5i64.to_be_bytes());
        // Whole seconds
        assert_eq!(bytes[48..56], 12i64.to_be_bytes());
        assert_eq!(bytes[56..60], 2i32.to_be_bytes());
        assert_eq!(&bytes[60..62], b"hi");
        assert_eq!(bytes[62..66], 1i32.to_be_bytes());
        assert_eq!(bytes.len(), 66 + 256);
    }

    #[test]
    fn messages_without_a_session_miss_the_key() {
        let mut chain = SignedMessageChain::new(Uuid::nil(), &[], 0);
        assert_eq!(
            chain.unpack(Uuid::nil(), Some(&[0; 256]), body(0)),
            Err(DecodeError::MissingProfileKey)
        );
    }
}
