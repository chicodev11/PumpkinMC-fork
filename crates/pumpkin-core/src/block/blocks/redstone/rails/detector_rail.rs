use std::sync::Arc;

use pumpkin_data::entity::EntityType;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::{Block, BlockDirection, BlockStateId};
use pumpkin_macros::pumpkin_block;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;

use crate::block::BlockBehaviour;
use crate::block::CanPlaceAtArgs;
use crate::block::EmitsRedstonePowerArgs;
use crate::block::GetComparatorOutputArgs;
use crate::block::GetRedstonePowerArgs;
use crate::block::GetStateForNeighborUpdateArgs;
use crate::block::OnEntityCollisionArgs;
use crate::block::OnNeighborUpdateArgs;
use crate::block::OnPlaceArgs;
use crate::block::OnScheduledTickArgs;
use crate::block::OnStateReplacedArgs;
use crate::block::PlacedArgs;
use crate::entity::EntityBase;
use crate::world::World;

use super::RailProperties;
use super::StraightRailShapeExt;
use super::common::{
    can_place_rail_at, is_new_rail, placement_state, rail_placement_is_valid, update_dir,
};
use pumpkin_data::block_properties::DetectorRailProperties;

#[pumpkin_block("minecraft:detector_rail")]
pub struct DetectorRailBlock;

fn is_minecart(entity_type: &EntityType) -> bool {
    entity_type == &EntityType::MINECART
        || entity_type == &EntityType::CHEST_MINECART
        || entity_type == &EntityType::COMMAND_BLOCK_MINECART
        || entity_type == &EntityType::FURNACE_MINECART
        || entity_type == &EntityType::HOPPER_MINECART
        || entity_type == &EntityType::SPAWNER_MINECART
        || entity_type == &EntityType::TNT_MINECART
}

/// Vanilla `DetectorRailBlock.updatePowerToConnected`: `neighborChanged` on each position the
/// rail's shape connects to.
fn update_power_to_connected(world: &Arc<World>, pos: &BlockPos, state_id: BlockStateId) {
    for connected in super::RailState::new(*pos, state_id).connections() {
        world.update_neighbor(connected, world.get_block(connected));
    }
}

impl DetectorRailBlock {
    pub fn check_pressed(
        &self,
        world: &Arc<World>,
        pos: &BlockPos,
        block: &Block,
        state_id: BlockStateId,
    ) {
        if !can_place_rail_at(world.as_ref(), pos) {
            return;
        }

        // Search bounding box matching vanilla AABB (0.2 to 0.8 on X and Z, 0.0 to 0.8 on Y)
        let search_box = BoundingBox::new_array([0.2, 0.0, 0.2], [0.8, 0.8, 0.8]).at_pos(*pos);

        let entities = world.get_entities_at_box(&search_box);
        let has_minecart = entities
            .iter()
            .any(|e| is_minecart(e.get_entity().entity_type));

        let mut props = DetectorRailProperties::from_state_id(state_id);
        let was_pressed = props.powered;

        if has_minecart && !was_pressed {
            props.powered = true;
            let new_state_id = props.to_state_id(block);
            world.set_block_state(pos, new_state_id, BlockFlags::NOTIFY_ALL);
            update_power_to_connected(world, pos, new_state_id);
            world.update_neighbors_at(pos, block, None);
            world.update_neighbors_at(&pos.down(), block, None);
        } else if !has_minecart && was_pressed {
            props.powered = false;
            let new_state_id = props.to_state_id(block);
            world.set_block_state(pos, new_state_id, BlockFlags::NOTIFY_ALL);
            update_power_to_connected(world, pos, new_state_id);
            world.update_neighbors_at(pos, block, None);
            world.update_neighbors_at(&pos.down(), block, None);
        }

        if has_minecart {
            world.schedule_block_tick(block, *pos, 20, TickPriority::Normal);
        }

        world.update_neighbour_for_output_signal(pos, block);
    }
}

