//! Vanilla `server.properties` support.
//!
//! When the file exists next to the server, its keys are applied on top of `pumpkin.toml`, so
//! panels and tools that edit `server.properties` work.

use std::net::IpAddr;
use std::num::NonZero;
use std::str::FromStr;

use pumpkin_util::world_seed::Seed;
use pumpkin_util::{Difficulty, GameMode, PermissionLvl};

use crate::PumpkinConfig;

/// Parses Java `.properties` text into key/value pairs.
///
/// Handles `#`/`!` comments, `=` or `:` separators and backslash escapes.
#[must_use]
pub fn parse_properties(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut logical = String::new();
    for raw in text.lines() {
        let line = raw.trim_start();
        if logical.is_empty() && (line.is_empty() || line.starts_with('#') || line.starts_with('!'))
        {
            continue;
        }
        // An odd number of trailing backslashes continues the line.
        let trailing = line.chars().rev().take_while(|c| *c == '\\').count();
        if trailing % 2 == 1 {
            logical.push_str(&line[..line.len() - 1]);
            continue;
        }
        logical.push_str(line);
        let entry = std::mem::take(&mut logical);
        let mut key = String::new();
        let mut chars = entry.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(next) = chars.next() {
                        key.push(unescape(next, &mut chars));
                    }
                }
                '=' | ':' => break,
                c if c.is_whitespace() => {
                    while chars.peek().is_some_and(|c| c.is_whitespace()) {
                        chars.next();
                    }
                    if chars.peek().is_some_and(|c| *c == '=' || *c == ':') {
                        chars.next();
                    }
                    break;
                }
                c => key.push(c),
            }
        }
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        let mut value = String::new();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(next) = chars.next() {
                    value.push(unescape(next, &mut chars));
                }
            } else {
                value.push(c);
            }
        }
        pairs.push((key, value));
    }
    pairs
}

fn unescape(c: char, rest: &mut std::iter::Peekable<std::str::Chars<'_>>) -> char {
    match c {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        'f' => '\u{c}',
        'u' => {
            let hex: String = (0..4).filter_map(|_| rest.next()).collect();
            u32::from_str_radix(&hex, 16)
                .ok()
                .and_then(char::from_u32)
                .unwrap_or('\u{fffd}')
        }
        other => other,
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn distance(value: &str) -> Option<NonZero<u8>> {
    let n: u8 = value.trim().parse().ok()?;
    NonZero::new(n.clamp(2, 32))
}

/// A comma-separated list without empty entries.
fn list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_string)
        .collect()
}

impl PumpkinConfig {
    /// Applies vanilla `server.properties` keys.
    ///
    /// Returns the keys that were present but could not be used (unknown or a bad value).
    pub fn apply_server_properties(&mut self, text: &str) -> Vec<String> {
        let mut skipped = Vec::new();
        for (key, value) in parse_properties(text) {
            if !self.apply_property(&key, &value) {
                skipped.push(key);
            }
        }
        skipped
    }

