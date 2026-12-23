#[allow(clippy::wildcard_imports)]
use super::*;
use pumpkin_util::version::JavaMinecraftVersion;

impl PendingConnection {
    /// Checks the client's decrypted verify token against the one sent with the request.
    async fn verify_encryption_token(
        &mut self,
        server: &Server,
        token: &[u8],
    ) -> Result<(), EncryptionError> {
        let Some(expected) = self.verify_token.take() else {
            return Err(EncryptionError::NoPendingVerifyToken);
        };

        let decrypted = server.decrypt(token).await?;
        if decrypted.as_slice() == expected.as_slice() {
            Ok(())
        } else {
            Err(EncryptionError::VerifyTokenMismatch)
        }
    }

    /// Decrypts the shared secret, enables encryption and authenticates the client.
    pub async fn handle_encryption_response(
        &mut self,
        server: &Arc<Server>,
        encryption_response: SEncryptionResponse,
    ) -> Option<PacketHandlerResult> {
        debug!("Handling encryption");
        if let Err(error) = self
            .verify_encryption_token(server, &encryption_response.verify_token)
            .await
        {
            debug!(
                "Rejecting encryption response from '{}': {error}",
                self.address
            );
            self.kick(TextComponent::text("Failed to verify encryption token"))
                .await;
            return Some(PacketHandlerResult::Stop);
        }

        let Ok(shared_secret) = server.decrypt(&encryption_response.shared_secret).await else {
            self.kick(TextComponent::text("Failed to decrypt shared secret"))
                .await;
            return Some(PacketHandlerResult::Stop);
        };

        if let Err(error) = self.set_encryption(&shared_secret).await {
            self.kick(TextComponent::text(error.to_string())).await;
            return Some(PacketHandlerResult::Stop);
        }

        let profile_name = {
            let Some(profile) = self.gameprofile.as_ref() else {
                self.kick(TextComponent::text("No `GameProfile`")).await;
                return Some(PacketHandlerResult::Stop);
            };
            profile.name.clone()
        };

        if server.advanced_config.networking.java.online_mode {
            let hash = server.digest_secret(&shared_secret);
            match self.authenticate(server, &hash, &profile_name).await {
                Ok(new_profile) => self.gameprofile = Some(new_profile),
                Err(error) => {
                    self.kick(auth_error_message(error)).await;
                    return Some(PacketHandlerResult::Stop);
                }
            }
        }

        self.verify_and_finish_login(server).await
    }
}

/// Vanilla `PlayerList.DUPLICATE_LOGIN_DISCONNECT_MESSAGE`
pub(in crate::net::java) fn duplicate_login_message() -> TextComponent {
    TextComponent::translate_cross(
        translation::java::MULTIPLAYER_DISCONNECT_DUPLICATE_LOGIN,
        translation::bedrock::DISCONNECTIONSCREEN_LOGGEDINOTHERLOCATION,
        [],
    )
}

/// Kick message for a failed session server check.
pub(super) fn auth_error_message(error: AuthError) -> TextComponent {
    match error {
        AuthError::FailedResponse => TextComponent::translate_cross(
            translation::java::MULTIPLAYER_DISCONNECT_AUTHSERVERS_DOWN,
            translation::bedrock::DISCONNECT_LOGINFAILEDINFO_SERVERSUNAVAILABLE,
            [],
        ),
        AuthError::UnverifiedUsername => TextComponent::translate_cross(
            translation::java::MULTIPLAYER_DISCONNECT_UNVERIFIED_USERNAME,
            translation::bedrock::DISCONNECT_LOGINFAILEDINFO_INVALIDSESSION,
            [],
        ),
        e => TextComponent::text(e.to_string()),
    }
}

impl PendingConnection {
    /// Finishes the login with the profile the session server gave, if one is known.
    pub(super) async fn verify_and_finish_login(
        &mut self,
        server: &Arc<Server>,
    ) -> Option<PacketHandlerResult> {
        let Some(profile) = self.gameprofile.clone() else {
            return Some(PacketHandlerResult::Stop);
        };

        self.finish_login(server, &profile).await
    }

    /// Tells the client to enable compression and applies it to the connection.
    pub(super) async fn enable_compression(&mut self, server: &Server) {
        if self.version.load() < JavaMinecraftVersion::V_1_8 {
            return;
        }
        let compression = server
            .advanced_config
            .networking
            .java
            .compression
            .info
            .clone();
        self.send_packet_now(&CSetCompression::new(
            pumpkin_protocol::codec::var_int::VarInt(compression.threshold as i32),
        ))
        .await;
        self.set_compression(&compression);
    }

