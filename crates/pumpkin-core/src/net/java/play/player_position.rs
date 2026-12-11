#[allow(clippy::wildcard_imports)]
use super::*;
use crate::entity::player::ClientMove;
use pumpkin_util::version::JavaMinecraftVersion;

impl JavaClient {
    /// Whether this is the second position of a client tick, which disconnects the client.
    /// Clients before 26.3 send another one to confirm a teleport.
    fn has_sent_position(&self) -> bool {
        let sent = self
            .received_position_this_tick
            .swap(true, Ordering::Relaxed)
            && self.version.load() >= JavaMinecraftVersion::V_26_3;
        if sent {
            self.try_kick(&TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_PLAYER_MOVEMENT,
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_PLAYER_MOVEMENT,
                [],
            ));
        }
        sent
    }

    pub fn handle_position(
        &self,
        player: &Arc<Player>,
        server: &Arc<Server>,
        packet: &SPlayerPosition,
    ) {
        if self.has_sent_position() || !player.has_client_loaded() {
            return;
        }
        // A movement packet was received this tick — tracked for SClientTickEnd zeroing.
        self.received_movement_this_tick
            .store(true, Ordering::Relaxed);
        player.apply_client_move(
            server,
            ClientMove {
                position: Some(packet.position),
                yaw: None,
                pitch: None,
                head_yaw: None,
                on_ground: packet.collision & FLAG_ON_GROUND != 0,
                horizontal_collision: packet.collision & FLAG_HORIZONTAL_COLLISION != 0,
            },
        );
    }

    pub fn handle_position_rotation(
        &self,
        player: &Arc<Player>,
        server: &Arc<Server>,
        packet: &SPlayerPositionRotation,
    ) {
        if self.has_sent_position() || !player.has_client_loaded() {
            return;
        }
        self.received_movement_this_tick
            .store(true, Ordering::Relaxed);
        player.apply_client_move(
            server,
            ClientMove {
                position: Some(packet.position),
                yaw: Some(packet.yaw),
                pitch: Some(packet.pitch),
                head_yaw: Some(packet.yaw),
                on_ground: packet.collision & FLAG_ON_GROUND != 0,
                horizontal_collision: packet.collision & FLAG_HORIZONTAL_COLLISION != 0,
            },
        );
    }
}
