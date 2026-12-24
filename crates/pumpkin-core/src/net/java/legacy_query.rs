//! Server list pings of clients older than 1.7 (vanilla `LegacyQueryHandler`).

use std::net::SocketAddr;
use std::sync::{Arc, atomic::Ordering};
use std::time::Duration;

use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_util::text::TextComponent;
use pumpkin_util::translation::Locale;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tracing::debug;

use super::handshake::accepts_connection;
use crate::{plugin::server::list_ping::ServerListPingEvent, server::Server};

const FAKE_PROTOCOL_VERSION: i32 = 127;
const UNKNOWN_HOST: &str = "unknown.invalid";

#[derive(Debug, PartialEq, Eq)]
enum LegacyPing {
    /// Before 1.4: the response is `motd§online§max`.
    Version0,
    /// 1.4 to 1.6; only 1.6 sends the address it pings.
    Version1 { host: Option<String> },
}

/// Splits a string (UTF-16BE after its length in characters) off the front of `bytes`.
fn read_legacy_string(bytes: &mut &[u8]) -> Option<String> {
    let (length, rest) = bytes.split_first_chunk::<2>()?;
    let (text, rest) = rest.split_at_checked(usize::from(u16::from_be_bytes(*length)) * 2)?;
    *bytes = rest;
    let units: Vec<u16> = text
        .as_chunks::<2>()
        .0
        .iter()
        .map(|unit| u16::from_be_bytes(*unit))
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// `None` when the first bytes of a connection are not a legacy ping.
fn parse(bytes: &[u8]) -> Option<LegacyPing> {
    let rest = bytes.strip_prefix(&[0xfe])?;
    if rest.is_empty() {
        return Some(LegacyPing::Version0);
    }
    let rest = rest.strip_prefix(&[1])?;
    if rest.is_empty() {
        return Some(LegacyPing::Version1 { host: None });
    }
    let mut rest = rest.strip_prefix(&[0xfa])?;
    if read_legacy_string(&mut rest)? != "MC|PingHost" {
        return None;
    }
    let (size, payload) = rest.split_first_chunk::<2>()?;
    if payload.len() != usize::from(u16::from_be_bytes(*size)) {
        return None;
    }
    let (protocol, mut payload) = payload.split_first()?;
    if *protocol < 73 {
        return None;
    }
    let host = read_legacy_string(&mut payload)?;
    let port = i32::from_be_bytes(*payload.first_chunk::<4>()?);
    (port <= 65535).then_some(LegacyPing::Version1 { host: Some(host) })
}

/// Vanilla `createLegacyDisconnectPacket`: the answer is the reason of a disconnect packet.
fn disconnect_packet(reason: &str) -> Vec<u8> {
    let units: Vec<u16> = reason.encode_utf16().collect();
    let mut packet = vec![0xff];
    packet.extend(u16::try_from(units.len()).unwrap_or(u16::MAX).to_be_bytes());
    packet.extend(
        units
            .iter()
            .take(usize::from(u16::MAX))
            .flat_map(|unit| unit.to_be_bytes()),
    );
    packet
}

/// Answers a legacy ping and returns whether the connection was one. Waits at most a few seconds
/// for the first bytes and leaves them unread when they are not a legacy ping.
pub async fn handle(stream: &mut TcpStream, address: SocketAddr, server: &Arc<Server>) -> bool {
    let config = &server.advanced_config.networking.java;
    if !config.enable_legacy_status
        || !server
            .management_hub
            .settings
            .status_replies
            .load(Ordering::Relaxed)
    {
        return false;
    }
    let mut buf = [0u8; 1024];
    let Ok(Ok(read)) = tokio::time::timeout(Duration::from_secs(5), stream.peek(&mut buf)).await
    else {
        return false;
    };
    let Some(ping) = parse(&buf[..read]) else {
        return false;
    };
    debug!("Legacy ping: {ping:?}");
    let host = match &ping {
        LegacyPing::Version1 { host: Some(host) } => host.as_str(),
        _ => UNKNOWN_HOST,
    };
    if !accepts_connection(&config.allowed_connection_ids, host) {
        return true;
    }

    let mut event = ServerListPingEvent::new(
        host.to_string(),
        address,
        TextComponent::text(server.motd().to_string()),
        server.max_players(),
        u32::try_from(server.get_player_count()).unwrap_or(u32::MAX),
        None,
    );
    server.plugin_manager.fire(server, &mut event).await;
    let motd = event.motd.to_legacy_string(Locale::EnUs);
    let (online, max) = (event.num_players, event.max_players);
    let body = match ping {
        LegacyPing::Version0 => format!("{motd}§{online}§{max}"),
        LegacyPing::Version1 { .. } => {
            format!("§1\0{FAKE_PROTOCOL_VERSION}\0{CURRENT_MC_VERSION}\0{motd}\0{online}\0{max}")
        }
    };
    let _ = stream.write_all(&disconnect_packet(&body)).await;
    let _ = stream.shutdown().await;
    true
}

#[cfg(test)]
mod tests {
    use super::{LegacyPing, parse};

    fn legacy_string(text: &str) -> Vec<u8> {
        super::disconnect_packet(text).split_off(1)
    }

    #[test]
    fn tells_legacy_pings_from_handshakes() {
        assert_eq!(parse(&[0xfe]), Some(LegacyPing::Version0));
        assert_eq!(parse(&[0xfe, 1]), Some(LegacyPing::Version1 { host: None }));
        // A handshake 254 bytes long starts with the same bytes.
        assert_eq!(parse(&[0xfe, 1, 0, 0x80]), None);
        assert_eq!(parse(&[16, 0]), None);
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn reads_the_host_of_a_1_6_ping() {
        let mut payload = vec![74];
        payload.extend(legacy_string("localhost"));
        payload.extend(25565i32.to_be_bytes());
        let mut ping = vec![0xfe, 1, 0xfa];
        ping.extend(legacy_string("MC|PingHost"));
        ping.extend(u16::try_from(payload.len()).unwrap().to_be_bytes());
        ping.extend(payload);
        assert_eq!(
            parse(&ping),
            Some(LegacyPing::Version1 {
                host: Some("localhost".to_string())
            })
        );
        ping.pop();
        assert_eq!(parse(&ping), None);
    }
}
