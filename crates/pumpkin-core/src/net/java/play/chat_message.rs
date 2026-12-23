#[allow(clippy::wildcard_imports)]
use super::*;
use crate::net::chat::signing::DecodeError;
use crate::net::chat::{PlayerChatMessage, SignedMessageBody};
use pumpkin_data::world::RAW;
use pumpkin_util::text::color::NamedColor;

/// Vanilla `ServerGamePacketListenerImpl.isChatMessageIllegal`.
pub(super) fn is_chat_message_illegal(message: &str) -> bool {
    message.chars().any(|c| c == '§' || c < ' ' || c == '\x7F')
}

impl JavaClient {
    /// Vanilla `unpackAndApplyLastSeen`: the messages the player had seen when sending this
    /// one. Runs as the packet arrives, in order with the other acknowledgements. A wrong
    /// update disconnects the client and gives `None`.
    pub fn unpack_last_seen(
        &self,
        server: &Server,
        player: &Player,
        offset: i32,
        acknowledged: &[u8],
        checksum: u8,
    ) -> Option<Vec<Box<[u8]>>> {
        // Without chat reports no signed messages are sent, so there is nothing to see.
        if !server.basic_config.allow_chat_reports {
            return Some(Vec::new());
        }
        let result = usize::try_from(offset)
            .map_err(|_| "Negative last seen offset")
            .and_then(|offset| {
                player
                    .signature_cache
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .last_seen_validator
                    .apply_update(offset, acknowledged)
            })
            .and_then(|last_seen| {
                // Zero skips the check; clients before 1.21.5 have none.
                if checksum == 0 || checksum == polynomial_rolling_hash(&last_seen) {
                    Ok(last_seen)
                } else {
                    Err("Checksum mismatch on last seen update")
                }
            });
        match result {
            Ok(last_seen) => Some(last_seen),
            Err(err) => {
                error!(
                    "Failed to validate message acknowledgements from {}: {err}",
                    player.gameprofile.name
                );
                self.try_kick(&TextComponent::translate_cross(
                    translation::java::MULTIPLAYER_DISCONNECT_CHAT_VALIDATION_FAILED,
                    translation::java::MULTIPLAYER_DISCONNECT_CHAT_VALIDATION_FAILED,
                    [],
                ));
                None
            }
        }
    }

    /// Vanilla `handleMessageDecodeFailure`: the message is not sent and its sender told why.
    pub(super) fn handle_message_decode_failure(player: &Player, error: DecodeError) {
        let reason =
            TextComponent::translate_cross(error.translation_key(), error.translation_key(), []);
        warn!(
            "Failed to update secure chat state for {}: '{}'",
            player.gameprofile.name,
            reason.clone().get_text()
        );
        player.send_system_message(&reason.color_named(NamedColor::Red));
    }

    /// Disconnects a player whose message has characters the chat can't hold.
    pub(super) async fn kick_for_illegal_characters(&self) {
        self.kick(TextComponent::translate_cross(
            translation::java::MULTIPLAYER_DISCONNECT_ILLEGAL_CHARACTERS,
            translation::java::MULTIPLAYER_DISCONNECT_ILLEGAL_CHARACTERS,
            [],
        ))
        .await;
    }

