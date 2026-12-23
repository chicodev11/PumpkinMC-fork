#[allow(clippy::wildcard_imports)]
use super::*;

impl JavaClient {
    pub fn handle_teleport_to_entity(
        &self,
        player: &Arc<Player>,
        packet: &STeleportToEntity,
        server: &Server,
    ) {
        if !player.has_client_loaded() {
            return;
        }
        player.update_last_action_time();

        if player.gamemode.load() != GameMode::Spectator {
            return;
        }

        // Vanilla `getEntity` in every level: any entity, not only players.
        let target = server.worlds.load().iter().find_map(|world| {
            let target = world
                .get_player_by_uuid(packet.target)
                .map(|player| player as Arc<dyn EntityBase>)
                .or_else(|| world.get_entity_by_uuid(packet.target))?;
            Some((world.clone(), target))
        });
        if let Some((world, target)) = target {
            // `teleportTo(.., resetCamera = true)`
            if player.camera_target_id.load().is_some() {
                player.set_camera_entity_id(player.entity_id());
            }
            let entity = target.get_entity();
            EntityBase::teleport(
                player.as_ref(),
                entity.pos.load(),
                Some(entity.yaw.load()),
                Some(entity.pitch.load()),
                world,
            );
        }
    }
}
