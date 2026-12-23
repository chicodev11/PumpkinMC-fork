use crate::block::blocks::block_set_type::BlockSetType;
use crate::entity::EntityBase;
use std::sync::Arc;

use pumpkin_data::Block;
use pumpkin_data::BlockDirection;
use pumpkin_data::BlockStateId;
use pumpkin_data::HorizontalFacingExt;
use pumpkin_data::block_properties::AttachFace;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::sound::SoundCategory;
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;

type ButtonLikeProperties = pumpkin_data::block_properties::LeverLikeProperties;

use crate::block::blocks::abstract_wall_mounting::WallMountedBlock;
use crate::block::blocks::redstone::lever::LeverLikePropertiesExt;
use crate::block::registry::BlockActionResult;
use crate::block::{
    BlockBehaviour, CanPlaceAtArgs, EmitsRedstonePowerArgs, GetRedstonePowerArgs,
    GetStateForNeighborUpdateArgs, NormalUseArgs, OnEntityCollisionArgs, OnPlaceArgs,
    OnScheduledTickArgs, OnStateReplacedArgs,
};
use crate::entity::projectile::abstract_arrow::is_abstract_arrow;
use crate::world::World;

/// How long a button stays pressed: 1 second for stone, 1.5 for wood (`Blocks`).
fn ticks_to_stay_pressed(block: &Block) -> u8 {
    if BlockSetType::of(block) == BlockSetType::Stone {
        20
    } else {
        30
    }
}

#[pumpkin_block_from_tag("minecraft:buttons")]
pub struct ButtonBlock;

impl BlockBehaviour for ButtonBlock {
    /// Vanilla `ButtonBlock.onExplosionHit`: a wind charge presses an unpressed button.
    fn explode(&self, args: crate::block::ExplodeArgs<'_>) {
        if args.world.get_block(args.position) == args.block {
            Self::press(args.world, args.position, None);
        }
    }

    fn normal_use(&self, args: NormalUseArgs<'_>) -> BlockActionResult {
        if Self::press(args.world, args.position, Some(args.player.as_ref())) {
            BlockActionResult::Success
        } else {
            BlockActionResult::Consume
        }
    }

    fn on_entity_collision(&self, args: OnEntityCollisionArgs<'_>) {
        if BlockSetType::of(args.block).button_activated_by_arrows()
            && !ButtonLikeProperties::from_state_id(args.state.id).powered
        {
            Self::check_pressed(args.world, args.position);
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let state_id = args.world.get_block_state_id(args.position);
        if ButtonLikeProperties::from_state_id(state_id).powered {
            Self::check_pressed(args.world, args.position);
        }
    }

    fn emits_redstone_power(&self, _args: EmitsRedstonePowerArgs<'_>) -> bool {
        true
    }

    fn get_weak_redstone_power(&self, args: GetRedstonePowerArgs<'_>) -> u8 {
        let button_props = ButtonLikeProperties::from_state_id(args.state.id);
        if button_props.powered { 15 } else { 0 }
    }

    fn get_strong_redstone_power(&self, args: GetRedstonePowerArgs<'_>) -> u8 {
        let button_props = ButtonLikeProperties::from_state_id(args.state.id);
        if button_props.powered && button_props.get_direction() == args.direction {
            15
        } else {
            0
        }
    }

    fn on_state_replaced(&self, args: OnStateReplacedArgs<'_>) {
        if !args.moved {
            let button_props = ButtonLikeProperties::from_state_id(args.old_state_id);
            if button_props.powered {
                Self::update_neighbors(args.world, args.block, args.position, button_props);
            }
        }
    }

    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let mut props = ButtonLikeProperties::from_state_id(args.block.default_state.id);
        (props.face, props.facing) = WallMountedBlock::get_placement_face_for_args(self, &args);

        props.to_state_id(args.block)
    }

    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        WallMountedBlock::can_place_at_args(self, &args)
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        WallMountedBlock::get_state_for_neighbor_update(self, args)
    }
}

impl WallMountedBlock for ButtonBlock {
    fn get_direction(&self, state_id: BlockStateId, _block: &Block) -> BlockDirection {
        let props = ButtonLikeProperties::from_state_id(state_id);
        match props.face {
            AttachFace::Floor => BlockDirection::Up,
            AttachFace::Ceiling => BlockDirection::Down,
            AttachFace::Wall => props.facing.to_block_direction(),
        }
    }
}

