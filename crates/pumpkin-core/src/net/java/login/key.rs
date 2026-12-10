#[allow(clippy::wildcard_imports)]
use super::*;
use pumpkin_protocol::java::{
    client::login::{CApplyOptions, CKey, CONNECTION_OPTION_ENCRYPTION},
    server::login::SKey,
};
use pumpkin_util::version::JavaMinecraftVersion;

use super::session_keys::{IvPair, SERVER_NAME, ServerKeyExchange};

impl PendingConnection {
    /// 26.4 `ServerLoginPacketListenerImpl.handleHello`: sends `ClientboundKeyPacket`.
    pub(super) async fn start_key_exchange(&mut self, should_authenticate: bool) {
        let exchange = ServerKeyExchange::new(
            JavaMinecraftVersion::V_26_4.protocol_version(),
            should_authenticate,
        );
        self.send_packet_now(&CKey::new(
            exchange.salt(),
            SERVER_NAME,
            exchange.public_key_x509(),
            exchange.authentication_requested(),
        ))
        .await;
        self.key_exchange = Some(exchange);
    }

    /// 26.4 `handleKey`: derives the session keys, checks the client's integrity digest
    /// and authenticates with the session server, then sends `ClientboundApplyOptionsPacket`.
    pub async fn handle_key(
        &mut self,
        server: &Arc<Server>,
        packet: SKey,
    ) -> Option<PacketHandlerResult> {
        debug!("Handling key");
        let Some(exchange) = self.key_exchange.take() else {
            self.kick(TextComponent::text("Unexpected key packet"))
                .await;
            return Some(PacketHandlerResult::Stop);
        };
        let Some(client_name) = self.gameprofile.as_ref().map(|p| p.name.clone()) else {
            self.kick(TextComponent::text("No `GameProfile`")).await;
            return Some(PacketHandlerResult::Stop);
        };

        let Some(keys) = exchange.create_session_keys(&packet.client_key, &client_name) else {
            self.kick(TextComponent::text("Protocol error")).await;
            return Some(PacketHandlerResult::Stop);
        };
        if !keys.verify_integrity(&packet.signature) {
            debug!(
                "Signature mismatch from '{}', potential tampering detected",
                self.address
            );
            self.kick(TextComponent::text("Protocol error")).await;
            return Some(PacketHandlerResult::Stop);
        }
        let ivs = IvPair::from_seed(&keys.integrity_digest());

        if server.advanced_config.networking.java.online_mode {
            let digest = keys.authentication_digest();
            match self.authenticate(server, &digest, &client_name).await {
                Ok(profile) => self.gameprofile = Some(profile),
                Err(error) => {
                    self.kick(super::encryption_response::auth_error_message(error))
                        .await;
                    return Some(PacketHandlerResult::Stop);
                }
            }
        }

        // applyConnectionEncryption
        self.pending_session_keys = Some((keys, ivs));
        self.send_packet_now(&CApplyOptions::new(CONNECTION_OPTION_ENCRYPTION))
            .await;
        None
    }

    /// 26.4 `handleOptionsEnabled`: switches on the cipher, then verifies and finishes.
    pub async fn handle_options_applied(
        &mut self,
        server: &Arc<Server>,
    ) -> Option<PacketHandlerResult> {
        let Some((keys, ivs)) = self.pending_session_keys.take() else {
            self.kick(TextComponent::text("Unexpected acknowledgement packet"))
                .await;
            return Some(PacketHandlerResult::Stop);
        };
        if let Err(error) = self
            .set_session_encryption(
                keys.inbound_stream_key(),
                &ivs.client_to_server,
                keys.outbound_stream_key(),
                &ivs.server_to_client,
            )
            .await
        {
            self.kick(TextComponent::text(error.to_string())).await;
            return Some(PacketHandlerResult::Stop);
        }
        self.verify_and_finish_login(server).await
    }
}
