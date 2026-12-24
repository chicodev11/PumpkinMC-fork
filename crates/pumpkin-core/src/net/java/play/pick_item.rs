#[allow(clippy::wildcard_imports)]
use super::*;
use pumpkin_data::tag::Taggable;

/// Vanilla `Entity.getPickResult`
fn pick_result(target: &dyn crate::entity::EntityBase) -> Option<ItemStack> {
    use crate::entity::decoration::{cushion::CushionEntity, item_frame::ItemFrameEntity};
    use pumpkin_data::entity::{EntityType, entity_from_egg, spawn_egg_ids};
    if let Some(frame) = target.cast_any().downcast_ref::<ItemFrameEntity>() {
        let framed = frame.get_item();
        return Some(if framed.is_empty() {
            frame.get_frame_item_stack_with_data()
        } else {
            framed
        });
    }
    if let Some(cushion) = target.cast_any().downcast_ref::<CushionEntity>() {
        return Some(ItemStack::new(
            1,
            CushionEntity::item_for_color(cushion.color()),
        ));
    }
    let entity_type = target.get_entity().entity_type;
    let item = match entity_type {
        t if t == &EntityType::LEASH_KNOT => &Item::LEAD,
        t if t == &EntityType::SPAWNER_MINECART => &Item::MINECART,
        t if t == &EntityType::PAINTING
            || t == &EntityType::ARMOR_STAND
            || t == &EntityType::END_CRYSTAL
            || t.resource_name.ends_with("minecart")
            || t.resource_name.ends_with("_boat")
            || t.resource_name.ends_with("_raft") =>
        {
            Item::from_registry_key(t.resource_name)?
        }
        _ => {
            let egg = spawn_egg_ids()
                .iter()
                .copied()
                .find(|egg| entity_from_egg(*egg).is_some_and(|t| t.id == entity_type.id))?;
            Item::from_id(egg)?
        }
    };
    Some(ItemStack::new(1, item))
}

impl JavaClient {
    pub fn handle_pick_item_from_block(
        &self,
        player: &Arc<Player>,
        pick_item: &SPickItemFromBlock,
    ) {
        if !player.can_interact_with_block_at(&pick_item.pos, 1.0) {
            return;
        }

        let world = player.world();
        let block = world.get_block(&pick_item.pos);
        let state_id = world.get_block_state_id(&pick_item.pos);

        // Custom blocks pick their custom item when the plugin named one.
        let default_stack = if block.is_custom() {
            pumpkin_data::custom_item::get(block.name).or_else(|| {
                Item::from_id(block.item_id)
                    .filter(|_| block.item_id != 0)
                    .map(|item| ItemStack::new(1, item))
            })
        } else {
            Some(crate::block::clone_item::clone_item_stack(
                &world,
                &pick_item.pos,
                state_id,
                player.is_creative() && pick_item.include_data,
            ))
        };

        // Plugins may replace (or cancel) the pick.
        let mut stack = default_stack.unwrap_or_else(|| ItemStack::EMPTY.clone());
        if let Some(server) = world.server.upgrade() {
            let mut event =
                crate::plugin::api::events::block::player_pick_block::PlayerPickBlockEvent::new(
                    player.clone(),
                    world.clone(),
                    pick_item.pos,
                    state_id,
                    stack,
                    pick_item.include_data,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
            stack = event.item;
        }
        if stack.is_empty() {
            return;
        }

        if block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_COPPER_GOLEM_STATUES)
            && let Some(block_entity) = world.get_block_entity(&pick_item.pos)
            && let Some(statue) = block_entity.as_any().downcast_ref::<
                crate::block::entities::copper_golem_statue::CopperGolemStatueBlockEntity,
            >()
        {
            let props = pumpkin_data::block_properties::CopperGolemStatueLikeProperties::from_state_id(
                world.get_block_state_id(&pick_item.pos),
            );
            statue.get_item(&mut stack, props.copper_golem_pose);
        }
        if player.is_creative() && pick_item.include_data {
            crate::block::clone_item::add_block_data(&world, &pick_item.pos, &mut stack);
        }

        Self::try_pick_item(player, stack);
    }

    /// Vanilla `tryPickItem`
    fn try_pick_item(player: &Player, stack: ItemStack) {
        let slot_with_stack = player.inventory().get_slot_with_stack(&stack);

        if slot_with_stack != -1 {
            if PlayerInventory::is_valid_hotbar_index(slot_with_stack as usize) {
                player.inventory.set_selected_slot(slot_with_stack as u8);
            } else {
                player
                    .inventory
                    .swap_slot_with_hotbar(slot_with_stack as usize);
            }
        } else if player.gamemode.load() == GameMode::Creative {
            player.inventory.swap_stack_with_hotbar(stack);
        }

        player.try_send_client_packet(&CSetSelectedSlot::new(
            player.inventory.get_selected_slot() as i8
        ));
        player
            .player_screen_handler
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send_content_updates();
    }

    pub fn handle_pick_item_from_entity(
        &self,
        player: &Arc<Player>,
        pick_item: &SPickItemFromEntity,
    ) {
        let world = player.world();
        let Some(target) = world.get_entity_by_id(pick_item.id.0) else {
            return;
        };

        if !player.can_interact_with_entity(target.as_ref(), 3.0) {
            return;
        }

        // Plugins may replace (or cancel) the pick, also for entities without a spawn egg
        // (furniture hitboxes).
        let mut stack = pick_result(target.as_ref()).unwrap_or_else(|| ItemStack::EMPTY.clone());
        if let Some(server) = world.server.upgrade() {
            let mut event =
                crate::plugin::api::events::player::player_pick_entity::PlayerPickEntityEvent::new(
                    player.clone(),
                    pick_item.id.0,
                    stack,
                    pick_item.include_data,
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
            stack = event.item;
        }

        if !stack.is_empty() {
            Self::try_pick_item(player, stack);
        }

        // Vanilla: an operator who picks a player or mannequin with its data sees the profile.
        if pick_item.include_data
            && player.can_use_game_master_blocks()
            && let Some(server) = world.server.upgrade()
        {
            crate::command::commands::fetchprofile::print_for_avatar(
                &player.get_command_source(&server),
                target.as_ref(),
            );
        }
    }
}