impl ButtonBlock {
    /// Presses the button, unless it is already pressed. Returns whether it was
    /// pressed, so callers can tell the two cases apart the way vanilla's
    /// `ButtonBlock::useWithoutItem` does.
    pub(crate) fn press(
        world: &Arc<World>,
        block_pos: &BlockPos,
        player: Option<&crate::entity::player::Player>,
    ) -> bool {
        let (block, state) = world.get_block_and_state_id(block_pos);

        let mut button_props = ButtonLikeProperties::from_state_id(state);
        if button_props.powered {
            return false;
        }

        button_props.powered = true;
        world.set_block_state(
            block_pos,
            button_props.to_state_id(block),
            BlockFlags::NOTIFY_ALL,
        );
        Self::update_neighbors(world, block, block_pos, button_props);
        world.schedule_block_tick(
            block,
            *block_pos,
            ticks_to_stay_pressed(block),
            TickPriority::Normal,
        );
        // Vanilla playSound(on ? player : null, ...): the presser predicted the click locally.
        if let Some(player) = player {
            world.play_block_sound_expect(
                player,
                BlockSetType::of(block).button_sound(true),
                SoundCategory::Blocks,
                *block_pos,
            );
        } else {
            world.play_block_sound(
                BlockSetType::of(block).button_sound(true),
                SoundCategory::Blocks,
                *block_pos,
            );
        }
        world.emit_block_game_event(
            player.map(|player| player as &dyn EntityBase),
            GameEvent::BlockActivate,
            block_pos,
        );

        true
    }

    /// Vanilla `ButtonBlock.checkPressed`: an arrow inside the button's shape holds it down.
    fn check_pressed(world: &Arc<World>, pos: &BlockPos) {
        let (block, state) = world.get_block_and_state(pos);
        let set = BlockSetType::of(block);
        let mut props = ButtonLikeProperties::from_state_id(state.id);
        let arrow = set
            .button_activated_by_arrows()
            .then(|| state.get_block_base_outline_shapes().next())
            .flatten()
            .and_then(|shape| {
                world
                    .get_entities_at_box(&shape.at_pos(*pos))
                    .into_iter()
                    .find(|entity| is_abstract_arrow(entity.get_entity().entity_type))
            });
        let should_be_pressed = arrow.is_some();
        if should_be_pressed != props.powered {
            props.powered = should_be_pressed;
            world.set_block_state(pos, props.to_state_id(block), BlockFlags::NOTIFY_ALL);
            Self::update_neighbors(world, block, pos, props);
            world.play_block_sound(
                set.button_sound(should_be_pressed),
                SoundCategory::Blocks,
                *pos,
            );
            let game_event = if should_be_pressed {
                GameEvent::BlockActivate
            } else {
                GameEvent::BlockDeactivate
            };
            world.emit_block_game_event(arrow.as_deref(), game_event, pos);
        }
        if should_be_pressed {
            world.schedule_block_tick(
                block,
                *pos,
                ticks_to_stay_pressed(block),
                TickPriority::Normal,
            );
        }
    }

    fn update_neighbors(
        world: &Arc<World>,
        block: &Block,
        block_pos: &BlockPos,
        props: ButtonLikeProperties,
    ) {
        let direction = props.get_direction().opposite();
        world.update_neighbors_at(block_pos, block, None);
        world.update_neighbors_at(&block_pos.offset(direction.to_offset()), block, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stone_buttons_ignore_arrows_and_pop_out_sooner() {
        for (block, ticks, arrows) in [
            (&Block::STONE_BUTTON, 20, false),
            (&Block::POLISHED_BLACKSTONE_BUTTON, 20, false),
            (&Block::OAK_BUTTON, 30, true),
            (&Block::BAMBOO_BUTTON, 30, true),
            (&Block::WARPED_BUTTON, 30, true),
        ] {
            assert_eq!(u32::from(ticks_to_stay_pressed(block)), ticks);
            assert_eq!(
                BlockSetType::of(block).button_activated_by_arrows(),
                arrows,
                "{}",
                block.name
            );
        }
    }
}