    #[allow(clippy::too_many_lines)]
    fn apply_property(&mut self, key: &str, value: &str) -> bool {
        let basic = &mut self.basic;
        let net = &mut self.advanced.networking;
        let applied = match key {
            "server-port" => value.trim().parse::<u16>().ok().map(|port| {
                net.java.address.set_port(port);
            }),
            "server-ip" => {
                if value.trim().is_empty() {
                    Some(())
                } else {
                    IpAddr::from_str(value.trim()).ok().map(|ip| {
                        net.java.address.set_ip(ip);
                    })
                }
            }
            "motd" => {
                net.java.motd = value.to_string();
                Some(())
            }
            "status-contact-details" => {
                net.java.status_contact_details = value.to_string();
                Some(())
            }
            "enable-legacy-status" => parse_bool(value).map(|b| net.java.enable_legacy_status = b),
            "allowed-connection-ids" => {
                net.java.allowed_connection_ids = value
                    .split(',')
                    .filter(|id| !id.is_empty())
                    .map(str::to_string)
                    .collect();
                Some(())
            }
            "max-players" => value.trim().parse().ok().map(|n| net.java.max_players = n),
            "online-mode" => parse_bool(value).map(|b| {
                net.java.online_mode = b;
                if b {
                    net.java.encryption = true;
                }
            }),
            "view-distance" => distance(value).map(|d| net.java.view_distance = d),
            "simulation-distance" => distance(value).map(|d| net.java.simulation_distance = d),
            "difficulty" => {
                let v = value.trim();
                Difficulty::from_str(v)
                    .ok()
                    .or(match v {
                        "0" => Some(Difficulty::Peaceful),
                        "1" => Some(Difficulty::Easy),
                        "2" => Some(Difficulty::Normal),
                        "3" => Some(Difficulty::Hard),
                        _ => None,
                    })
                    .map(|d| basic.default_difficulty = d)
            }
            "gamemode" => GameMode::from_str(value.trim())
                .ok()
                .map(|g| basic.default_gamemode = g),
            "force-gamemode" => parse_bool(value).map(|b| basic.force_gamemode = b),
            "hardcore" => parse_bool(value).map(|b| basic.hardcore = b),
            "level-name" => (!value.trim().is_empty()).then(|| {
                basic.default_level_name = value.trim().to_string();
            }),
            "level-seed" => {
                if !value.trim().is_empty() {
                    basic.seed = Seed::from(value);
                }
                Some(())
            }
            "level-type" => {
                basic.level_type = value.trim().to_lowercase();
                Some(())
            }
            "generator-settings" => {
                basic.generator_settings = value.to_string();
                Some(())
            }
            "generate-structures" => parse_bool(value).map(|b| basic.generate_structures = b),
            "pause-when-empty-seconds" => value
                .trim()
                .parse()
                .ok()
                .map(|n| basic.pause_when_empty_seconds = n),
            "player-idle-timeout" => value
                .trim()
                .parse()
                .ok()
                .map(|n| basic.player_idle_timeout = n),
            "entity-broadcast-range-percentage" => value
                .trim()
                .parse::<u32>()
                .ok()
                .map(|n| basic.entity_broadcast_range_percentage = n.clamp(10, 1000)),
            "max-chained-neighbor-updates" => value
                .trim()
                .parse()
                .ok()
                .map(|n| basic.max_chained_neighbor_updates = n),
            "max-world-size" => value
                .trim()
                .parse::<i32>()
                .ok()
                .map(|n| basic.max_world_size = n.clamp(1, 29_999_984)),
            "allow-flight" => parse_bool(value).map(|b| basic.allow_flight = b),
            "log-ips" => parse_bool(value).map(|b| basic.scrub_ips = !b),
            "initial-enabled-packs" => {
                basic.initial_enabled_packs = list(value);
                Some(())
            }
            "initial-disabled-packs" => {
                basic.initial_disabled_packs = list(value);
                Some(())
            }
            "enable-status" => parse_bool(value).map(|b| net.java.enable_status = b),
            "hide-online-players" => parse_bool(value).map(|b| net.java.hide_online_players = b),
            // Vanilla compresses nothing with a negative threshold.
            "network-compression-threshold" => value.trim().parse::<i64>().ok().map(|n| {
                net.java.compression.enabled = n >= 0;
                if let Ok(threshold) = u32::try_from(n) {
                    net.java.compression.info.threshold = threshold;
                }
            }),
            "prevent-proxy-connections" => {
                parse_bool(value).map(|b| net.java.authentication.prevent_proxy_connections = b)
            }
            // Vanilla 0 means no limit; Pumpkin keeps its own limiter then.
            "rate-limit" => value.trim().parse::<u32>().ok().map(|n| {
                if n > 0 {
                    net.java.packet_limiter.enabled = true;
                    net.java.packet_limiter.max_packet_rate = f64::from(n);
                    net.java.packet_limiter.burst_capacity = f64::from(n);
                }
            }),
            "max-tick-time" => value.trim().parse::<i64>().ok().map(|millis| {
                let watchdog = &mut self.advanced.safety.watchdog;
                watchdog.enabled = millis > 0;
                if millis > 0 {
                    watchdog.max_tick_seconds = (millis.unsigned_abs()).div_ceil(1000);
                }
            }),
            "broadcast-console-to-ops" => {
                parse_bool(value).map(|b| self.advanced.commands.broadcast_console_to_ops = b)
            }
            "chat-spam-threshold-seconds" => value
                .trim()
                .parse()
                .ok()
                .map(|n| self.advanced.chat.anti_spam.chat_spam_threshold_seconds = Some(n)),
            "command-spam-threshold-seconds" => value
                .trim()
                .parse()
                .ok()
                .map(|n| self.advanced.chat.anti_spam.command_spam_threshold_seconds = Some(n)),
            "bug-report-link" => {
                self.advanced.server_links.bug_report = value.trim().to_string();
                Some(())
            }
            "resource-pack" => {
                let pack = &mut self.advanced.resource_pack.java;
                pack.url = value.trim().to_string();
                pack.enabled = !pack.url.is_empty();
                Some(())
            }
            "resource-pack-sha1" => {
                self.advanced.resource_pack.java.sha1 = value.trim().to_string();
                Some(())
            }
            "resource-pack-prompt" => {
                self.advanced.resource_pack.java.prompt_message = value.to_string();
                Some(())
            }
            "require-resource-pack" => {
                parse_bool(value).map(|b| self.advanced.resource_pack.java.force = b)
            }
            "management-server-enabled" => parse_bool(value).map(|b| net.management.enabled = b),
            "management-server-host" => match value.trim() {
                "" | "localhost" => Some(IpAddr::from([127, 0, 0, 1])),
                host => IpAddr::from_str(host).ok(),
            }
            .map(|ip| net.management.address.set_ip(ip)),
            "management-server-port" => value
                .trim()
                .parse()
                .ok()
                .map(|port| net.management.address.set_port(port)),
            "management-server-secret" => {
                net.management.secret = value.trim().to_string();
                Some(())
            }
            "management-server-allowed-origins" => {
                net.management.allowed_origins = list(value);
                Some(())
            }
            "status-heartbeat-interval" => value
                .trim()
                .parse()
                .ok()
                .map(|n| net.management.status_heartbeat_interval = n),
            "allow-nether" => parse_bool(value).map(|b| basic.allow_nether = b),
            "white-list" => parse_bool(value).map(|b| basic.white_list = b),
            "enforce-whitelist" => parse_bool(value).map(|b| basic.enforce_whitelist = b),
            "accepts-transfers" => parse_bool(value).map(|b| basic.accepts_transfers = b),
            "spawn-protection" => value
                .trim()
                .parse()
                .ok()
                .map(|n| basic.spawn_protection = n),
            "op-permission-level" => match value.trim() {
                "0" => Some(PermissionLvl::Zero),
                "1" => Some(PermissionLvl::One),
                "2" => Some(PermissionLvl::Two),
                "3" => Some(PermissionLvl::Three),
                "4" => Some(PermissionLvl::Four),
                _ => None,
            }
            .map(|lvl| basic.op_permission_level = lvl),
            // Vanilla clamps the number to 1..=4.
            "function-permission-level" => value.trim().parse::<i32>().ok().map(|level| {
                basic.function_permission_level = match level.clamp(1, 4) {
                    1 => PermissionLvl::One,
                    2 => PermissionLvl::Two,
                    3 => PermissionLvl::Three,
                    _ => PermissionLvl::Four,
                };
            }),
            "enforce-secure-profile" => parse_bool(value).map(|b| {
                // Chat reports need online mode in Pumpkin.
                basic.allow_chat_reports = b && net.java.online_mode;
            }),
            "pvp" => parse_bool(value).map(|b| self.advanced.pvp.enabled = b),
            "enable-query" => parse_bool(value).map(|b| net.query.enabled = b),
            "query.port" => value.trim().parse::<u16>().ok().map(|port| {
                net.query.address.set_port(port);
            }),
            "enable-rcon" => parse_bool(value).map(|b| net.rcon.enabled = b),
            "rcon.port" => value.trim().parse::<u16>().ok().map(|port| {
                net.rcon.address.set_port(port);
            }),
            "rcon.password" => {
                net.rcon.password = value.to_string();
                Some(())
            }
            _ => None,
        };
        applied.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vanilla_properties() {
        let text = "#Minecraft server properties\n#Sun Nov 22 2026\nmotd=A \\u00A7aGreen\\: server\nserver-port=25570\nlevel-seed=\nmax-players = 7\nunknown-key=1\n";
        let pairs = parse_properties(text);
        assert_eq!(pairs[0], ("motd".into(), "A \u{a7}aGreen: server".into()));
        assert_eq!(pairs[3], ("max-players".into(), "7".into()));

        let mut config = PumpkinConfig::default();
        let skipped = config.apply_server_properties(text);
        assert_eq!(skipped, vec!["unknown-key".to_string()]);
        assert_eq!(config.advanced.networking.java.address.port(), 25570);
        assert_eq!(config.advanced.networking.java.max_players, 7);
        assert_eq!(
            config.advanced.networking.java.motd,
            "A \u{a7}aGreen: server"
        );
    }

    #[test]
    fn dedicated_server_keys() {
        let mut config = PumpkinConfig::default();
        let skipped = config.apply_server_properties(
            "pause-when-empty-seconds=-1\nplayer-idle-timeout=5\nentity-broadcast-range-percentage=5000\nmax-chained-neighbor-updates=-1\nmax-world-size=0\nenable-status=false\nhide-online-players=true\nnetwork-compression-threshold=-1\nmax-tick-time=-1\nlog-ips=true\ninitial-enabled-packs=vanilla,trade_rebalance\nresource-pack=https\\://example.com/a.zip\nrequire-resource-pack=true\n",
        );
        assert_eq!(skipped, Vec::<String>::new());
        assert_eq!(config.basic.pause_when_empty_seconds, -1);
        assert_eq!(config.basic.player_idle_timeout, 5);
        assert_eq!(config.basic.entity_broadcast_range_percentage, 1000);
        assert_eq!(config.basic.max_chained_neighbor_updates, -1);
        assert_eq!(config.basic.max_world_size, 1);
        assert_eq!(
            config.basic.initial_enabled_packs,
            ["vanilla", "trade_rebalance"]
        );
        assert!(!config.basic.scrub_ips);
        assert!(!config.advanced.networking.java.enable_status);
        assert!(config.advanced.networking.java.hide_online_players);
        assert!(!config.advanced.networking.java.compression.enabled);
        assert!(!config.advanced.safety.watchdog.enabled);
        let pack = &config.advanced.resource_pack.java;
        assert!(pack.enabled && pack.force);
        assert_eq!(pack.url, "https://example.com/a.zip");
    }

    #[test]
    fn rcon_and_gameplay_keys() {
        let mut config = PumpkinConfig::default();
        config.apply_server_properties(
            "enable-rcon=true\nrcon.port=25580\nrcon.password=secret\ndifficulty=hard\ngamemode=creative\npvp=false\n",
        );
        assert!(config.advanced.networking.rcon.enabled);
        assert_eq!(config.advanced.networking.rcon.address.port(), 25580);
        assert_eq!(config.advanced.networking.rcon.password, "secret");
        assert_eq!(config.basic.default_difficulty, Difficulty::Hard);
        assert_eq!(config.basic.default_gamemode, GameMode::Creative);
        assert!(!config.advanced.pvp.enabled);
    }
}
