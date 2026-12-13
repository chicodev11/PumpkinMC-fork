use std::sync::Arc;

use pumpkin_data::block_properties::NetherWartLikeProperties;
use pumpkin_data::dimension::Dimension;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockDirection, BlockId, BlockStateId, Enchantment};
use pumpkin_util::GameMode;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;

use crate::block::{
    BlockBehaviour, BlockMetadata, BrokenArgs, OnEntityStepArgs, OnNeighborUpdateArgs,
    OnScheduledTickArgs, PlacedArgs, RandomTickArgs,
};
use crate::entity::EntityBase;
use crate::world::World;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::world::WorldEvent;

/// Melts ice at the given position into water (or removes it where water evaporates).
pub fn melt(world: &Arc<World>, position: &BlockPos) {
    if !world.block_fade_allowed(position) {
        return;
    }
    if world.water_evaporates(position) {
        world.set_block_state(position, BlockStateId::AIR, BlockFlags::NOTIFY_ALL);
        return;
    }
    // Vanilla `IceBlock.melt`: water, a neighbour update at the position itself and
    // `BLOCK_DESTROY`.
    world.set_block_state(
        position,
        Block::WATER.default_state.id,
        BlockFlags::NOTIFY_ALL,
    );
    world.update_neighbor(position, &Block::WATER);
    world.emit_game_event(
        pumpkin_data::game_event::GameEvent::BlockDestroy.name(),
        position.to_centered_f64(),
    );
}

/// Returns whether the frosted ice block at `pos` has fewer adjacent frosted ice blocks than `limit`.
pub fn fewer_neighbors_than(world: &World, pos: &BlockPos, limit: usize) -> bool {
    let mut count = 0;
    for dir in BlockDirection::all() {
        let neighbor_pos = pos.offset(dir.to_offset());
        if world.get_block(&neighbor_pos) == &Block::FROSTED_ICE {
            count += 1;
            if count >= limit {
                return false;
            }
        }
    }
    true
}

/// Vanilla 26.4 `CrackingIceBlock.slightlyMelt`: ages the block (with the subclass crack sound
/// and particle, then `BLOCK_CHANGE`) or melts it once fully cracked.
fn slightly_melt(world: &Arc<World>, pos: &BlockPos, block: &Block, age: u8) -> bool {
    if age < 3 {
        let old_state_id = world.get_block_state_id(pos);
        let mut new_props = NetherWartLikeProperties::default(block);
        new_props.r#age = age + 1;
        world.set_block_state(
            pos,
            new_props.to_state_id(block),
            BlockFlags::NOTIFY_LISTENERS,
        );
        if block == &Block::BRITTLE_ICE {
            // `BrittleIceBlock.getCrackingIceSound` / `playCrackingIceParticle`
            world.play_sound(
                Sound::BlockBrittleIceCrack,
                SoundCategory::Blocks,
                &pos.to_centered_f64(),
            );
            if age == 0 {
                world.sync_world_event(
                    WorldEvent::ParticlesDestroyBlock,
                    *pos,
                    i32::from(old_state_id.as_u16()),
                );
            }
        }
        world.emit_game_event(
            pumpkin_data::game_event::GameEvent::BlockChange.name(),
            pos.to_centered_f64(),
        );
        false
    } else {
        if block == &Block::BRITTLE_ICE {
            // `BrittleIceBlock.melt`: `destroyBlock(pos, false)`
            world.break_block(pos, None, BlockFlags::NOTIFY_ALL | BlockFlags::SKIP_DROPS);
        } else {
            melt(world, pos);
        }
        true
    }
}

/// Vanilla `CrackingIceBlock.propagateMelting`.
fn propagate_melting(world: &Arc<World>, pos: &BlockPos, block: &Block, delay: impl Fn() -> u8) {
    for dir in BlockDirection::all() {
        let neighbor_pos = pos.offset(dir.to_offset());
        let (neighbor_block, neighbor_state_id) = world.get_block_and_state_id(&neighbor_pos);
        if neighbor_block == block {
            let neighbor_props = NetherWartLikeProperties::from_state_id(neighbor_state_id);
            if !slightly_melt(world, &neighbor_pos, neighbor_block, neighbor_props.r#age) {
                world.schedule_block_tick(
                    neighbor_block,
                    neighbor_pos,
                    delay(),
                    TickPriority::Normal,
                );
            }
        }
    }
}

pub struct IceBlock;

impl BlockMetadata for IceBlock {
    fn ids() -> Box<[BlockId]> {
        [BlockId::ICE].into()
    }
}

impl BlockBehaviour for IceBlock {
    fn broken(&self, args: BrokenArgs<'_>) {
        if args.player.gamemode.load() == GameMode::Creative {
            return;
        }
        let held_item = args.player.inventory().held_item();
        let has_silk_touch = held_item.get_enchantment_level(&Enchantment::SILK_TOUCH) > 0;
        if !has_silk_touch {
            if args.world.water_evaporates(args.position) {
                args.world.set_block_state(
                    args.position,
                    BlockStateId::AIR,
                    BlockFlags::NOTIFY_ALL,
                );
                return;
            }

            // `#ice_melts_when_destroyed_above` (`#blocks_motion`) or a liquid below.
            let below_pos = args.position.down();
            let (below_block, below_state_id) = args.world.get_block_and_state_id(&below_pos);
            if below_block.has_tag(&tag::Block::MINECRAFT_ICE_MELTS_WHEN_DESTROYED_ABOVE)
                || below_state_id.to_state().is_liquid()
            {
                args.world.set_block_state(
                    args.position,
                    Block::WATER.default_state.id,
                    BlockFlags::NOTIFY_ALL,
                );
            }
        }
    }

