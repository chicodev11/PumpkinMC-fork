use crate::block::registry::SwingSource;
use std::sync::Arc;

use crate::entity::{Entity, EntityBase, player::Player};

pub(super) struct RideableMinecart;

impl RideableMinecart {
    pub(super) fn interact(entity: &Entity, player: &Arc<Player>) -> bool {
        if player.get_entity().is_sneaking()
            || !entity
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_empty()
        {
            return false;
        }

        let world = entity.world.load();
        let Some(vehicle) = world.get_entity_by_id(entity.entity_id) else {
            return false;
        };
        let Some(passenger) = world.get_player_by_id(player.entity_id()) else {
            return false;
        };

        let riding =
            crate::entity::start_riding(&(passenger as Arc<dyn EntityBase>), &vehicle, true);
        player.interaction_swing.store(if riding {
            SwingSource::ServerOnly
        } else {
            SwingSource::None
        });
        riding
    }
}
