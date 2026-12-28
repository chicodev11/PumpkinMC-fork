pub mod flowing_trait;
pub mod lava;
pub mod pathfinder;
pub mod physics;
pub mod water;

// Re-export for backward compatibility
pub mod flowing {
    pub use super::flowing_trait::*;
    pub use super::pathfinder::*;
    pub use super::physics::*;
}

use super::{BlockIsReplacing, registry::BlockActionResult};
use crate::entity::inside_effects::InsideBlockEffects;
use crate::entity::{EntityBase, player::Player};
use crate::{server::Server, world::World};
use pumpkin_data::Block;
use pumpkin_data::BlockDirection;
use pumpkin_data::BlockStateId;
use pumpkin_data::block_properties::{CampfireLikeProperties, CandleLikeProperties};
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{fluid::Fluid, item::Item};
use pumpkin_protocol::java::server::play::SUseItemOn;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;
use std::sync::Arc;

/// Vanilla `LiquidBlockContainer.placeLiquid` with source water: waterlogs the block and puts a
/// lit campfire or candle out. `false` when the block takes no more water.
pub fn place_water_in(world: &Arc<World>, pos: &BlockPos, state_id: BlockStateId) -> bool {
    let block = Block::from_state_id(state_id);
    if block.is_waterlogged(state_id) {
        return false;
    }
    let state_id = if block.has_tag(&tag::Block::MINECRAFT_CAMPFIRES) {
        let mut props = CampfireLikeProperties::from_state_id(state_id);
        if props.lit {
            world.play_sound(
                Sound::EntityGenericExtinguishFire,
                SoundCategory::Blocks,
                &pos.to_centered_f64(),
            );
            world.emit_block_game_event(None, GameEvent::BlockChange, pos);
        }
        props.lit = false;
        props.waterlogged = true;
        props.to_state_id(block)
    } else if block.has_tag(&tag::Block::MINECRAFT_CANDLES) {
        let mut props = CandleLikeProperties::from_state_id(state_id);
        if props.lit {
            world.play_sound(
                Sound::BlockCandleExtinguish,
                SoundCategory::Blocks,
                &pos.to_centered_f64(),
            );
            world.emit_block_game_event(None, GameEvent::BlockChange, pos);
        }
        props.lit = false;
        props.waterlogged = true;
        props.to_state_id(block)
    } else if let Some(waterlogged) = block.set_waterlogged(state_id, true) {
        waterlogged
    } else {
        return false;
    };
    world.set_block_state(pos, state_id, BlockFlags::NOTIFY_ALL);
    world.schedule_fluid_tick(
        &Fluid::WATER,
        *pos,
        Fluid::WATER.flow_in(world.dimension.fast_lava).tick_delay,
        TickPriority::Normal,
    );
    // Vanilla `DriedGhastBlock.placeLiquid`
    if block == &Block::DRIED_GHAST {
        world.play_sound(
            Sound::BlockDriedGhastPlaceInWater,
            SoundCategory::Blocks,
            &pos.to_centered_f64(),
        );
    }
    true
}

pub trait FluidBehaviour: Send + Sync {
    fn normal_use(
        &self,
        _fluid: &'static Fluid,
        _player: &Player,
        _location: BlockPos,
        _server: &Server,
        _world: &Arc<World>,
    ) {
    }

    fn use_with_item(
        &self,
        _fluid: &'static Fluid,
        _player: &Player,
        _location: BlockPos,
        _item: &Item,
        _server: &Server,
        _world: &Arc<World>,
    ) -> BlockActionResult {
        BlockActionResult::Pass
    }

    fn placed(
        &self,
        _world: &Arc<World>,
        _fluid: &'static Fluid,
        _state_id: BlockStateId,
        _block_pos: &BlockPos,
        _old_state_id: BlockStateId,
        _notify: bool,
    ) {
    }

    #[expect(clippy::too_many_arguments)]
    fn on_place(
        &self,
        _server: &Server,
        _world: &Arc<World>,
        fluid: &'static Fluid,
        _face: BlockDirection,
        _block_pos: &BlockPos,
        _use_item_on: &SUseItemOn,
        _replacing: BlockIsReplacing,
    ) -> BlockStateId {
        fluid.states[fluid.default_state_index as usize].block_state_id
    }

    fn get_state_for_neighbour_update(
        &self,
        _world: &Arc<World>,
        _fluid: &'static Fluid,
        _block_pos: &BlockPos,
        _notify: bool,
    ) -> BlockStateId {
        BlockStateId::AIR
    }

    fn on_neighbor_update(
        &self,
        _world: &Arc<World>,
        _fluid: &'static Fluid,
        _block_pos: &BlockPos,
        _notify: bool,
    ) {
    }

    fn on_entity_collision(
        &self,
        _entity: &dyn EntityBase,
        _position: &BlockPos,
        _effects: &InsideBlockEffects,
    ) {
    }

    fn on_scheduled_tick(
        &self,
        _world: &Arc<World>,
        _fluid: &'static Fluid,
        _block_pos: &BlockPos,
    ) {
    }

    fn random_tick(&self, _fluid: &'static Fluid, _world: &Arc<World>, _block_pos: &BlockPos) {}

    fn create_legacy_block(&self, _world: &Arc<World>, _block_pos: &BlockPos) {}
}
