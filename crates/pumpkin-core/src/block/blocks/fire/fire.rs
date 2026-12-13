use pumpkin_data::BlockStateId;
use pumpkin_data::block_properties::HorizontalAxis;
use pumpkin_data::dimension::Dimension;
use pumpkin_data::environment_attribute::EnvironmentAttribute;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockDirection};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::{BlockAccessor, BlockFlags};
use rand::RngExt;
use std::sync::Arc;

use crate::block::blocks::tnt::TNTBlock;
use crate::block::{
    BlockBehaviour, CanPlaceAtArgs, GetStateForNeighborUpdateArgs, OnEntityCollisionArgs,
    OnScheduledTickArgs, PlacedArgs,
};
use crate::world::World;
use crate::world::portal::nether::NetherPortal;

type FireProperties = pumpkin_data::block_properties::FireLikeProperties;

use super::FireBlockBase;

#[pumpkin_block("minecraft:fire")]
pub struct FireBlock;

impl FireBlock {
    #[must_use]
    pub fn get_fire_tick_delay() -> i32 {
        30 + rand::rng().random_range(0..10)
    }

    fn is_flammable(id: BlockStateId) -> bool {
        let block = id.to_block();

        if block.is_waterlogged(id) {
            return false;
        }

        // `canBurn`: `getIgniteOdds(state) > 0`
        block
            .flammable
            .as_ref()
            .is_some_and(|f| f.spread_chance > 0)
    }

    /// Vanilla `getStateWithAge`: `BaseFireBlock.getState` (soul fire on soul bases), with the
    /// age when it is fire.
    pub fn get_state_with_age(world: &World, pos: &BlockPos, age: u8) -> BlockStateId {
        let state_id = super::FireBlockBase::get_state(world, pos);
        if state_id.to_block() != &Block::FIRE {
            return state_id;
        }
        let mut props = FireProperties::from_state_id(state_id);
        props.age = age;
        props.to_state_id(&Block::FIRE)
    }

    fn are_blocks_around_flammable(block_accessor: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        for direction in BlockDirection::all() {
            let neighbor_pos = pos.offset(direction.to_offset());
            let state_id = block_accessor.get_block_state_id(&neighbor_pos);
            if Self::is_flammable(state_id) {
                return true;
            }
        }
        false
    }

    pub fn get_state_for_position(
        &self,
        world: &World,
        block: &Block,
        pos: &BlockPos,
    ) -> BlockStateId {
        let down_pos = pos.down();
        let down_state = world.get_block_state(&down_pos);
        if Self::is_flammable(down_state.id) || world.is_face_sturdy(&down_pos, BlockDirection::Up)
        {
            return block.default_state.id;
        }
        let mut fire_props = FireProperties::from_state_id(block.default_state.id);
        for direction in BlockDirection::all() {
            let neighbor_pos = pos.offset(direction.to_offset());
            let neighbor_state_id = world.get_block_state_id(&neighbor_pos);
            if Self::is_flammable(neighbor_state_id) {
                match direction {
                    BlockDirection::North => fire_props.north = true,
                    BlockDirection::South => fire_props.south = true,
                    BlockDirection::East => fire_props.east = true,
                    BlockDirection::West => fire_props.west = true,
                    BlockDirection::Up => fire_props.up = true,
                    BlockDirection::Down => {}
                }
            }
        }
        fire_props.to_state_id(block)
    }

    // Used for spreading fire
    pub fn get_burn_chance(&self, world: &Arc<World>, pos: &BlockPos) -> i32 {
        let block_state = world.get_block_state(pos);
        if !block_state.is_air() {
            return 0;
        }
        let mut total_burn_chance = 0;

        for dir in BlockDirection::all() {
            // `getIgniteOdds(state)`: 0 when waterlogged
            let neighbor_id = world.get_block_state_id(&pos.offset(dir.to_offset()));
            let neighbor_block = neighbor_id.to_block();
            if neighbor_block.is_waterlogged(neighbor_id) {
                continue;
            }
            if let Some(flammable) = &neighbor_block.flammable {
                total_burn_chance = total_burn_chance.max(i32::from(flammable.spread_chance));
            }
        }

        total_burn_chance
    }

    fn is_near_rain(world: &World, pos: &BlockPos) -> bool {
        world.is_raining_at(pos)
            || world.is_raining_at(&pos.west())
            || world.is_raining_at(&pos.east())
            || world.is_raining_at(&pos.north())
            || world.is_raining_at(&pos.south())
    }

