#[allow(clippy::wildcard_imports)]
use super::*;

impl JavaClient {
    /// The player itself follows in its vehicle's next tick, as in vanilla.
    pub fn handle_move_vehicle(&self, player: &Arc<Player>, packet: &SMoveVehicle) {
        let Some(server) = player.world().server.upgrade() else {
            return;
        };
        let pos = Vector3::new(packet.x, packet.y, packet.z);
        if player.apply_vehicle_move(&server, pos, packet.yaw, packet.pitch, packet.on_ground) {
            // Tracked for the `SClientTickEnd` zeroing.
            self.received_movement_this_tick
                .store(true, Ordering::Relaxed);
        }
    }
}
