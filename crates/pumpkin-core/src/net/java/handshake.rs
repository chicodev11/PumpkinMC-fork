use pumpkin_data::{
    packet::{CURRENT_MC_VERSION, LOWEST_SUPPORTED_MC_VERSION},
    translation,
};
use pumpkin_protocol::{ConnectionState, java::server::handshake::SHandShake};
use pumpkin_util::{text::TextComponent, version::JavaMinecraftVersion};
use tracing::debug;

use crate::{net::java::pending::PendingConnection, server::Server};
use std::sync::{Arc, atomic::Ordering};

/// Vanilla `QueryProperties.unescape` (`URLDecoder`): `+` is a space, `%XX` a byte.
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = text
            .get(i + 1..i + 3)
            .filter(|_| bytes[i] == b'%')
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(byte) = hex {
            out.push(byte);
            i += 3;
        } else {
            out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The value of `key` in the properties a 26.4 client appends to the server address
/// (`host?key=value&key2=value2`, vanilla `ServerConnectionDetails.fromIntentPacket`).
fn connection_property(server_address: &str, key: &str) -> Option<String> {
    // Forge and proxies append data after a NUL.
    let address = server_address.split('\0').next()?;
    let (_, properties) = address.split_once('?')?;
    properties
        .split('&')
        .map(|property| property.split_once('=').unwrap_or((property, "")))
        .rfind(|(name, _)| unescape(name) == key)
        .map(|(_, value)| unescape(value))
}

/// Vanilla `DedicatedServer.acceptsConnection`.
#[must_use]
pub fn accepts_connection(allowed_ids: &[String], server_address: &str) -> bool {
    allowed_ids.is_empty()
        || connection_property(server_address, "_id").is_some_and(|id| allowed_ids.contains(&id))
}

impl PendingConnection {
    pub async fn handle_handshake(&mut self, server: &Arc<Server>, handshake: SHandShake) {
        let version = handshake.protocol_version.0 as u32;
        self.server_address = handshake.server_address.to_string();
        self.server_port = handshake.server_port;
        self.version
            .store(JavaMinecraftVersion::from_protocol(version));

        debug!("Handshake: next state is {:?}", &handshake.next_state);
        self.connection_state.store(handshake.next_state);
        if !accepts_connection(
            &server
                .advanced_config
                .networking
                .java
                .allowed_connection_ids,
            &self.server_address,
        ) {
            self.kick(TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_REJECTED,
                translation::java::MULTIPLAYER_DISCONNECT_REJECTED,
                [],
            ))
            .await;
            return;
        }
        if handshake.next_state == ConnectionState::Status
            && !server
                .management_hub
                .settings
                .status_replies
                .load(Ordering::Relaxed)
        {
            debug!("Ignoring status request");
            self.close();
            return;
        }
        // Paper `PlayerHandshakeEvent`: a plugin handling the handshake (it stays cancelled
        // otherwise) may rewrite the server address (for example to read proxy data) or refuse it
        if handshake.next_state != ConnectionState::Status {
            use crate::plugin::api::events::player::player_handshake::PlayerHandshakeEvent;
            if server.plugin_manager.has_handlers::<PlayerHandshakeEvent>() {
                let mut event = PlayerHandshakeEvent {
                    original_handshake: self.server_address.clone(),
                    server_hostname: self.server_address.clone(),
                    failed: false,
                    fail_message: "If you wish to use IP forwarding, please enable it in your BungeeCord config as well!".to_string(),
                    cancelled: true,
                };
                server.plugin_manager.fire(server, &mut event).await;
                if !event.cancelled {
                    if event.failed {
                        self.kick(TextComponent::text(event.fail_message)).await;
                        return;
                    }
                    self.server_address = event.server_hostname;
                }
            }
        }
        if handshake.next_state == ConnectionState::Transfer
            && !server.basic_config.accepts_transfers
        {
            self.kick(TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_TRANSFERS_DISABLED,
                translation::java::MULTIPLAYER_DISCONNECT_TRANSFERS_DISABLED,
                [],
            ))
            .await;
            return;
        }
        if self.connection_state.load() != ConnectionState::Status {
            let protocol = version;
            // A plugin translating this version (see `register_java_versions`) admits it.
            if server
                .plugin_manager
                .java_versions
                .admits_protocol(protocol)
            {
                return;
            }
            // Vanilla: only clients older than 1.16.5 are "outdated", all others "incompatible".
            if protocol < 754 {
                self.kick(TextComponent::translate_cross(
                    translation::java::MULTIPLAYER_DISCONNECT_OUTDATED_CLIENT,
                    translation::bedrock::DISCONNECTIONSCREEN_OUTDATEDCLIENT,
                    [TextComponent::text(CURRENT_MC_VERSION.to_string())],
                ))
                .await;
            } else if protocol < LOWEST_SUPPORTED_MC_VERSION.protocol_version() as u32
                || protocol > CURRENT_MC_VERSION.protocol_version() as u32
            {
                self.kick(TextComponent::translate_cross(
                    translation::java::MULTIPLAYER_DISCONNECT_INCOMPATIBLE,
                    translation::bedrock::DISCONNECTIONSCREEN_OUTDATEDSERVER,
                    [TextComponent::text(CURRENT_MC_VERSION.to_string())],
                ))
                .await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::accepts_connection;

    #[test]
    fn connection_ids() {
        let ids = ["a b".to_string(), "c".to_string()];
        assert!(accepts_connection(&[], "localhost"));
        assert!(!accepts_connection(&ids, "localhost"));
        assert!(!accepts_connection(&ids, "localhost?_id=d"));
        assert!(accepts_connection(&ids, "localhost?_id=c"));
        assert!(accepts_connection(
            &ids,
            "localhost?_o=x%3A1&_id=a+b\0FML3\0"
        ));
        assert!(accepts_connection(&ids, "localhost?_id=a%20b"));
    }
}