    /// Fires the pre login event and sends the login success packet.
    pub(super) async fn finish_login(
        &mut self,
        server: &Arc<Server>,
        profile: &GameProfile,
    ) -> Option<PacketHandlerResult> {
        let mut pre_login_event =
            crate::plugin::api::events::player::async_player_pre_login::AsyncPlayerPreLoginEvent {
                player_name: profile.name.clone(),
                player_uuid: profile.id,
                ip_address: self.address,
                kick_message: TextComponent::text("Disconnected"),
                cancelled: false,
            };
        server
            .plugin_manager
            .fire(server, &mut pre_login_event)
            .await;
        if pre_login_event.cancelled {
            self.kick(pre_login_event.kick_message).await;
            return Some(PacketHandlerResult::Stop);
        }
        // Bukkit's legacy `PlayerPreLoginEvent` follows the async one.
        let mut legacy =
            crate::plugin::api::events::player::player_pre_login::PlayerPreLoginEvent {
                player_name: profile.name.clone(),
                player_uuid: profile.id,
                ip_address: self.address,
                kick_message: TextComponent::text("Disconnected"),
                cancelled: false,
            };
        server.plugin_manager.fire(server, &mut legacy).await;
        if legacy.cancelled {
            self.kick(legacy.kick_message).await;
            return Some(PacketHandlerResult::Stop);
        }

        // Vanilla `verifyLoginAndFinishConnectionSetup`: the bans, whitelist and player limit,
        // then a player with the same profile leaves for the new one.
        if let Some(reason) =
            crate::net::can_not_join(profile, &self.address, server, server.max_players()).await
        {
            self.kick(reason).await;
            return Some(PacketHandlerResult::Stop);
        }
        if !Self::evict_previous_session(server, profile).await {
            self.kick(duplicate_login_message()).await;
            return Some(PacketHandlerResult::Stop);
        }

        // 26.4 `verifyLoginAndFinishConnectionSetup`: `ClientboundSetupCompressionPacket` goes
        // first, both sides switch at login acknowledgement (`loginFinishedPacketEnableOptions`).
        let mut options = 0;
        if self.version.load() >= JavaMinecraftVersion::V_26_4
            && server.advanced_config.networking.java.compression.enabled
        {
            let compression = server
                .advanced_config
                .networking
                .java
                .compression
                .info
                .clone();
            self.send_packet_now(&CSetCompression::new(
                pumpkin_protocol::codec::var_int::VarInt(compression.threshold as i32),
            ))
            .await;
            self.pending_compression = Some(compression);
            options |= pumpkin_protocol::java::client::login::CONNECTION_OPTION_COMPRESSION;
        }

        let props = profile.properties.load();
        let packet = CLoginSuccess::new(
            &profile.id,
            &profile.name,
            &props,
            false,
            uuid::Uuid::new_v4(),
            options,
        );
        self.send_packet_now(&packet).await;
        self.login_success_sent = true;
        // Clients before 1.20.2 have no configuration state and enter play right away.
        if self.version.load() < JavaMinecraftVersion::V_1_20_2 {
            self.connection_state.store(ConnectionState::Play);
            return Some(PacketHandlerResult::ReadyToPlay(
                profile.clone(),
                self.config.clone().unwrap_or_default(),
            ));
        }
        None
    }

    /// Verifies the client with the session server and validates its profile.
    pub(super) async fn authenticate(
        &self,
        server: &Server,
        hash: &str,
        username: &str,
    ) -> Result<GameProfile, AuthError> {
        let ip = self.address.ip();
        let mut profile = authentication::authenticate(
            username,
            hash,
            &ip,
            &server.advanced_config.networking.java.authentication,
        )
        .await?;

        if let Some(actions) = &profile.profile_actions {
            if server
                .advanced_config
                .networking
                .java
                .authentication
                .player_profile
                .allow_banned_players
            {
                for allowed in &server
                    .advanced_config
                    .networking
                    .java
                    .authentication
                    .player_profile
                    .allowed_actions
                {
                    if !actions.contains(allowed) {
                        return Err(AuthError::DisallowedAction);
                    }
                }
                if !actions.is_empty() {
                    return Err(AuthError::Banned);
                }
            } else if !actions.is_empty() {
                return Err(AuthError::Banned);
            }
        }
        authentication::retain_valid_textures(
            &mut profile,
            &server
                .advanced_config
                .networking
                .java
                .authentication
                .textures,
        );
        Ok(profile)
    }
}