    // Get burn odds for a block, used in try_spreading_fire
    fn get_burn_odds(block: &Block) -> i32 {
        block.flammable.as_ref().map_or(0, |f| f.burn_chance.into())
    }

    /// Vanilla `EnvironmentAttributes.INCREASED_FIRE_BURNOUT`, set by humid biomes.
    fn is_increased_burnout_biome(world: &World, pos: &BlockPos) -> bool {
        world
            .environment_attributes()
            .get_value_bool(EnvironmentAttribute::GameplayIncreasedFireBurnout, pos)
    }

    fn try_spreading_fire(world: &Arc<World>, pos: &BlockPos, chance: i32, age: u8) {
        let state_id = world.get_block_state_id(pos);
        let block = state_id.to_block();
        if block.is_waterlogged(state_id) {
            return;
        }
        let odds = Self::get_burn_odds(block);
        if rand::rng().random_range(0..chance) < odds {
            if let Some(server) = world.server.upgrade() {
                let mut event = crate::plugin::api::events::block::block_burn::BlockBurnEvent {
                    world: world.clone(),
                    igniting_block: &Block::FIRE,
                    block,
                    block_pos: *pos,
                    cancelled: false,
                };
                server.plugin_manager.fire_blocking(&server, &mut event);
                if event.cancelled {
                    return;
                }
            }
            let old_block = block;
            // `checkBurnOut`: `isRainingAt(pos)` for this one position only.
            if rand::rng().random_range(0..(age + 10) as i32) < 5 && !world.is_raining_at(pos) {
                let new_age = (age + (rand::rng().random_range(0..5) / 4)).min(15) as u8;
                let new_state_id = Self::get_state_with_age(world.as_ref(), pos, new_age);
                world.set_block_state(pos, new_state_id, BlockFlags::NOTIFY_ALL);
            } else {
                world.set_block_state(pos, Block::AIR.default_state.id, BlockFlags::NOTIFY_ALL);
            }

            // The TNT was already replaced above, so `prime` would find no TNT here.
            if old_block == &Block::TNT {
                TNTBlock::spawn_primed(world, pos, None);
            }
        }
    }
}

impl BlockBehaviour for FireBlock {
    /// Vanilla `FireBlock.onPlace` schedules the tick on every state change.
    fn on_place_on_state_change(&self) -> bool {
        true
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        if !args.block_changed() {
            // `BaseFireBlock.onPlace` skips an existing fire; `FireBlock` schedules the tick.
            args.world.schedule_block_tick(
                args.block,
                *args.position,
                Self::get_fire_tick_delay() as u8,
                TickPriority::Normal,
            );
            return;
        }

        let dimension = &args.world.dimension;
        // First lets check if we are in OverWorld or Nether, its not possible to place an Nether portal in other dimensions in Vanilla
        if (dimension == &Dimension::OVERWORLD || dimension == &Dimension::THE_NETHER)
            && let Some(portal) =
                NetherPortal::get_new_portal(args.world, args.position, HorizontalAxis::X)
        {
            portal.create(args.world);
            return;
        }

        args.world.schedule_block_tick(
            args.block,
            *args.position,
            Self::get_fire_tick_delay() as u8,
            TickPriority::Normal,
        );
    }