impl BlockBehaviour for DetectorRailBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        placement_state(
            args.block,
            args.player.get_entity().get_horizontal_facing(),
            args.replacing.water_source(),
        )
    }

    /// Vanilla `DetectorRailBlock.onPlace`: `updateState` (`updateDir` and the straight rail
    /// `neighborChanged`), then `checkPressed` with the new state.
    fn placed(&self, args: PlacedArgs<'_>) {
        if !is_new_rail(args.block, args.old_state_id) {
            return;
        }
        let state_id = update_dir(args.world, args.position, args.state_id, true);
        if !rail_placement_is_valid(args.world, args.block, args.position) {
            args.world
                .break_block(args.position, None, BlockFlags::NOTIFY_ALL);
            return;
        }
        self.check_pressed(args.world, args.position, args.block, state_id);
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        if RailProperties::new(args.state_id, args.block).is_waterlogged() {
            args.world.schedule_fluid_tick(
                &Fluid::WATER,
                *args.position,
                pumpkin_data::fluid::Fluid::WATER.flow.tick_delay,
                TickPriority::Normal,
            );
        }
        args.state_id
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        if !rail_placement_is_valid(args.world, args.block, args.position) {
            args.world
                .break_block(args.position, None, BlockFlags::NOTIFY_ALL);
        }
    }

    fn on_entity_collision(&self, args: OnEntityCollisionArgs<'_>) {
        let props = DetectorRailProperties::from_state_id(args.state.id);
        if !props.powered {
            self.check_pressed(args.world, args.position, args.block, args.state.id);
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let state_id = args.world.get_block_state_id(args.position);
        let props = DetectorRailProperties::from_state_id(state_id);
        if props.powered {
            self.check_pressed(args.world, args.position, args.block, state_id);
        }
    }

    fn on_state_replaced(&self, args: OnStateReplacedArgs<'_>) {
        if !args.moved {
            let props = DetectorRailProperties::from_state_id(args.old_state_id);
            if props.shape.as_shape().is_ascending() {
                args.world
                    .update_neighbors_at(&args.position.up(), args.block, None);
            }
            args.world
                .update_neighbors_at(args.position, args.block, None);
            args.world
                .update_neighbors_at(&args.position.down(), args.block, None);
        }
    }

    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        can_place_rail_at(args.block_accessor, args.position)
    }

    fn emits_redstone_power(&self, _args: EmitsRedstonePowerArgs<'_>) -> bool {
        true
    }

    fn get_weak_redstone_power(&self, args: GetRedstonePowerArgs<'_>) -> u8 {
        let props = DetectorRailProperties::from_state_id(args.state.id);
        if props.powered { 15 } else { 0 }
    }

    fn get_strong_redstone_power(&self, args: GetRedstonePowerArgs<'_>) -> u8 {
        let props = DetectorRailProperties::from_state_id(args.state.id);
        if props.powered && args.direction == BlockDirection::Up {
            15
        } else {
            0
        }
    }

    fn get_comparator_output(&self, args: GetComparatorOutputArgs<'_>) -> Option<u8> {
        let props = DetectorRailProperties::from_state_id(args.state.id);
        if !props.powered {
            return Some(0);
        }
        let search_box =
            BoundingBox::new_array([0.2, 0.0, 0.2], [0.8, 0.8, 0.8]).at_pos(*args.position);
        for entity in args.world.get_entities_at_box(&search_box) {
            let entity_type = entity.get_entity().entity_type;
            if entity_type == &EntityType::CHEST_MINECART
                || entity_type == &EntityType::HOPPER_MINECART
            {
                let size = if entity_type == &EntityType::CHEST_MINECART {
                    27
                } else {
                    5
                };
                let mut nbt = NbtCompound::new();
                entity.write_custom_nbt(&mut nbt);
                let mut total_weight = 0.0f32;
                let mut has_items = false;
                if let Some(items) = nbt.get_list("Items") {
                    for tag in items {
                        if let NbtTag::Compound(compound) = tag
                            && let Some(stack) = ItemStack::read_item_stack(compound)
                            && !stack.is_empty()
                        {
                            let max_stack = stack.get_max_stack_size().max(1);
                            total_weight += f32::from(stack.item_count) / f32::from(max_stack);
                            has_items = true;
                        }
                    }
                }
                let output = if has_items {
                    ((total_weight / size as f32) * 14.0).floor() as u8 + 1
                } else {
                    0
                };
                return Some(output);
            }
        }
        Some(0)
    }
}
