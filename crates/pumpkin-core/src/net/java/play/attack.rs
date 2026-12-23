#[allow(clippy::wildcard_imports)]
use super::*;
use pumpkin_data::entity::EntityType;

impl JavaClient {
    pub fn handle_attack(&self, player: &Arc<Player>, attack: &SAttack, server: &Arc<Server>) {
        // Vanilla handleAttack: spectators can't attack.
        if !player.has_client_loaded() || player.is_spectator() {
            return;
        }
        player.update_last_action_time();
        let entity_id = attack.entity_id;
        let player_entity = &player.get_entity();
        let world = player_entity.world.load_full();

        let player_target = world.get_player_by_id(entity_id.0);
        let target: Option<Arc<dyn EntityBase>> = player_target
            .as_ref()
            .map(|p| Arc::clone(p) as Arc<dyn EntityBase>)
            .or_else(|| world.get_entity_by_id(entity_id.0));
        // Vanilla: an unknown entity (died or despawned this tick) is ignored, not kicked for.
        let Some(target) = target else {
            return;
        };
        let target_entity = target.get_entity();
        let weapon = player.inventory().held_item();
        if !world.is_within_border(&target_entity.block_pos.load())
            || !player.is_within_attack_range(&weapon, &target_entity.bounding_box.load(), 3.0)
        {
            return;
        }
        // A piercing weapon attacks with the stab action instead.
        if weapon
            .get_data_component::<pumpkin_data::data_component_impl::PiercingWeaponImpl>()
            .is_some()
        {
            return;
        }
        // Items, orbs, the player itself and arrows (none of them is a redirectable projectile).
        let target_type = target_entity.entity_type;
        if entity_id.0 == player.entity_id()
            || [
                &EntityType::ITEM,
                &EntityType::EXPERIENCE_ORB,
                &EntityType::ARROW,
                &EntityType::SPECTRAL_ARROW,
                &EntityType::TRIDENT,
            ]
            .contains(&target_type)
        {
            warn!(
                "Player {} tried to attack an invalid entity",
                player.gameprofile.name
            );
            self.try_kick(&TextComponent::translate_cross(
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_ENTITY_ATTACKED,
                translation::java::MULTIPLAYER_DISCONNECT_INVALID_ENTITY_ATTACKED,
                [],
            ));
            return;
        }

        // Since 26.1 an attack has a packet of its own, but plugins get the same event.
        let mut event = PlayerInteractEntityEvent::new(
            player,
            Arc::clone(&target),
            ActionType::Attack,
            None,
            player_entity.is_sneaking(),
        );
        server.plugin_manager.fire_blocking(server, &mut event);
        // A collider is only a box: the plugin handles the hit.
        if event.cancelled || event.collider.is_some() {
            return;
        }
        if let Some(player_victim) = &player_target {
            let config = &server.advanced_config.pvp;
            if !config.enabled {
                return;
            }
            if player_victim.living_entity.health.load() <= 0.0 {
                return;
            }
            if config.protect_creative && player_victim.gamemode.load() == GameMode::Creative {
                world.play_sound(
                    Sound::EntityPlayerAttackNodamage,
                    SoundCategory::Players,
                    &player_victim.position(),
                );
                return;
            }
        }
        player.attack(&event.target);
    }
}
