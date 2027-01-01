use std::{
    net::SocketAddr,
    num::NonZero,
    sync::{Arc, Weak},
};

use bytes::Bytes;
use crossbeam::atomic::AtomicCell;
use pumpkin_config::networking::compression::CompressionInfo;
use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_protocol::{
    ClientPacket, ConnectionState, PacketDecodeError, RawPacket, ServerPacket,
    codec::var_int::VarInt,
    java::{
        client::config::{CConfigDisconnect, CConfigKeepAlive},
        client::login::CLoginDisconnect,
        client::play::CPlayDisconnect,
        packet_decoder::TCPNetworkDecoder,
        packet_encoder::TCPNetworkEncoder,
        server::config::{
            ModListPayload, SAcceptCodeOfConduct, SAcknowledgeFinishConfig,
            SClientInformationConfig, SConfigCookieResponse, SConfigPong, SConfigResourcePack,
            SKeepAlive, SKnownPacks, SPluginMessage,
        },
    },
    packet::MultiVersionJavaPacket,
    ser::{NetworkReadExt, NetworkReadSliceExt, NetworkWriteExt, ReadingError},
};
use pumpkin_util::{Hand, text::TextComponent, version::JavaMinecraftVersion};
use tokio::{
    io::{BufReader, BufWriter},
    net::TcpStream,
};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, warn};

use crate::{
    entity::player::ChatMode,
    net::{
        EncryptionError, GameProfile, PacketHandlerResult, PacketRateLimiter, PlayerConfig,
        can_not_join,
    },
    plugin::server::packet::{JavaConnectionPacketReceivedEvent, JavaConnectionPacketSentEvent},
    server::Server,
};

use super::{JavaClient, JavaReadHalf, JavaWriteHalf};

const BRAND_CHANNEL_PREFIX: &str = "minecraft:brand";

/// How long a connection may stay silent before login finishes.
///
/// Once a player is in game, [`JavaClient::progress_player_packets`] keeps the
/// connection honest with keep-alives. Nothing plays that role beforehand, and
/// accepted sockets have no TCP keep-alive either, so a peer that stops talking
/// without closing would otherwise hold its descriptor for the lifetime of the
/// server. The timer covers silence rather than the whole handshake: it is reset
/// on every packet, so a slow but progressing login is never cut off.
const SLOW_LOGIN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
const HANDSHAKE_IDLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Vanilla `ServerCommonPacketListenerImpl.LATENCY_CHECK_INTERVAL`.
const KEEP_ALIVE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(15);

/// What the client has to answer before the configuration goes on (vanilla
/// `ConfigurationTask`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum ConfigurationTask {
    #[default]
    None,
    SynchronizeRegistries,
    CodeOfConduct,
    ResourcePack,
    JoinWorld,
}

pub struct PendingConnection {
    pub id: u64,
    pub address: SocketAddr,
    pub server_address: String,
    /// The port the client joined with (handshake), for hosted resource pack URLs.
    pub server_port: u16,
    pub version: AtomicCell<JavaMinecraftVersion>,
    pub connection_state: AtomicCell<ConnectionState>,
    pub close_token: CancellationToken,
    pub network_writer: TCPNetworkEncoder<BufWriter<JavaWriteHalf>>,
    pub network_reader: TCPNetworkDecoder<BufReader<JavaReadHalf>>,
    pub gameprofile: Option<GameProfile>,
    pub config: Option<PlayerConfig>,
    pub brand: Option<String>,
    pub mods: super::client_mods::ClientMods,
    pub packet_limiter: PacketRateLimiter,
    pub verify_token: Option<[u8; 4]>,
    /// 26.4: the exchange started by `CKey`, consumed by `SKey`.
    pub key_exchange: Option<crate::net::java::login::session_keys::ServerKeyExchange>,
    /// 26.4: keys waiting for `SOptionsApplied` (vanilla `APPLYING_ENCRYPTION`).
    pub pending_session_keys: Option<(
        crate::net::java::login::session_keys::SessionKeys,
        crate::net::java::login::session_keys::IvPair,
    )>,
    /// 26.4: compression announced with `CLoginSuccess`, switched on at login acknowledgement.
    pub pending_compression: Option<pumpkin_config::networking::compression::CompressionInfo>,
    pub vine_challenge: Option<[u8; 16]>,
    pub velocity_message_id: Option<i32>,
    /// Whether a login was started. Used to reject a second `SLoginStart`, which
    /// would otherwise replace an already authenticated profile.
    pub login_started: bool,
    /// Whether `CLoginSuccess` has been sent, mirroring vanilla's
    /// `State::PROTOCOL_SWITCHING`. Login acknowledgement is only valid after it.
    pub login_success_sent: bool,
    pub configuration_task: ConfigurationTask,
    /// When the next keep-alive of the configuration phase is due.
    keep_alive_due: Option<tokio::time::Instant>,
    /// The keep-alive the client has not answered yet.
    pending_keep_alive: Option<i64>,
    /// For the connection packet events.
    server: Weak<Server>,
}

