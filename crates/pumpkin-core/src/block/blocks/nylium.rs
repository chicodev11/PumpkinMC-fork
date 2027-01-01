use std::sync::Arc;

use pumpkin_data::configured_feature::ConfiguredFeature as FeatureKey;
use pumpkin_data::placed_feature::PlacedFeature;
use pumpkin_data::{Block, BlockDirection, BlockState};
use pumpkin_macros::pumpkin_block_from_tag;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::random::{RandomGenerator, xoroshiro128::Xoroshiro};
use pumpkin_world::generation::feature::configured_features::CONFIGURED_FEATURES;
use pumpkin_world::generation::height_limit::HeightLimitView;
use pumpkin_world::lighting::LightEngine;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;

use crate::block::{BlockBehaviour, BonemealArgs, RandomTickArgs};
use crate::world::World;
use crate::world::generation_cache::WorldGenerationCache;

#[pumpkin_block_from_tag("minecraft:nylium")]
pub struct NyliumBlock;

impl NyliumBlock {
    #[must_use]
    pub(crate) fn can_be_nylium_with_above(state: &BlockState, above_state: &BlockState) -> bool {
        let dampening = LightEngine::get_light_dampening_into(
            state,
            above_state,
            BlockDirection::Up,
            above_state.opacity,
        );
        dampening < 15
    }

    fn can_be_nylium(state: &BlockState, world: &World, pos: &BlockPos) -> bool {
        let above_pos = pos.up();
        if !world.is_loaded(&above_pos) {
            return true;
        }
        let above_state = world.get_block_state(&above_pos);
        Self::can_be_nylium_with_above(state, above_state)
    }
}

impl BlockBehaviour for NyliumBlock {
    fn random_tick(&self, args: RandomTickArgs<'_>) {
        let state = args.world.get_block_state(args.position);
        if !Self::can_be_nylium(state, args.world, args.position) {
            args.world.set_block_state(
                args.position,
                Block::NETHERRACK.default_state.id,
                BlockFlags::NOTIFY_ALL,
            );
        }
    }

    fn is_valid_bonemeal_target(&self, args: BonemealArgs<'_>) -> bool {
        let above = args.position.up();
        args.world.is_in_height_limit(above.0.y)
            && args.world.is_loaded(&above)
            && args.world.get_block_state(&above).is_air()
    }

    fn is_bonemeal_success(&self, _args: BonemealArgs<'_>) -> bool {
        true
    }

    fn perform_bonemeal(&self, args: BonemealArgs<'_>) {
        let world = args.world;
        let block = args.block;
        let above_pos = args.position.up();

        if block == &Block::CRIMSON_NYLIUM {
            place_crimson_vegetation(world, &above_pos);
        } else if block == &Block::WARPED_NYLIUM {
            place_nylium_bonemeal_feature(world, above_pos);
        }
    }
}

/// The warped part of the `nylium_bonemeal` feature: roots, fungi, sprouts and twisting vines.
fn place_nylium_bonemeal_feature(world: &Arc<World>, origin: BlockPos) {
    let Some(feature) = CONFIGURED_FEATURES.get(&FeatureKey::NyliumBonemeal) else {
        return;
    };
    let portal = world.level.world_portal.load_full();
    let Some(portal) = portal.as_ref() else {
        return;
    };
    let mut cache = WorldGenerationCache::new(world.clone(), &origin);
    let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(rand::random()));
    let (min_y, height) = (cache.bottom_y(), cache.height());
    // Only biome filters read the placed feature name, and this feature has none.
    feature.generate(
        &mut cache,
        &**portal,
        min_y,
        height,
        PlacedFeature::NetherSprouts,
        &mut random,
        origin,
    );
    cache.apply();
}

fn place_crimson_vegetation(world: &Arc<World>, origin: &BlockPos) {
    for _ in 0..9 {
        let dx = rand::rng().random_range(0..3) - rand::rng().random_range(0..3);
        let dy = rand::rng().random_range(0..1) - rand::rng().random_range(0..1);
        let dz = rand::rng().random_range(0..3) - rand::rng().random_range(0..3);
        let target_pos = origin.add(dx, dy, dz);

        if !world.is_in_height_limit(target_pos.0.y)
            || !world.is_loaded(&target_pos)
            || !world.get_block_state(&target_pos).is_air()
        {
            continue;
        }

        let roll = rand::rng().random_range(0..99);
        let placed_block = if roll < 87 {
            &Block::CRIMSON_ROOTS
        } else if roll < 98 {
            &Block::CRIMSON_FUNGUS
        } else {
            &Block::WARPED_FUNGUS
        };

        let state = placed_block.default_state;
        if !world.block_registry.can_place_at(
            None,
            Some(world),
            world.as_ref(),
            None,
            placed_block,
            state,
            &target_pos,
            None,
            None,
        ) {
            continue;
        }

        world.set_block_state(&target_pos, state.id, BlockFlags::NOTIFY_ALL);
    }
}
