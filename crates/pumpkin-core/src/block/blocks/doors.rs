use pumpkin_data::BlockDirection;
use pumpkin_data::BlockStateId;
use pumpkin_data::block_properties::Axis;
use pumpkin_data::block_properties::DoorHinge;
use pumpkin_data::block_properties::DoubleBlockHalf;
use pumpkin_data::block_properties::HorizontalFacing;
use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, BlockState, tag};
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockAccessor;
use pumpkin_world::world::BlockFlags;
use std::sync::Arc;

use crate::block::BlockBehaviour;
use crate::block::BrokenArgs;
use crate::block::CanPlaceAtArgs;
use crate::block::GetStateForNeighborUpdateArgs;
use crate::block::NormalUseArgs;
use crate::block::OnNeighborUpdateArgs;
use crate::block::OnPlaceArgs;
use crate::block::PathComputationType;
use crate::block::PlayerPlacedArgs;
use crate::block::blocks::block_set_type::BlockSetType;
use crate::block::blocks::plant::tall_plant::prevent_drop_from_bottom_part;
use crate::block::blocks::redstone::block_receives_redstone_power;
use crate::block::registry::BlockActionResult;
use crate::entity::player::Player;
use pumpkin_protocol::java::server::play::SUseItemOn;

use crate::world::World;
use pumpkin_util::GameMode;

type DoorProperties = pumpkin_data::block_properties::OakDoorLikeProperties;

fn toggle_door(player: &Player, world: &Arc<World>, block_pos: &BlockPos) {
    let (block, block_state) = world.get_block_and_state_id(block_pos);
    let mut door_props = DoorProperties::from_state_id(block_state);
    door_props.open = !door_props.open;
    // The other half follows through its shape update.
    world.set_block_state(
        block_pos,
        door_props.to_state_id(block),
        BlockFlags::NOTIFY_LISTENERS,
    );
    world.play_open_close_sound(
        Some(player),
        BlockSetType::of(block).door_sound(door_props.open),
        *block_pos,
    );
    world.emit_open_close_event(Some(player), door_props.open, block_pos);
}

#[expect(clippy::pedantic)]
#[inline]
fn get_hinge(
    world: &World,
    pos: &BlockPos,
    use_item: &SUseItemOn,
    facing: HorizontalFacing,
) -> DoorHinge {
    let top_pos = pos.up();
    let left_dir = facing.rotate_counter_clockwise();
    let left_pos = pos.offset(left_dir.to_offset());
    let (_left_block, left_state) = world.get_block_and_state(&left_pos);
    let top_left = top_pos.offset(left_dir.to_offset());
    let top_state = world.get_block_state(&top_left);
    let right_dir = facing.rotate_clockwise();
    let right_pos = pos.offset(right_dir.to_offset());
    let (_right_block, right_state) = world.get_block_and_state(&right_pos);
    let top_right = top_pos.offset(right_dir.to_offset());
    let top_right_state = world.get_block_state(&top_right);

    let has_left_door = world
        .get_block(&left_pos)
        .has_tag(&tag::Block::MINECRAFT_DOORS)
        && DoorProperties::from_state_id(left_state.id).half == DoubleBlockHalf::Lower;

    let has_right_door = world
        .get_block(&right_pos)
        .has_tag(&tag::Block::MINECRAFT_DOORS)
        && DoorProperties::from_state_id(right_state.id).half == DoubleBlockHalf::Lower;

    let score = -(left_state.is_full_cube() as i32) - (top_state.is_full_cube() as i32)
        + right_state.is_full_cube() as i32
        + top_right_state.is_full_cube() as i32;

    if (!has_left_door || has_right_door) && score <= 0 {
        if (!has_right_door || has_left_door) && score >= 0 {
            // Vanilla: clickLocation - placement pos. The click location is the clicked block
            // plus the cursor, and the door may sit next to the clicked block.
            let offset = facing.to_offset();
            let dx = f64::from(use_item.position.0.x - pos.0.x) + f64::from(use_item.cursor_pos.x);
            let dz = f64::from(use_item.position.0.z - pos.0.z) + f64::from(use_item.cursor_pos.z);
            if (offset.x < 0 && dz < 0.5)
                || (offset.x > 0 && dz > 0.5)
                || (offset.z < 0 && dx > 0.5)
                || (offset.z > 0 && dx < 0.5)
            {
                DoorHinge::Right
            } else {
                DoorHinge::Left
            }
        } else {
            DoorHinge::Left
        }
    } else {
        DoorHinge::Right
    }
}