    fn on_entity_collision(&self, args: OnEntityCollisionArgs<'_>) {
        FireBlockBase::apply_fire_collision(&args, false);
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        if self.can_place_at(CanPlaceAtArgs {
            server: None,
            world: Some(args.world),
            block_accessor: args.world,
            block: &Block::FIRE,
            state: Block::FIRE.default_state,
            position: args.position,
            direction: None,
            player: None,
            use_item_on: None,
        }) {
            let age = FireProperties::from_state_id(args.state_id).age;
            Self::get_state_with_age(args.world, args.position, age)
        } else {
            Block::AIR.default_state.id
        }
    }

    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        if args
            .block_accessor
            .is_face_sturdy(&args.position.down(), BlockDirection::Up)
        {
            return true;
        }
        Self::are_blocks_around_flammable(args.block_accessor, args.position)
    }

    /// Vanilla `FireBlock.tick`.
    #[expect(clippy::too_many_lines)]
    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let (world, block, pos) = (args.world, args.block, args.position);

        world.schedule_block_tick(
            block,
            *pos,
            Self::get_fire_tick_delay() as u8,
            TickPriority::Normal,
        );
        // `canSpreadFireAround` gates the whole tick, burning out included.
        if !super::FireBlockBase::can_spread_fire_around(world, pos) {
            return;
        }

        let state_id = world.get_block_state_id(pos);
        if !self.can_place_at(CanPlaceAtArgs {
            server: None,
            world: Some(world),
            block_accessor: world.as_ref(),
            block,
            state: block.default_state,
            position: pos,
            direction: None,
            player: None,
            use_item_on: None,
        }) {
            // No return here in vanilla: the tick goes on with the old state.
            world.set_block_state(pos, Block::AIR.default_state.id, BlockFlags::NOTIFY_ALL);
        }

        let block_below = world.get_block(&pos.down());
        let infiniburn = match world.dimension.id {
            id if id == Dimension::OVERWORLD.id => {
                block_below.has_tag(&tag::Block::MINECRAFT_INFINIBURN_OVERWORLD)
            }
            id if id == Dimension::THE_NETHER.id => {
                block_below.has_tag(&tag::Block::MINECRAFT_INFINIBURN_NETHER)
            }
            id if id == Dimension::THE_END.id => {
                block_below.has_tag(&tag::Block::MINECRAFT_INFINIBURN_END)
            }
            _ => false,
        };

        let mut fire_props = FireProperties::from_state_id(state_id);
        let age = fire_props.age;

        if !infiniburn
            && Self::is_near_rain(world.as_ref(), pos)
            && rand::random::<f32>() < 0.2 + f32::from(age) * 0.03
        {
            world.set_block_state(pos, Block::AIR.default_state.id, BlockFlags::NOTIFY_ALL);
            return;
        }

        let new_age = (age + (rand::rng().random_range(0..3) / 2) as u8).min(15);
        if new_age != age {
            // Flags 260: no neighbour or client update.
            fire_props.age = new_age;
            world.set_block_state(
                pos,
                fire_props.to_state_id(&Block::FIRE),
                BlockFlags::empty(),
            );
        }

        if !infiniburn {
            if !Self::are_blocks_around_flammable(world.as_ref(), pos) {
                if !world.is_face_sturdy(&pos.down(), BlockDirection::Up) || age > 3 {
                    world.set_block_state(pos, Block::AIR.default_state.id, BlockFlags::NOTIFY_ALL);
                }
                return;
            }

            if age == 15
                && rand::rng().random_range(0..4) == 0
                && !Self::is_flammable(world.get_block_state_id(&pos.down()))
            {
                world.set_block_state(pos, Block::AIR.default_state.id, BlockFlags::NOTIFY_ALL);
                return;
            }
        }

        // Vanilla burns and spreads with the age from before this tick's increase.
        let extra = if Self::is_increased_burnout_biome(world, pos) {
            -50
        } else {
            0
        };
        for (direction, chance) in [
            (BlockDirection::East, 300),
            (BlockDirection::West, 300),
            (BlockDirection::Down, 250),
            (BlockDirection::Up, 250),
            (BlockDirection::North, 300),
            (BlockDirection::South, 300),
        ] {
            Self::try_spreading_fire(
                world,
                &pos.offset(direction.to_offset()),
                chance + extra,
                age,
            );
        }

        let difficulty = world.level_info.load().difficulty as i32;
        for xx in -1..=1 {
            for zz in -1..=1 {
                for yy in -1..=4 {
                    if xx == 0 && yy == 0 && zz == 0 {
                        continue;
                    }
                    let rate = if yy > 1 { 100 + (yy - 1) * 100 } else { 100 };
                    let offset_pos = pos.offset(Vector3::new(xx, yy, zz));
                    let ignite_odds = self.get_burn_chance(world, &offset_pos);
                    if ignite_odds <= 0 {
                        continue;
                    }
                    let mut odds = (ignite_odds + 40 + difficulty * 7) / (i32::from(age) + 30);
                    if Self::is_increased_burnout_biome(world, &offset_pos) {
                        odds /= 2;
                    }
                    if odds > 0
                        && rand::rng().random_range(0..rate) <= odds
                        && !Self::is_near_rain(world.as_ref(), &offset_pos)
                    {
                        let spread_age = (age + rand::rng().random_range(0..5) / 4).min(15) as u8;
                        let new_state_id =
                            Self::get_state_with_age(world.as_ref(), &offset_pos, spread_age);

                        if let Some(server) = world.server.upgrade() {
                            let mut event = crate::plugin::api::events::block::block_spread::BlockSpreadEvent::new(
                                *pos,
                                offset_pos,
                                world.clone(),
                                new_state_id,
                            );
                            server.plugin_manager.fire_blocking(&server, &mut event);
                            if event.cancelled {
                                continue;
                            }
                        }

                        world.set_block_state(&offset_pos, new_state_id, BlockFlags::NOTIFY_ALL);
                    }
                }
            }
        }
    }
}