    fn random_tick(&self, args: RandomTickArgs<'_>) {
        let state = args.world.get_block_state(args.position);
        let block_light = args.world.get_block_light_level(args.position).unwrap_or(0);
        if block_light > (11u8.saturating_sub(state.opacity)) {
            melt(args.world, args.position);
        }
    }
}

pub struct FrostedIceBlock;

impl BlockMetadata for FrostedIceBlock {
    fn ids() -> Box<[BlockId]> {
        [BlockId::FROSTED_ICE].into()
    }
}

impl BlockBehaviour for FrostedIceBlock {
    /// Vanilla `FrostedIceBlock.onPlace` acts on every state change.
    fn on_place_on_state_change(&self) -> bool {
        true
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        {
            let delay = rand::rng().random_range(60..=120);
            args.world
                .schedule_block_tick(args.block, *args.position, delay, TickPriority::Normal);
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let should_check_melt = rand::rng().random_range(0..3) == 0
            || fewer_neighbors_than(args.world, args.position, 4);

        if should_check_melt {
            let state_id = args.world.get_block_state_id(args.position);
            let state = args.world.get_block_state(args.position);
            let props = NetherWartLikeProperties::from_state_id(state_id);
            let age = props.r#age;

            let brightness = if args.world.dimension == Dimension::THE_END {
                args.world.get_block_light_level(args.position).unwrap_or(0)
            } else {
                args.world.get_max_local_raw_brightness(args.position)
            };

            let threshold = 11u8.saturating_sub(age).saturating_sub(state.opacity);
            if brightness > threshold && slightly_melt(args.world, args.position, args.block, age) {
                propagate_melting(args.world, args.position, args.block, || {
                    rand::rng().random_range(20..=40)
                });
                return;
            }
        }

        let delay = rand::rng().random_range(20..=40);
        args.world
            .schedule_block_tick(args.block, *args.position, delay, TickPriority::Normal);
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        if args.source_block == &Block::FROSTED_ICE
            && fewer_neighbors_than(args.world, args.position, 2)
        {
            melt(args.world, args.position);
        }
    }

    fn broken(&self, args: BrokenArgs<'_>) {
        IceBlock.broken(args);
    }
}

/// Vanilla 26.4 `BrittleIceBlock`: cracks under living entities, a scheduled tick acting as
/// the cooldown, and breaks without drops once fully cracked.
pub struct BrittleIceBlock;

impl BrittleIceBlock {
    const TICK_DELAY: u8 = 24;

    /// Vanilla `shouldEntityIncreaseCracking`.
    fn should_entity_increase_cracking(
        world: &World,
        entity: &dyn EntityBase,
        pos: &BlockPos,
    ) -> bool {
        let entity_type = entity.get_entity().entity_type;
        if entity.get_living_entity().is_none()
            || entity_type.has_tag(&tag::EntityType::MINECRAFT_DOES_NOT_BREAK_BRITTLE_ICE)
        {
            return false;
        }
        if let Some(player) = entity.get_player() {
            return !world.is_in_spawn_protection(player, pos);
        }
        world.level_info.load().game_rules.mob_griefing
    }
}

impl BlockMetadata for BrittleIceBlock {
    fn ids() -> Box<[BlockId]> {
        [BlockId::BRITTLE_ICE].into()
    }
}

impl BlockBehaviour for BrittleIceBlock {
    fn on_entity_step(&self, args: OnEntityStepArgs<'_>) {
        if !Self::should_entity_increase_cracking(args.world, args.entity, args.position)
            || args
                .world
                .is_block_tick_scheduled(args.position, args.block)
        {
            return;
        }
        let age = NetherWartLikeProperties::from_state_id(args.state.id).r#age;
        if slightly_melt(args.world, args.position, args.block, age) {
            propagate_melting(args.world, args.position, args.block, || Self::TICK_DELAY);
        }
        args.world.schedule_block_tick(
            args.block,
            *args.position,
            Self::TICK_DELAY,
            TickPriority::Normal,
        );
    }

    fn random_tick(&self, args: RandomTickArgs<'_>) {
        // Inherited `IceBlock.randomTick`, melting through `BrittleIceBlock.melt`.
        let state = args.world.get_block_state(args.position);
        let block_light = args.world.get_block_light_level(args.position).unwrap_or(0);
        if block_light > 11u8.saturating_sub(state.opacity) {
            args.world.break_block(
                args.position,
                None,
                BlockFlags::NOTIFY_ALL | BlockFlags::SKIP_DROPS,
            );
        }
    }
    // `IceBlock.playerDestroy` melts it into `meltsInto()`, air, so breaking needs nothing more.
}