#[pumpkin_block_from_tag("minecraft:doors")]
pub struct DoorBlock;

impl DoorBlock {
    #[must_use]
    pub fn is_wooden_door(world: &World, block_pos: &BlockPos) -> bool {
        // Vanilla `isWoodenDoor`: any door that opens by hand, copper doors included.
        let block = world.get_block(block_pos);
        block.has_tag(&tag::Block::MINECRAFT_DOORS) && BlockSetType::of(block).can_open_by_hand()
    }

    #[must_use]
    pub fn is_open(world: &World, block_pos: &BlockPos) -> bool {
        let (block, block_state) = world.get_block_and_state_id(block_pos);
        if !block.has_tag(&tag::Block::MINECRAFT_DOORS) {
            return false;
        }
        let door_props = DoorProperties::from_state_id(block_state);
        door_props.open
    }

    /// Vanilla `DoorBlock.setOpen`: the block change, the sound, then the game event from
    /// `source`.
    pub fn set_open(
        world: &Arc<World>,
        block_pos: &BlockPos,
        open: bool,
        source: Option<&dyn crate::entity::EntityBase>,
    ) {
        let (block, block_state) = world.get_block_and_state_id(block_pos);
        if !block.has_tag(&tag::Block::MINECRAFT_DOORS) {
            return;
        }
        let mut door_props = DoorProperties::from_state_id(block_state);
        if door_props.open == open {
            return;
        }
        door_props.open = open;

        world.set_block_state(
            block_pos,
            door_props.to_state_id(block),
            BlockFlags::NOTIFY_LISTENERS,
        );
        world.play_open_close_sound(None, BlockSetType::of(block).door_sound(open), *block_pos);
        world.emit_open_close_event(source, open, block_pos);
    }
}

