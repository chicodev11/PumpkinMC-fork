use pumpkin_macros::pumpkin_block;
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use crate::block::{BlockBehaviour, OnNeighborUpdateArgs, PlacedArgs};
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::{Block, BlockStateId};
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockFlags;

#[pumpkin_block("minecraft:sponge")]
pub struct SpongeBlock;

/// What the sponge does to one block it reaches (vanilla `removeWaterBreadthFirstSearch`).
enum Absorb {
    /// A water block, or a bubble column (`BucketPickup.pickupBlock` or air).
    Air,
    /// A waterlogged block loses its water (`SimpleWaterloggedBlock.pickupBlock`).
    Drain(BlockStateId),
    /// Kelp and seagrass drop their loot and become air.
    Break(&'static pumpkin_data::BlockState),
}

impl SpongeBlock {
    /// Vanilla `SpongeBlock` limits: `MAX_DEPTH` 6 steps through water, `MAX_COUNT` 65 nodes
    /// counting the sponge itself.
    const MAX_DEPTH: u8 = 6;
    const MAX_COUNT: usize = 65;

    fn absorb_action(world: &crate::world::World, pos: &BlockPos) -> Option<Absorb> {
        let (block, state) = world.get_block_and_state(pos);
        if pumpkin_data::fluid::Fluid::of_block_state(state.id)
            != &pumpkin_data::fluid::Fluid::WATER
        {
            return None;
        }
        if block == &Block::WATER || block == &Block::BUBBLE_COLUMN {
            return Some(Absorb::Air);
        }
        if let Some(drained) = block.set_waterlogged(state.id, false) {
            return Some(Absorb::Drain(drained));
        }
        if block == &Block::KELP
            || block == &Block::KELP_PLANT
            || block == &Block::SEAGRASS
            || block == &Block::TALL_SEAGRASS
        {
            return Some(Absorb::Break(state));
        }
        None
    }

    /// Vanilla `SpongeBlock.tryAbsorbWater` with `BlockPos.breadthFirstTraversal`: every block
    /// is looked at once; water spreads the search, other blocks stop it there.
    pub fn absorb_water(world: &Arc<crate::world::World>, position: &BlockPos) -> bool {
        let mut actions = Vec::new();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back((*position, 0u8));
        let mut count = 0;
        while let Some((pos, depth)) = queue.pop_front() {
            if !visited.insert(pos) {
                continue;
            }
            if pos != *position {
                let Some(action) = Self::absorb_action(world, &pos) else {
                    continue;
                };
                actions.push((pos, action));
            }
            count += 1;
            if count >= Self::MAX_COUNT {
                break;
            }
            if depth < Self::MAX_DEPTH {
                for direction in pumpkin_data::BlockDirection::all() {
                    queue.push_back((pos.offset(direction.to_offset()), depth + 1));
                }
            }
        }

        if actions.is_empty() {
            return false;
        }
        let mut event =
            crate::plugin::api::events::block::sponge_absorb::SpongeAbsorbEvent::new(*position);
        if let Some(server) = world.server.upgrade() {
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        if event.cancelled {
            return false;
        }

        for (pos, action) in actions {
            match action {
                Absorb::Air => {
                    world.set_block_state(&pos, BlockStateId::AIR, BlockFlags::NOTIFY_ALL);
                }
                Absorb::Drain(drained) => {
                    world.set_block_state(&pos, drained, BlockFlags::NOTIFY_ALL);
                    // Vanilla `SimpleWaterloggedBlock.pickupBlock`: a block that cannot
                    // survive without its water breaks.
                    let (block, state) = world.get_block_and_state(&pos);
                    if !world.block_registry.can_place_at(
                        None,
                        Some(world),
                        world.as_ref(),
                        None,
                        block,
                        state,
                        &pos,
                        None,
                        None,
                    ) {
                        world.break_block(&pos, None, BlockFlags::NOTIFY_ALL);
                    }
                }
                Absorb::Break(state) => {
                    let params = crate::world::loot::LootContextParameters {
                        world: Some(world),
                        block_state: Some(state),
                        position: Some(pos.to_f64()),
                        ..Default::default()
                    };
                    crate::block::drop_loot(
                        world,
                        Block::from_state_id(state.id),
                        &pos,
                        true,
                        &params,
                    );
                    world.set_block_state(&pos, BlockStateId::AIR, BlockFlags::NOTIFY_ALL);
                }
            }
        }
        // Vanilla flags 2: the wet sponge itself sends no neighbour update.
        world.set_block_state(
            position,
            Block::WET_SPONGE.default_state.id,
            BlockFlags::NOTIFY_LISTENERS,
        );
        world.play_block_sound(Sound::BlockSpongeAbsorb, SoundCategory::Blocks, *position);
        true
    }
}

impl BlockBehaviour for SpongeBlock {
    fn placed(&self, args: PlacedArgs<'_>) {
        // Attempt to absorb water on placement
        Self::absorb_water(args.world, args.position);
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        Self::absorb_water(args.world, args.position);
    }
}

#[pumpkin_block("minecraft:wet_sponge")]
pub struct WetSpongeBlock;

impl BlockBehaviour for WetSpongeBlock {
    fn placed(&self, args: PlacedArgs<'_>) {
        {
            // Check if placed where water evaporates (EnvironmentAttributes.WATER_EVAPORATES), if so, dry out
            if args.world.water_evaporates(args.position) {
                args.world.set_block_state(
                    args.position,
                    Block::SPONGE.default_state.id,
                    BlockFlags::NOTIFY_ALL,
                );

                // Vanilla `WetSpongeBlock.onPlace`: event 2009 (the client's evaporation
                // particles), then the dry sound at pitch (1 + 0.2 * random) * 0.7.
                args.world.sync_world_event(
                    pumpkin_data::world::WorldEvent::ParticlesWaterEvaporating,
                    *args.position,
                    0,
                );
                let pitch = (rand::random::<f32>() * 0.2 + 1.0) * 0.7;
                args.world.play_sound_fine(
                    Sound::BlockWetSpongeDries,
                    SoundCategory::Blocks,
                    &args.position.to_centered_f64(),
                    1.0,
                    pitch,
                );
            }
        }
    }
}
