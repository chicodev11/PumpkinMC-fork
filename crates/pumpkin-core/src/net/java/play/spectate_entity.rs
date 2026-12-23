#[allow(clippy::wildcard_imports)]
use super::*;
use pumpkin_protocol::java::server::play::SSpectateEntity;
use pumpkin_util::GameMode;

impl JavaClient {
    pub fn handle_spectate_entity(&self, player: &Arc<Player>, packet: &SSpectateEntity) {
        if !player.has_client_loaded() {
            return;
        }
        player.update_last_action_time();

        if player.gamemode.load() != GameMode::Spectator {
            return;
        }

        let Some(target_id) = packet.target_entity_id() else {
            return;
        };

        let world = player.world();
        let target = world
            .get_player_by_id(target_id)
            .map(|player| player as Arc<dyn EntityBase>)
            .or_else(|| world.get_entity_by_id(target_id));
        if let Some(target) = target
            && world.is_within_border(&target.get_entity().block_pos.load())
            && player.can_interact_with_entity(target.as_ref(), 3.0)
            && target.can_hit()
        {
            player.set_camera_entity_id(target_id);
        }
    }
}
