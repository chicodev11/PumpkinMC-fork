use std::sync::Arc;

use pumpkin_data::block_properties::{ChestLikeProperties, ChestType};
use pumpkin_data::block_transformer::{BlockTransformer, DropStrategy, TransformType};
use pumpkin_data::data_component_impl::{BlockTransformerImpl, BlocksAttacksImpl};
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::SoundCategory;
use pumpkin_data::{Block, BlockDirection};
use pumpkin_util::GameMode;
use pumpkin_util::Hand;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::BlockFlags;

use crate::block::registry::BlockActionResult;
use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::world::World;
use crate::world::loot::LootContextParameters;

/// Vanilla `BlockTransformer.playerHasBlockingItemUseIntent`: with a shield in the off hand, a
/// main hand tool leaves the block alone unless the player sneaks.
#[must_use]
pub fn prefers_blocking(player: &Player, hand: Hand, item: &ItemStack) -> bool {
    hand == Hand::Right
        && item.get_data_component::<BlockTransformerImpl>().is_some()
        && !player.get_entity().is_sneaking()
        && player
            .inventory()
            .off_hand_item()
            .get_data_component::<BlocksAttacksImpl>()
            .is_some()
}

/// Vanilla `Item.useOn` for every item with the `block_transformer` component: axes, hoes,
/// shovels and honeycombs.
pub fn use_transformer_on(
    item: &mut ItemStack,
    player: &Player,
    location: BlockPos,
    face: BlockDirection,
    block: &Block,
) -> BlockActionResult {
    let Some(transformer) = item
        .get_data_component::<BlockTransformerImpl>()
        .and_then(BlockTransformerImpl::get_transformer)
    else {
        return BlockActionResult::Pass;
    };
    if transform_block(
        &player.world(),
        transformer,
        item,
        Some(player),
        location,
        face,
        block,
    ) {
        BlockActionResult::Success
    } else {
        BlockActionResult::Pass
    }
}

/// Vanilla `BlockTransformer.transformBlock`, for a player or (without one) a dispenser. Whether
/// the block changed.
pub fn transform_block(
    world: &Arc<World>,
    transformer: &BlockTransformer,
    item: &mut ItemStack,
    player: Option<&Player>,
    location: BlockPos,
    face: BlockDirection,
    block: &Block,
) -> bool {
    let get_block = |dx: i8, dy: i8, dz: i8| {
        world.get_block(&BlockPos(
            location.0 + Vector3::new(i32::from(dx), i32::from(dy), i32::from(dz)),
        ))
    };
    let old_state_id = world.get_block_state_id(&location);
    let Some(result) = transformer.transform(block, old_state_id, face, &get_block) else {
        return false;
    };
    let entry = result.entry;
    let new_state_id = if entry.update_from_neighbors {
        world.update_from_neighbor_shapes(result.new_state_id, &location)
    } else {
        result.new_state_id
    };

    if let Some(loot_table) = entry.loot.and_then(|key| world.get_loot_table(key)) {
        // Vanilla `Block.dropFromBlockInteractLootTable`.
        let drops = loot_table.generate_loot_with_context(
            rand::random(),
            &LootContextParameters {
                world: Some(world),
                position: Some(location.to_centered_f64()),
                block_state: Some(old_state_id.to_state()),
                block_entity: world.get_block_entity(&location),
                this_entity: player.map(|player| player as &dyn EntityBase),
                tool: Some(item.clone()),
                ..Default::default()
            },
        );
        for stack in drops {
            if entry.drop_strategy == Some(DropStrategy::ClickedFace) {
                world.drop_stack_from_face(&location, face, stack);
            } else {
                world.drop_stack(&location, stack);
            }
        }
    }

    if item.is_stackable() {
        if entry.consume_on_use
            && player.is_none_or(|player| player.gamemode.load() != GameMode::Creative)
        {
            item.decrement(1);
        }
    } else {
        let damage = i32::from(entry.item_damage_per_use);
        let _ = match player {
            Some(player) => player.damage_item_stack(item, damage),
            None => item.damage_item(damage),
        };
    }

    // The other half of a double copper chest changes with it.
    let other_half = (entry.transform_type == Some(TransformType::CopperChest))
        .then(|| {
            let chest = ChestLikeProperties::from_state_id(old_state_id);
            let direction = match chest.r#type {
                ChestType::Left => chest.facing.rotate_clockwise(),
                ChestType::Right => chest.facing.rotate_counter_clockwise(),
                ChestType::Single => return None,
            };
            Some(location.offset(direction.to_offset()))
        })
        .flatten();
    if let Some(other_pos) = other_half {
        let (other_block, other_state_id) = world.get_block_and_state_id(&other_pos);
        if other_block == block {
            world.set_block_state(
                &other_pos,
                result
                    .target_block
                    .with_properties_of(other_block, other_state_id),
                BlockFlags::NOTIFY_LISTENERS,
            );
        }
    }
    world.set_block_state(&location, new_state_id, BlockFlags::NOTIFY_ALL);

    if let Some(sound) = entry.sound {
        // `level.playSound(player, ..)` leaves out the player, who predicted it.
        match player {
            Some(player) => {
                world.play_block_sound_expect(player, sound, SoundCategory::Blocks, location);
            }
            None => world.play_block_sound(sound, SoundCategory::Blocks, location),
        }
    }
    for pos in std::iter::once(location).chain(other_half) {
        if let Some(particle) = entry.particle {
            world.sync_world_event_except(player, particle, pos, 0);
        }
        world.emit_block_game_event(
            player.map(|player| player as &dyn EntityBase),
            GameEvent::BlockChange,
            &pos,
        );
    }
    true
}
