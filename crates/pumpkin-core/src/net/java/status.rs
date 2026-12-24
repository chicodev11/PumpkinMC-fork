use pumpkin_protocol::{
    Players,
    java::client::status::{CPingResponse, CStatusResponse},
    java::server::status::SStatusPingRequest,
};

use std::sync::{Arc, atomic::Ordering};

use crate::{
    net::java::pending::PendingConnection,
    plugin::server::list_ping::ServerListPingEvent,
    server::{CachedStatus, Server},
};
use tracing::debug;

impl PendingConnection {
    pub async fn handle_status_request(&mut self, server: &Arc<Server>) {
        debug!("Handling status request");
        let client_version = self.version.load();
        let mut status_response = server
            .get_status()
            .get_status_response(client_version.protocol_version());
        // MSMP and plugins change the MOTD and player limit at runtime (vanilla
        // `setMotd`/`setMaxPlayers` rebuild the status the same way).
        status_response.description =
            pumpkin_util::text::TextComponent::text(server.motd().to_string());
        status_response.players = Some(CachedStatus::build_players(
            &server.get_all_players(),
            server.max_players(),
            server
                .management_hub
                .settings
                .hide_online_players
                .load(Ordering::Relaxed),
        ));
        let contact = &server
            .advanced_config
            .networking
            .java
            .status_contact_details;
        status_response.contact = (!contact.is_empty()).then(|| contact.clone());
        // Show translated versions as compatible in the server list.
        let client_protocol = client_version.protocol_version();
        if client_protocol >= 0
            && server
                .plugin_manager
                .java_versions
                .admits_protocol(client_protocol as u32)
            && let Some(version) = &mut status_response.version
        {
            version.protocol = client_protocol as u32;
        }

        let (max_players, num_players) = status_response
            .players
            .as_ref()
            .map_or((0, 0), |players| (players.max, players.online));

        let mut event = ServerListPingEvent::new(
            self.server_address.clone(),
            self.address,
            status_response.description.clone(),
            max_players,
            num_players,
            status_response.favicon.clone(),
        );
        server.plugin_manager.fire(server, &mut event).await;

        status_response.description = event.motd;
        status_response.favicon = event.favicon;
        if let Some(players) = &mut status_response.players {
            players.max = event.max_players;
            players.online = event.num_players;
        } else {
            status_response.players = Some(Players {
                max: event.max_players,
                online: event.num_players,
                sample: vec![],
            });
        }

        let status_json = serde_json::to_string(&status_response).unwrap_or_default();
        self.send_packet_now(&CStatusResponse::new(status_json))
            .await;
    }

    pub async fn handle_ping_request(&mut self, ping_request: SStatusPingRequest) {
        debug!("Handling ping request");
        self.send_packet_now(&CPingResponse::new(ping_request.payload))
            .await;
        self.close();
    }
}