impl PendingConnection {
    #[must_use]
    pub fn new(
        tcp_stream: TcpStream,
        address: SocketAddr,
        id: u64,
        packet_limiter: PacketRateLimiter,
        server: Weak<Server>,
    ) -> Self {
        let (read, write) = tcp_stream.into_split();
        Self::from_transport(
            Box::new(read),
            Box::new(write),
            address,
            id,
            packet_limiter,
            server,
        )
    }

    /// A connection over any byte stream, such as the in-memory pipe of an integrated server.
    #[must_use]
    pub fn from_transport(
        read: JavaReadHalf,
        write: JavaWriteHalf,
        address: SocketAddr,
        id: u64,
        packet_limiter: PacketRateLimiter,
        server: Weak<Server>,
    ) -> Self {
        Self {
            id,
            address,
            server_address: String::new(),
            server_port: 0,
            version: AtomicCell::new(CURRENT_MC_VERSION),
            connection_state: AtomicCell::new(ConnectionState::HandShake),
            close_token: CancellationToken::new(),
            network_writer: TCPNetworkEncoder::new(BufWriter::new(write)),
            network_reader: TCPNetworkDecoder::new(BufReader::new(read)),
            gameprofile: None,
            config: None,
            brand: None,
            mods: super::client_mods::ClientMods::default(),
            packet_limiter,
            login_started: false,
            login_success_sent: false,
            configuration_task: ConfigurationTask::None,
            keep_alive_due: None,
            pending_keep_alive: None,
            verify_token: None,
            key_exchange: None,
            pending_session_keys: None,
            pending_compression: None,
            vine_challenge: None,
            velocity_message_id: None,
            server,
        }
    }

    pub fn close(&self) {
        self.close_token.cancel();
    }

    pub fn is_closed(&self) -> bool {
        self.close_token.is_cancelled()
    }

    pub async fn await_close_interrupt(&self) {
        self.close_token.cancelled().await;
    }

    pub async fn set_encryption(&mut self, shared_secret: &[u8]) -> Result<(), EncryptionError> {
        let crypt_key: [u8; 16] = shared_secret
            .try_into()
            .map_err(|_| EncryptionError::SharedWrongLength)?;
        // Drain all unencrypted outgoing bytes before switching the wire cipher.
        // A failed flush is fatal; the client must not see mixed wire modes.
        self.network_writer
            .flush()
            .await
            .map_err(|err| EncryptionError::UnencryptedFlushFailed(err.to_string()))?;
        self.network_writer
            .set_encryption(&crypt_key)
            .map_err(|_| EncryptionError::AlreadyEncrypted)?;
        self.network_reader
            .set_encryption(&crypt_key)
            .map_err(|_| EncryptionError::AlreadyEncrypted)?;
        Ok(())
    }

    /// 26.4 session encryption with separate keys and IVs per direction.
    pub async fn set_session_encryption(
        &mut self,
        inbound_key: &[u8; 16],
        inbound_iv: &[u8; 16],
        outbound_key: &[u8; 16],
        outbound_iv: &[u8; 16],
    ) -> Result<(), EncryptionError> {
        self.network_writer
            .flush()
            .await
            .map_err(|err| EncryptionError::UnencryptedFlushFailed(err.to_string()))?;
        self.network_writer
            .set_encryption_with_iv(outbound_key, outbound_iv)
            .map_err(|_| EncryptionError::AlreadyEncrypted)?;
        self.network_reader
            .set_encryption_with_iv(inbound_key, inbound_iv)
            .map_err(|_| EncryptionError::AlreadyEncrypted)?;
        Ok(())
    }