    /// `last_seen` is what [`Self::unpack_last_seen`] gave for the packet.
    pub async fn handle_chat_message(
        &self,
        server: &Arc<Server>,
        player: &Arc<Player>,
        chat_message: SChatMessage<'_>,
        last_seen: Vec<Box<[u8]>>,
    ) {
        if let Some(command) = chat_message.message.strip_prefix('/') {
            let command_packet = SChatCommand { command };
            self.handle_chat_command(player, server, &command_packet)
                .await;
            return;
        }

        if is_chat_message_illegal(chat_message.message) {
            self.kick_for_illegal_characters().await;
            return;
        }
        if player.config.load().chat_mode == ChatMode::Hidden {
            player.send_system_message(
                &TextComponent::translate_cross(
                    translation::java::CHAT_DISABLED_OPTIONS,
                    translation::java::CHAT_DISABLED_OPTIONS,
                    [],
                )
                .color_named(NamedColor::Red),
            );
            return;
        }
        player.update_last_action_time();

        let gameprofile = &player.gameprofile;

        // The chain goes on even when a plugin cancels the message.
        let signed_message = if server.basic_config.allow_chat_reports {
            let body = SignedMessageBody::new(
                chat_message.message.to_string(),
                chat_message.timestamp,
                chat_message.salt,
                last_seen,
            );
            let unpacked = player
                .chat_session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .chain
                .unpack(gameprofile.id, chat_message.signature, body);
            match unpacked {
                Ok(message) => Some(message),
                Err(error) => {
                    Self::handle_message_decode_failure(player, error);
                    return;
                }
            }
        } else {
            None
        };

        if player.check_chat_spam(server, crate::entity::player::SpamType::Chat) {
            return;
        }

        send_cancellable! {{
            server;
            PlayerChatEvent::new(
                player.clone(),
                chat_message.message.to_string(),
                vec![],
                chat_message.signature.map(<[u8]>::to_vec),
            );

            'after: {
                info!("<chat> {}: {}", gameprofile.name, event.message);

                let config = &server.advanced_config;

                let message = match seasonal_events::modify_chat_message(&event.message, config) {
                    Some(m) => m,
                    None => event.message.clone(),
                };

                let decorated_message = crate::net::chat::decorate_chat(player, &config.chat.format, &message);
                let Some((message, decorated_message)) =
                    crate::plugin::api::events::player::async_player_chat::AsyncPlayerChatEvent::fire(
                        server,
                        player,
                        message,
                        decorated_message,
                        |message| crate::net::chat::decorate_chat(player, &config.chat.format, message),
                    )
                    .await
                else {
                    return;
                };

                // A signed message goes out as the player signed it, with the server's text
                // beside it.
                let outgoing = signed_message
                    .unwrap_or_else(|| PlayerChatMessage::system(message))
                    .with_unsigned_content(decorated_message);
                server.broadcast_chat_message(
                    &outgoing,
                    Player::is_text_filtering_enabled,
                    Some(player),
                    (RAW + 1).into(),
                    &TextComponent::empty(),
                    None,
                );
            }
        }}
    }

    pub async fn handle_chat_session_update(
        &self,
        player: &Arc<Player>,
        server: &Server,
        session: SPlayerSession,
    ) {
        // Keep the chat session default if we don't want reports
        if !server.basic_config.allow_chat_reports {
            return;
        }

        {
            let current = player
                .chat_session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if current.is_initialized() {
                if current.expires_at == session.expires_at
                    && current.public_key == session.public_key
                    && current.signature == session.key_signature
                {
                    return;
                }
                if session.expires_at < current.expires_at {
                    drop(current);
                    self.try_kick(&TextComponent::translate_cross(
                        translation::java::MULTIPLAYER_DISCONNECT_EXPIRED_PUBLIC_KEY,
                        translation::java::MULTIPLAYER_DISCONNECT_EXPIRED_PUBLIC_KEY,
                        [],
                    ));
                    return;
                }
            }
        }

        if server.mojang_public_keys.load().is_empty() {
            warn!(
                "Ignoring chat session from {} due to missing Services public key",
                player.gameprofile.name
            );
            return;
        }

        if !self.validate_chat_session(player, server, &session).await {
            error!(
                "Failed to validate profile key of {}",
                player.gameprofile.name
            );
            self.kick(TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_PUBLIC_KEY_SIGNATURE,
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_PUBLIC_KEY_SIGNATURE,
                [],
            ))
            .await;
            return;
        }

        // Update the chat session fields
        *player
            .chat_session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = ChatSession::new(
            session.session_id,
            session.expires_at,
            session.public_key.clone(),
            session.key_signature.clone(),
        );

        server.broadcast_packet_all(&CPlayerInfoUpdate::new(
            PlayerInfoFlags::INITIALIZE_CHAT.bits(),
            &[pumpkin_protocol::java::client::play::Player {
                uuid: player.gameprofile.id,
                actions: &[PlayerAction::InitializeChat(Some(InitChat {
                    session_id: session.session_id,
                    expires_at: session.expires_at,
                    public_key: session.public_key.clone(),
                    signature: session.key_signature.clone(),
                }))],
            }],
        ));
    }

    /// Whether the session's key was signed for this player with one of Mojang's keys.
    pub async fn validate_chat_session(
        &self,
        player: &Player,
        server: &Server,
        session: &SPlayerSession,
    ) -> bool {
        let Ok(key_signature) = RsaPkcs1v15Signature::try_from(session.key_signature.as_ref())
        else {
            return false;
        };

        let mut signable = Vec::new();
        signable.extend_from_slice(player.gameprofile.id.as_bytes());
        signable.extend_from_slice(&session.expires_at.to_be_bytes());
        signable.extend_from_slice(&session.public_key);

        let public_keys = server.mojang_public_keys.load_full();

        let (tx, rx) = tokio::sync::oneshot::channel();
        server.compute_pool.spawn(move || {
            let is_valid = public_keys.iter().any(|key| {
                let verifying_key = VerifyingKey::<Sha1>::new(key.clone());
                verifying_key.verify(&signable, &key_signature).is_ok()
            });
            let _ = tx.send(is_valid);
        });
        rx.await.unwrap_or(false)
    }
}
