//! The leash part of vanilla `Entity.interact`, for mobs and boats.

use crate::block::registry::SwingSource;
use std::sync::{Arc, atomic::Ordering::Relaxed};

use pumpkin_data::{
    game_event::GameEvent,
    item::Item,
    item_stack::ItemStack,
    sound::{Sound, SoundCategory},
};

use crate::entity::{Entity, EntityBase, mob::emit_entity_interact, player::Player};

pub fn transfer_player_leashes(
    entity: &Entity,
    player: &Arc<Player>,
    can_be_leashed: bool,
) -> bool {
    let player_entity = player.get_entity();
    if !player_entity.is_sneaking() || !can_be_leashed {
        return false;
    }
    let world = entity.world.load();
    let Some(this) = world.get_entity_by_id(entity.entity_id) else {
        return false;
    };
    if this
        .get_living_entity()
        .is_some_and(crate::entity::living::LivingEntity::is_baby)
    {
        return false;
    }
    let mut any_leashed = false;
    for mob in crate::entity::leashable_in_area(
        &world,
        entity.bounding_box.load().get_center(),
        player_entity.entity_id,
    ) {
        if crate::entity::can_have_a_leash_attached_to(mob.as_ref(), this.as_ref())
            && mob
                .get_entity()
                .leash_to_if_held_by(player_entity.entity_id, &this)
        {
            any_leashed = true;
        }
    }
    if any_leashed {
        world.emit_game_event_with_context(
            GameEvent::EntityAction.name(),
            entity.block_pos.load().to_centered_f64(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(player.as_ref()),
            },
        );
        world.play_sound(
            Sound::ItemLeadTied,
            SoundCategory::Neutral,
            &entity.pos.load(),
        );
        // `SUCCESS_SERVER.withoutItem()`
        player.interaction_swing.store(SwingSource::ServerOnly);
        player.interaction_without_item.store(true, Relaxed);
    }
    any_leashed
}

pub fn interact_leash(
    entity: &Entity,
    player: &Arc<Player>,
    item_stack: &mut ItemStack,
    can_be_leashed: bool,
) -> Option<bool> {
    let holder = entity.get_leash_holder();
    if holder
        .as_ref()
        .is_some_and(|holder| holder.get_entity().entity_id == player.entity_id())
    {
        if !entity.unleash() {
            return Some(false);
        }
        if player.gamemode.load() != pumpkin_util::GameMode::Creative {
            entity.spawn_at_location(ItemStack::new(1, &Item::LEAD));
        }
        emit_entity_interact(entity, player);
        entity.world.load().play_sound(
            Sound::ItemLeadUntied,
            SoundCategory::Neutral,
            &entity.pos.load(),
        );
        // `SUCCESS.withoutItem()`
        player.interaction_without_item.store(true, Relaxed);
        return Some(true);
    }

    if item_stack.get_item() == &Item::LEAD
        && can_be_leashed
        && holder
            .as_ref()
            .is_none_or(|holder| holder.get_player().is_none())
    {
        let world = entity.world.load();
        if world
            .get_entity_by_id(entity.entity_id)
            .is_some_and(|this| {
                crate::entity::can_have_a_leash_attached_to(this.as_ref(), player.as_ref())
            })
        {
            let new_holder: Arc<dyn EntityBase> = player.clone();
            if !entity.fire_leash_event(&new_holder) {
                return Some(false);
            }
            if entity.has_leash_data() && !entity.drop_leash() {
                return Some(false);
            }
            if !entity.attach_leash_if_free(&new_holder) {
                return Some(false);
            }
            if player.gamemode.load() != pumpkin_util::GameMode::Creative {
                item_stack.decrement(1);
            }
            entity.world.load().play_sound(
                Sound::ItemLeadTied,
                SoundCategory::Neutral,
                &entity.pos.load(),
            );
            player.interaction_swing.store(SwingSource::ServerOnly);
            return Some(true);
        }
    }

    None
}