    pub fn set_compression(&mut self, compression: &CompressionInfo) {
        if compression.level > 9 {
            error!("Invalid compression level! Clients will not be able to read this!");
        }

        self.network_reader
            .set_compression(compression.threshold as usize);

        self.network_writer
            .set_compression((compression.threshold as usize, compression.level));
    }

    pub async fn get_packet(&mut self) -> Option<RawPacket> {
        let close_token = self.close_token.clone();
        let translating_server = self.translating_server();
        // Vanilla `ServerConfigurationPacketListenerImpl.tick` keeps the connection alive, so a
        // player may take their time with a resource pack or the code of conduct.
        let keeps_alive = self.connection_state.load() == ConnectionState::Config;
        let mut due = *self
            .keep_alive_due
            .get_or_insert_with(|| tokio::time::Instant::now() + KEEP_ALIVE_INTERVAL);
        if !keeps_alive {
            self.keep_alive_due = None;
        }

        let packet_result = {
            let idle = tokio::time::sleep(HANDSHAKE_IDLE_TIMEOUT);
            let read = self.network_reader.get_raw_packet();
            tokio::pin!(idle, read);
            loop {
                tokio::select! {
                    () = close_token.cancelled() => {
                        debug!("Canceling pending connection packet processing");
                        return None;
                    },
                    () = &mut idle => {
                        debug!(
                            "Client {} sent nothing for {}s before finishing login, dropping it",
                            self.id,
                            HANDSHAKE_IDLE_TIMEOUT.as_secs()
                        );
                        return None;
                    },
                    () = tokio::time::sleep_until(due), if keeps_alive => {
                        if self.pending_keep_alive.is_some() {
                            break None;
                        }
                        let id = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |time| time.as_millis() as i64);
                        self.pending_keep_alive = Some(id);
                        due += KEEP_ALIVE_INTERVAL;
                        self.keep_alive_due = Some(due);

                        let mut packet = Vec::new();
                        if let Err(err) = JavaClient::write_packet_for_version(
                            &CConfigKeepAlive::new(id),
                            CURRENT_MC_VERSION,
                            &mut packet,
                        ) {
                            error!("Failed to write packet: {err:?}");
                            continue;
                        }
                        let (packet, extras) = Self::fire_packet_sent(
                            translating_server.as_ref(),
                            self.id,
                            self.version.load(),
                            ConnectionState::Config,
                            Bytes::from(packet),
                        )
                        .await;
                        for packet in packet.into_iter().chain(extras) {
                            if let Err(err) = self.network_writer.write_packet(packet).await {
                                warn!("Failed to send packet to client {}: {err}", self.id);
                                return None;
                            }
                        }
                        if let Err(err) = self.network_writer.flush().await {
                            warn!("Failed to flush packet for client {}: {err}", self.id);
                            return None;
                        }
                    },
                    res = &mut read => break Some(res),
                }
            }
        };