impl BlockBehaviour for DoorBlock {
    /// Vanilla `DoorBlock.onExplosionHit`: a wind charge swings the lower half of a door that
    /// opens by hand and is not powered.
    fn explode(&self, args: crate::block::ExplodeArgs<'_>) {
        let (block, state) = args.world.get_block_and_state_id(args.position);
        if block != args.block || !BlockSetType::of(block).can_open_by_hand() {
            return;
        }
        let props = DoorProperties::from_state_id(state);
        if props.half == DoubleBlockHalf::Lower && !props.powered {
            Self::set_open(args.world, args.position, !props.open, None);
        }
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut door_props = DoorProperties::default(args.block);
        let facing = args.player.living_entity.entity.get_horizontal_facing();
        let powered = block_receives_redstone_power(args.world, args.position)
            || block_receives_redstone_power(args.world, &args.position.up());
        door_props.facing = facing;
        door_props.half = DoubleBlockHalf::Lower;
        door_props.hinge = get_hinge(args.world, args.position, args.use_item_on, facing);
        door_props.open = powered;
        door_props.powered = powered;
        door_props.to_state_id(args.block)
    }

    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        if DoorProperties::from_state_id(args.state.id).half == DoubleBlockHalf::Upper {
            return args.block_accessor.get_block(&args.position.down()) == args.block;
        }
        if args.player.is_some() {
            let up_pos = args.position.up();
            if args
                .world
                .is_some_and(|world| up_pos.0.y > world.get_top_y())
                || !args.block_accessor.get_block_state(&up_pos).replaceable()
            {
                return false;
            }
        }
        has_support(args.block_accessor, args.position)
    }

    fn multi_place_extra(
        &self,
        _world: &World,
        block: &Block,
        state: BlockStateId,
        position: &BlockPos,
    ) -> Vec<(BlockPos, BlockStateId)> {
        let mut upper = DoorProperties::from_state_id(state);
        upper.half = DoubleBlockHalf::Upper;
        vec![(position.up(), upper.to_state_id(block))]
    }

    fn player_placed(&self, args: PlayerPlacedArgs<'_>) {
        let mut door_props = DoorProperties::from_state_id(args.state_id);
        door_props.half = DoubleBlockHalf::Upper;
        args.world.set_block_state(
            &args.position.up(),
            door_props.to_state_id(args.block),
            BlockFlags::NOTIFY_ALL,
        );
    }

    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        {
            if !BlockSetType::of(args.block).can_open_by_hand() {
                return BlockActionResult::Pass;
            }

            toggle_door(args.player, args.world, args.position);

            BlockActionResult::Success
        }
    }

    fn player_will_destroy(&self, args: BrokenArgs<'_>) {
        if args.player.gamemode.load() == GameMode::Creative
            || !args
                .player
                .can_harvest(args.state, Block::from_state_id(args.state.id))
        {
            let upper = DoorProperties::from_state_id(args.state.id).half == DoubleBlockHalf::Upper;
            prevent_drop_from_bottom_part(&args, upper, |state| {
                DoorProperties::from_state_id(state).half == DoubleBlockHalf::Lower
            });
        }
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        let block_state = args.world.get_block_state(args.position);
        let mut door_props = DoorProperties::from_state_id(block_state.id);
        let other_pos = match door_props.half {
            DoubleBlockHalf::Upper => args.position.down(),
            DoubleBlockHalf::Lower => args.position.up(),
        };
        let powered = block_receives_redstone_power(args.world, args.position)
            || block_receives_redstone_power(args.world, &other_pos);
        if args.source_block == args.block || powered == door_props.powered {
            return;
        }
        if powered != door_props.open {
            args.world.play_open_close_sound(
                None,
                BlockSetType::of(args.block).door_sound(powered),
                *args.position,
            );
            args.world
                .emit_open_close_event(None, powered, args.position);
        }
        door_props.powered = powered;
        door_props.open = powered;
        // The other half follows through its shape update.
        args.world.set_block_state(
            args.position,
            door_props.to_state_id(args.block),
            BlockFlags::NOTIFY_LISTENERS,
        );
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        let lv = DoorProperties::from_state_id(args.state_id).half;
        if args.direction.to_axis() != Axis::Y
            || (lv == DoubleBlockHalf::Lower) != (args.direction == BlockDirection::Up)
        {
            if lv == DoubleBlockHalf::Lower
                && args.direction == BlockDirection::Down
                && !has_support(args.world, args.position)
            {
                return BlockStateId::AIR;
            }
        } else if Block::from_state_id(args.neighbor_state_id).has_tag(&tag::Block::MINECRAFT_DOORS)
            && DoorProperties::from_state_id(args.neighbor_state_id).half != lv
        {
            let mut new_state = DoorProperties::from_state_id(args.neighbor_state_id);
            new_state.half = lv;
            return new_state.to_state_id(Block::from_state_id(args.neighbor_state_id));
        } else {
            return BlockStateId::AIR;
        }
        args.state_id
    }

    fn is_pathfindable(&self, state: &BlockState, computation_type: PathComputationType) -> bool {
        match computation_type {
            PathComputationType::Land | PathComputationType::Air => {
                DoorProperties::from_state_id(state.id).open
            }
            PathComputationType::Water => false,
        }
    }
}

fn has_support(world: &dyn BlockAccessor, block_pos: &BlockPos) -> bool {
    world.is_face_sturdy(&block_pos.down(), BlockDirection::Up)
}