        let Some(packet_result) = packet_result else {
            self.kick_timed_out().await;
            return None;
        };
        match packet_result {
            Ok(packet) => Some(packet),
            Err(err) => {
                if !matches!(err, PacketDecodeError::ConnectionClosed) {
                    debug!("Failed to decode packet from client {}: {}", self.id, err);
                    let text = format!("Error while reading incoming packet {err}");
                    self.kick(TextComponent::text(text)).await;
                }
                None
            }
        }
    }

    /// Server for the connection packet events, only for clients below 26.3 after handshake.
    fn translating_server(&self) -> Option<Arc<Server>> {
        if self.version.load() == CURRENT_MC_VERSION
            || self.connection_state.load() == ConnectionState::HandShake
        {
            return None;
        }
        self.server.upgrade()
    }

    /// Encoded as 26.3. `JavaConnectionPacketSentEvent` can rewrite it.
    pub async fn send_packet_now<P: ClientPacket>(&mut self, packet: &P) {
        let mut packet_buf = Vec::new();
        if let Err(err) =
            JavaClient::write_packet_for_version(packet, CURRENT_MC_VERSION, &mut packet_buf)
        {
            error!("Failed to write packet: {err:?}");
            return;
        }
        let (payload, extras) = self.translate_outgoing(Bytes::from(packet_buf)).await;
        if let Some(payload) = payload
            && let Err(err) = self.network_writer.write_packet(payload).await
        {
            warn!("Failed to send packet to client {}: {}", self.id, err);
            self.close();
            return;
        }
        for extra in extras {
            if let Err(err) = self.network_writer.write_packet(extra).await {
                warn!("Failed to send extra packet to client {}: {}", self.id, err);
                self.close();
                return;
            }
        }
        if let Err(err) = self.network_writer.flush().await {
            warn!("Failed to flush packet for client {}: {}", self.id, err);
            self.close();
        }
    }

    fn frame_raw_packet(packet_id: i32, payload: &[u8]) -> Option<Bytes> {
        let mut framed = Vec::with_capacity(5 + payload.len());
        framed.write_var_int(&VarInt(packet_id)).ok()?;
        framed.extend_from_slice(payload);
        Some(framed.into())
    }

    /// Vanilla `ServerCommonPacketListenerImpl.TIMEOUT_DISCONNECTION_MESSAGE`.
    async fn kick_timed_out(&mut self) {
        self.kick(TextComponent::translate_cross(
            pumpkin_data::translation::java::DISCONNECT_TIMEOUT,
            pumpkin_data::translation::bedrock::DISCONNECT_TIMEOUT,
            [],
        ))
        .await;
    }

    /// `JavaConnectionPacketSentEvent` with the 26.3 packet. `(None, extras)` when cancelled.
    async fn translate_outgoing(&self, packet_data: Bytes) -> (Option<Bytes>, Vec<Bytes>) {
        Self::fire_packet_sent(
            self.translating_server().as_ref(),
            self.id,
            self.version.load(),
            self.connection_state.load(),
            packet_data,
        )
        .await
    }

    async fn fire_packet_sent(
        server: Option<&Arc<Server>>,
        connection_id: u64,
        version: JavaMinecraftVersion,
        state: ConnectionState,
        packet_data: Bytes,
    ) -> (Option<Bytes>, Vec<Bytes>) {
        let Some(server) = server else {
            return (Some(packet_data), Vec::new());
        };
        if !server
            .plugin_manager
            .has_handlers::<JavaConnectionPacketSentEvent>()
        {
            return (Some(packet_data), Vec::new());
        }

        let mut reader = &packet_data[..];
        let Ok(packet_id) = reader.get_var_int() else {
            return (Some(packet_data), Vec::new());
        };
        let payload = packet_data.slice(packet_data.len() - reader.len()..);
        let mut event =
            JavaConnectionPacketSentEvent::new(connection_id, version, state, packet_id.0, payload);
        server.plugin_manager.fire(server, &mut event).await;
        let extras = event
            .extra_packets
            .iter()
            .filter_map(|(id, payload)| Self::frame_raw_packet(*id, payload))
            .collect();
        if event.cancelled {
            return (None, extras);
        }

        (
            Self::frame_raw_packet(event.packet_id, &event.payload),
            extras,
        )
    }

    /// `JavaConnectionPacketReceivedEvent` with the client's packet; handlers rewrite it to 26.3.
    /// `None` when cancelled.
    async fn translate_incoming(&self, packet: &RawPacket) -> Option<RawPacket> {
        let unchanged = || RawPacket {
            id: packet.id,
            payload: packet.payload.clone(),
        };
        let Some(server) = self.translating_server() else {
            return Some(unchanged());
        };
        if !server
            .plugin_manager
            .has_handlers::<JavaConnectionPacketReceivedEvent>()
        {
            return Some(unchanged());
        }

        let mut event = JavaConnectionPacketReceivedEvent::new(
            self.id,
            self.version.load(),
            self.connection_state.load(),
            packet.id,
            packet.payload.clone(),
        );
        server.plugin_manager.fire(&server, &mut event).await;
        (!event.cancelled).then(|| RawPacket {
            id: event.packet_id,
            payload: event.payload,
        })
    }

    pub async fn kick(&mut self, reason: TextComponent) {
        match self.connection_state.load() {
            ConnectionState::Login | ConnectionState::Transfer => {
                self.send_packet_now(&CLoginDisconnect::new(
                    serde_json::to_string(&reason.0).unwrap_or_else(|_| String::new()),
                ))
                .await;
            }
            ConnectionState::Config => {
                self.send_packet_now(&CConfigDisconnect::new(&reason)).await;
            }
            ConnectionState::Play => {
                self.send_packet_now(&CPlayDisconnect::new(&reason)).await;
            }
            _ => {}
        }
        debug!("Closing connection for {}", self.id);
        self.close();
    }

    async fn read_haproxy_header(&mut self) -> bool {
        let Some(reader) = self.network_reader.reader_mut() else {
            return false;
        };
        let close_token = self.close_token.clone();
        let result = tokio::select! {
            () = close_token.cancelled() => {
                debug!("Canceling pending connection HAProxy header read");
                return false;
            },
            () = tokio::time::sleep(HANDSHAKE_IDLE_TIMEOUT) => {
                debug!(
                    "Client {} sent no HAProxy header for {}s, dropping it",
                    self.id,
                    HANDSHAKE_IDLE_TIMEOUT.as_secs()
                );
                return false;
            },
            res = crate::net::proxy::haproxy::read_header(reader) => res,
        };

        match result {
            Ok(Some(address)) => {
                debug!("Updated address from HAProxy header for client {}", self.id);
                self.address = address;
                true
            }
            Ok(None) => true,
            Err(err) => {
                debug!(
                    "Failed to read HAProxy header from client {}: {}",
                    self.id, err
                );
                false
            }
        }
    }

    pub async fn handle_login_sequence(&mut self, server: &Arc<Server>) -> PacketHandlerResult {
        if server.advanced_config.networking.proxy.enabled
            && server.advanced_config.networking.proxy.haproxy.enabled
            && !self.read_haproxy_header().await
        {
            return PacketHandlerResult::Stop;
        }

        let mut login_deadline = None;
        loop {
            // Vanilla `ServerLoginPacketListenerImpl.tick`: a login may take 600 ticks.
            let packet = if self.connection_state.load() == ConnectionState::Login {
                let deadline = *login_deadline
                    .get_or_insert_with(|| tokio::time::Instant::now() + SLOW_LOGIN_TIMEOUT);
                let Ok(packet) = tokio::time::timeout_at(deadline, self.get_packet()).await else {
                    self.kick(TextComponent::translate_cross(
                        pumpkin_data::translation::java::MULTIPLAYER_DISCONNECT_SLOW_LOGIN,
                        pumpkin_data::translation::java::MULTIPLAYER_DISCONNECT_SLOW_LOGIN,
                        [],
                    ))
                    .await;
                    break;
                };
                packet
            } else {
                self.get_packet().await
            };
            let Some(packet) = packet else {
                break;
            };
            if !self.packet_limiter.check_packet() {
                warn!(
                    "Pending client {} exceeded packet rate limit (rate: {}/s)",
                    self.id,
                    self.packet_limiter.max_rate()
                );
                self.kick(TextComponent::text(
                    server
                        .advanced_config
                        .networking
                        .java
                        .packet_limiter
                        .kick_message
                        .clone(),
                ))
                .await;
                return PacketHandlerResult::Stop;
            }

            match self.handle_packet(server, &packet).await {
                Ok(result) => {
                    if let Some(result) = result {
                        return result;
                    }
                }
                Err(error) => {
                    let text = format!("Error while reading incoming packet {error}");
                    debug!(
                        "Failed to read incoming packet with id {}: {}",
                        packet.id, error
                    );
                    self.kick(TextComponent::text(text)).await;
                }
            }
        }
        PacketHandlerResult::Stop
    }

    pub async fn handle_packet(
        &mut self,
        server: &Arc<Server>,
        packet: &RawPacket,
    ) -> Result<Option<PacketHandlerResult>, ReadingError> {
        let Some(packet) = self.translate_incoming(packet).await else {
            return Ok(None);
        };
        let packet = &packet;
        match self.connection_state.load() {
            ConnectionState::HandShake => self.handle_handshake_packet(server, packet).await,
            ConnectionState::Status => self.handle_status_packet(server, packet).await,
            ConnectionState::Login | ConnectionState::Transfer => {
                self.handle_login_packet(server, packet).await
            }
            ConnectionState::Config => self.handle_config_packet(server, packet).await,
            ConnectionState::Play => Ok(None),
        }
    }

    async fn handle_handshake_packet(
        &mut self,
        server: &Arc<Server>,
        packet: &RawPacket,
    ) -> Result<Option<PacketHandlerResult>, ReadingError> {
        debug!("Handling handshake group");
        let mut payload = &packet.payload[..];
        match packet.id {
            0 => {
                self.handle_handshake(
                    server,
                    pumpkin_protocol::java::server::handshake::SHandShake::read(
                        &mut payload,
                        &CURRENT_MC_VERSION,
                    )?,
                )
                .await;
                Ok(None)
            }
            _ => Err(ReadingError::Message(format!(
                "Failed to handle packet id {} in Handshake State",
                packet.id
            ))),
        }
    }

    async fn handle_status_packet(
        &mut self,
        server: &Arc<Server>,
        packet: &RawPacket,
    ) -> Result<Option<PacketHandlerResult>, ReadingError> {
        debug!("Handling status group");
        let mut payload = &packet.payload[..];
        let version = CURRENT_MC_VERSION;

        match packet.id {
            id if id == pumpkin_protocol::java::server::status::SStatusRequest::to_id(version) => {
                self.handle_status_request(server).await;
                Ok(None)
            }
            id if id
                == pumpkin_protocol::java::server::status::SStatusPingRequest::to_id(version) =>
            {
                self.handle_ping_request(
                    pumpkin_protocol::java::server::status::SStatusPingRequest::read(
                        &mut payload,
                        &version,
                    )?,
                )
                .await;
                Ok(None)
            }
            _ => Err(ReadingError::Message(format!(
                "Failed to handle java client packet id {} in Status State",
                packet.id
            ))),
        }
    }

    async fn handle_login_packet(
        &mut self,
        server: &Arc<Server>,
        packet: &RawPacket,
    ) -> Result<Option<PacketHandlerResult>, ReadingError> {
        debug!("Handling login group");
        let mut payload = &packet.payload[..];
        let version = CURRENT_MC_VERSION;

        match packet.id {
            id if id == pumpkin_protocol::java::server::login::SLoginStart::to_id(version) => {
                Ok(self
                    .handle_login_start(
                        server,
                        pumpkin_protocol::java::server::login::SLoginStart::read(
                            &mut payload,
                            &version,
                        )?,
                    )
                    .await)
            }
            id if id == pumpkin_protocol::java::server::login::SKey::to_id(version)
                && self.version.load() >= JavaMinecraftVersion::V_26_4 =>
            {
                Ok(self
                    .handle_key(
                        server,
                        pumpkin_protocol::java::server::login::SKey::read(&mut payload, &version)?,
                    )
                    .await)
            }
            id if id == pumpkin_protocol::java::server::login::SOptionsApplied::to_id(version) => {
                Ok(self.handle_options_applied(server).await)
            }
            id if id
                == pumpkin_protocol::java::server::login::SEncryptionResponse::to_id(version) =>
            {
                Ok(self
                    .handle_encryption_response(
                        server,
                        pumpkin_protocol::java::server::login::SEncryptionResponse::read(
                            &mut payload,
                            &version,
                        )?,
                    )
                    .await)
            }
            id if id
                == pumpkin_protocol::java::server::login::SLoginPluginResponse::to_id(version) =>
            {
                Ok(self
                    .handle_plugin_response(
                        server,
                        pumpkin_protocol::java::server::login::SLoginPluginResponse::read(
                            &mut payload,
                            &version,
                        )?,
                    )
                    .await)
            }
            id if id
                == pumpkin_protocol::java::server::login::SLoginCookieResponse::to_id(version) =>
            {
                self.handle_login_cookie_response(
                    &pumpkin_protocol::java::server::login::SLoginCookieResponse::read(
                        &mut payload,
                        &version,
                    )?,
                );
                Ok(None)
            }
            id if id
                == pumpkin_protocol::java::server::login::SLoginAcknowledged::to_id(version) =>
            {
                // Paper `PlayerConnectionInitialConfigureEvent`
                self.connection_event(server, |name, uuid| {
                    crate::plugin::api::events::player::player_connection_initial_configure::PlayerConnectionInitialConfigureEvent {
                        name,
                        uuid,
                    }
                })
                .await;
                Ok(self.handle_login_acknowledged(server).await)
            }
            _ => Err(ReadingError::Message(format!(
                "Failed to handle packet id {} in Login State",
                packet.id
            ))),
        }
    }

    /// Fires a connection event with the profile's name and uuid when a plugin listens to it.
    async fn connection_event<E: crate::plugin::api::events::Payload + Send + Sync + 'static>(
        &self,
        server: &Arc<Server>,
        event: impl FnOnce(String, String) -> E,
    ) -> Option<E> {
        if !server.plugin_manager.has_handlers::<E>() {
            return None;
        }
        let profile = self.gameprofile.as_ref()?;
        let mut event = event(profile.name.clone(), profile.id.to_string());
        server.plugin_manager.fire(server, &mut event).await;
        Some(event)
    }

    #[allow(clippy::too_many_lines)]
    async fn handle_config_packet(
        &mut self,
        server: &Arc<Server>,
        packet: &RawPacket,
    ) -> Result<Option<PacketHandlerResult>, ReadingError> {
        debug!("Handling config group");
        let mut payload = &packet.payload[..];
        let version = CURRENT_MC_VERSION;

        match packet.id {
            id if id == SClientInformationConfig::to_id(version) => {
                self.handle_client_information_config(SClientInformationConfig::read(
                    &mut payload,
                    &version,
                )?)
                .await;
                Ok(None)
            }
            id if id == SPluginMessage::to_id(version) => {
                self.handle_plugin_message(SPluginMessage::read(&mut payload, &version)?)
                    .await;
                Ok(None)
            }
            id if id == SAcknowledgeFinishConfig::to_id(version) => {
                self.finish_configuration_task(ConfigurationTask::JoinWorld)?;
                let Some(profile) = self.gameprofile.clone() else {
                    return Ok(Some(PacketHandlerResult::Stop));
                };
                let config = self.config.clone().unwrap_or_default();
                self.connection_state.store(ConnectionState::Play);
                if server.get_player_by_uuid(profile.id).is_some() {
                    self.kick(super::login::encryption_response::duplicate_login_message())
                        .await;
                    return Ok(Some(PacketHandlerResult::Stop));
                }
                let mut reason =
                    can_not_join(&profile, &self.address, server, server.max_players()).await;
                // Paper `PlayerConnectionValidateLoginEvent`
                if let Some(event) = self
                    .connection_event(server, |name, uuid| {
                        crate::plugin::api::events::player::player_connection_validate_login::PlayerConnectionValidateLoginEvent {
                            name,
                            uuid,
                            kick_message: reason.clone().map(TextComponent::get_text),
                        }
                    })
                    .await
                {
                    let original = reason.clone().map(TextComponent::get_text);
                    if event.kick_message != original {
                        reason = event.kick_message.map(TextComponent::text);
                    }
                }
                if let Some(reason) = reason {
                    self.kick(reason).await;
                    Ok(Some(PacketHandlerResult::Stop))
                } else {
                    Ok(Some(PacketHandlerResult::ReadyToPlay(profile, config)))
                }
            }
            id if id == SKnownPacks::to_id(version) => {
                self.finish_configuration_task(ConfigurationTask::SynchronizeRegistries)?;
                // Paper `AsyncPlayerConnectionConfigureEvent`: configuration finishes once the
                // handlers ran
                self.connection_event(server, |name, uuid| {
                    crate::plugin::api::events::player::async_player_connection_configure::AsyncPlayerConnectionConfigureEvent {
                        name,
                        uuid,
                    }
                })
                .await;
                self.handle_known_packs(server).await;
                Ok(None)
            }
            id if id == SKeepAlive::to_id(version) => {
                let keep_alive = SKeepAlive::read(&mut payload, &version)?;
                // Vanilla `handleKeepAlive`: any other answer is a timeout.
                if self.pending_keep_alive.take() != Some(keep_alive.keep_alive_id) {
                    self.kick_timed_out().await;
                }
                Ok(None)
            }
            id if id == SConfigResourcePack::to_id(version) => {
                self.handle_resource_pack_response(
                    server,
                    SConfigResourcePack::read(&mut payload, &version)?,
                )
                .await;
                Ok(None)
            }
            id if id == SConfigCookieResponse::to_id(version) => {
                self.handle_config_cookie_response(&SConfigCookieResponse::read(
                    &mut payload,
                    &version,
                )?);
                Ok(None)
            }
            id if id == SConfigPong::to_id(version) => {
                let _pong = SConfigPong::read(&mut payload, &version)?;
                Ok(None)
            }
            id if id == SAcceptCodeOfConduct::to_id(version) => {
                let _accept = SAcceptCodeOfConduct::read(&mut payload, &version)?;
                self.finish_configuration_task(ConfigurationTask::CodeOfConduct)?;
                self.start_resource_pack(server).await;
                Ok(None)
            }
            _ => Err(ReadingError::Message(format!(
                "Failed to handle packet id {} in Config State",
                packet.id
            ))),
        }
    }

    /// Vanilla `finishCurrentTask`: an answer nothing asked for ends the connection.
    fn finish_configuration_task(&mut self, task: ConfigurationTask) -> Result<(), ReadingError> {
        if self.configuration_task != task {
            return Err(ReadingError::Message(format!(
                "Unexpected request for task finish, current task: {:?}, requested: {task:?}",
                self.configuration_task
            )));
        }
        self.configuration_task = ConfigurationTask::None;
        Ok(())
    }

    pub async fn handle_client_information_config(
        &mut self,
        client_information: SClientInformationConfig<'_>,
    ) {
        debug!("Handling client settings");
        if let (Ok(main_hand), Ok(chat_mode)) = (
            Hand::try_from(client_information.main_hand.0),
            ChatMode::try_from(client_information.chat_mode.0),
        ) {
            self.config = Some(PlayerConfig {
                locale: client_information.locale.to_string(),
                view_distance: NonZero::new(client_information.view_distance as u8)
                    .unwrap_or(NonZero::<u8>::MIN),
                chat_mode,
                chat_colors: client_information.chat_colors,
                skin_parts: client_information.skin_parts,
                main_hand,
                text_filtering: client_information.text_filtering,
                server_listing: client_information.server_listing,
            });
        } else {
            self.kick(TextComponent::text("Invalid hand or chat type"))
                .await;
        }
    }

    pub async fn handle_plugin_message(&mut self, plugin_message: SPluginMessage<'_>) {
        debug!("Handling plugin message");
        if plugin_message.channel.starts_with(BRAND_CHANNEL_PREFIX) {
            debug!("Got a client brand");
            let mut brand_slice = plugin_message.data;
            match brand_slice.get_str_bounded_borrowed(256) {
                Ok(brand) => self.brand = Some(brand.to_string()),
                Err(e) => self.kick(TextComponent::text(e.to_string())).await,
            }
        } else if plugin_message.channel == ModListPayload::CHANNEL {
            let added = ModListPayload::read(plugin_message.data)
                .map_err(|e| e.to_string())
                .and_then(|list| self.mods.append(list));
            if let Err(e) = added {
                self.kick(TextComponent::text(e)).await;
            }
        }
    }

    pub async fn handle_resource_pack_response(
        &mut self,
        server: &Server,
        packet: SConfigResourcePack,
    ) {
        let resource_config = &server.advanced_config.resource_pack.java;
        if self.configuration_task == ConfigurationTask::ResourcePack {
            use pumpkin_protocol::java::server::config::ResourcePackResponseResult;
            // Vanilla `handleResourcePackResponse`: only a declined required pack disconnects;
            // every other final answer goes on (the client itself leaves when a required pack
            // did not load).
            match packet.response_result() {
                ResourcePackResponseResult::Accepted | ResourcePackResponseResult::Downloaded => {}
                ResourcePackResponseResult::Declined if resource_config.force => {
                    self.kick(TextComponent::translate_cross(
                        pumpkin_data::translation::java::MULTIPLAYER_REQUIREDTEXTUREPROMPT_DISCONNECT,
                        pumpkin_data::translation::java::MULTIPLAYER_REQUIREDTEXTUREPROMPT_DISCONNECT,
                        [],
                    ))
                    .await;
                }
                _ => self.join_world().await,
            }
        }
    }

    pub fn handle_config_cookie_response(&self, packet: &SConfigCookieResponse<'_>) {
        debug!(
            "Received cookie_response[config]: key: \"{}\", payload_length: \"{:?}\"",
            packet.key,
            packet.payload.as_ref().map(|p| p.len())
        );
    }
}
