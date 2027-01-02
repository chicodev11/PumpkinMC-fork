use pumpkin_data::{
    Block, BlockId, BlockState, BlockStateId,
    entity::EntityType,
    tag::{self, Taggable},
    world::WorldEvent,
};
use pumpkin_util::{Difficulty, math::position::BlockPos};
use pumpkin_world::world::BlockFlags;
use std::sync::Arc;

use crate::block::blocks::carved_pumpkin::{GolemPattern, find_block_pattern};
use crate::block::entities::skull::SkullBlockEntity;
use crate::{
    block::{
        BlockBehaviour, BlockMetadata, OnNeighborUpdateArgs, OnPlaceArgs, PathComputationType,
        PlacedArgs, PlayerPlacedArgs, blocks::skull_block::SkullBlock,
    },
    entity::{Entity, boss::wither::WitherEntity},
    world::World,
};

/// Vanilla `WitherSkullBlock.getOrCreateWitherFull` and `getOrCreateWitherBase`.
const WITHER_FULL: [&str; 3] = ["^^^", "###", "~#~"];
const WITHER_BASE: [&str; 3] = ["   ", "###", "~#~"];

fn wither_cell(world: &World, cell: u8, pos: &BlockPos, skull_pos: &BlockPos) -> bool {
    match cell {
        b'#' => world
            .get_block(pos)
            .has_tag(&tag::Block::MINECRAFT_WITHER_SUMMON_BASE_BLOCKS),
        b'^' => {
            // The skull being placed counts as one.
            pos == skull_pos || {
                let block = world.get_block(pos);
                block == &Block::WITHER_SKELETON_SKULL
                    || block == &Block::WITHER_SKELETON_WALL_SKULL
            }
        }
        b'~' => world.get_block_state(pos).is_air(),
        _ => true,
    }
}

/// Vanilla `WitherSkullBlock.checkSpawn`: the full pattern (three skulls on four summon base
/// blocks), built in any orientation.
#[must_use]
pub fn find_wither_pattern(world: &Arc<World>, skull_pos: &BlockPos) -> Option<GolemPattern> {
    if skull_pos.0.y < world.min_y || world.level_info.load().difficulty == Difficulty::Peaceful {
        return None;
    }
    find_block_pattern(skull_pos, &WITHER_FULL, |cell, pos| {
        wither_cell(world, cell, pos, skull_pos)
    })
}

/// Vanilla `WitherSkullBlock.canSpawnMob` (dispensers): the body without the skulls, at least
/// two blocks above the bottom of the world.
#[must_use]
pub fn can_spawn_wither(world: &Arc<World>, skull_pos: &BlockPos) -> bool {
    skull_pos.0.y >= world.min_y + 2
        && world.level_info.load().difficulty != Difficulty::Peaceful
        && find_block_pattern(skull_pos, &WITHER_BASE, |cell, pos| {
            wither_cell(world, cell, pos, skull_pos)
        })
        .is_some()
}

/// Vanilla `WitherSkullBlock.checkSpawn` after a wither skull was placed at `skull_pos`.
pub fn check_spawn(world: &Arc<World>, skull_pos: &BlockPos) {
    if let Some(pattern) = find_wither_pattern(world, skull_pos) {
        spawn_wither(world, &pattern);
    }
}

fn spawn_wither(world: &Arc<World>, pattern: &GolemPattern) {
    // `match.getBlock(1, 2, 0)`, facing along the pattern's row.
    let center = pattern.block_pos(1, 2);
    let spawn_pos = pumpkin_util::math::vector3::Vector3::new(
        f64::from(center.0.x) + 0.5,
        f64::from(center.0.y) + 0.55,
        f64::from(center.0.z) + 0.5,
    );
    let yaw = if pattern.forwards().to_axis() == pumpkin_data::block_properties::Axis::X {
        0.0
    } else {
        90.0
    };
    let entity = Entity::new(world.clone(), spawn_pos, &EntityType::WITHER);
    entity.set_rotation(yaw, 0.0);
    entity.body_yaw.store(yaw);
    let wither = WitherEntity::new(entity);
    let wither_entity: Arc<dyn crate::entity::EntityBase> = wither.clone();
    let blocks: Vec<BlockPos> = pattern.cells().collect();
    if super::carved_pumpkin::construct_cancelled(world, &wither_entity, blocks.clone()) {
        return;
    }
    // Vanilla `CarvedPumpkinBlock.clearPatternBlocks`.
    for pos in &blocks {
        let state_id = world.get_block_state_id(pos);
        world.set_block_state(
            pos,
            Block::AIR.default_state.id,
            BlockFlags::NOTIFY_LISTENERS,
        );
        world.sync_world_event(
            WorldEvent::ParticlesAndSoundDestroyBlock,
            *pos,
            i32::from(state_id.as_u16()),
        );
    }

    wither.make_invulnerable();
    super::carved_pumpkin::summoned_nearby(world, wither_entity.as_ref(), 50.0);
    world.spawn_entity(wither);

    // Vanilla `CarvedPumpkinBlock.updatePatternBlocks`.
    for pos in &blocks {
        world.update_neighbors(pos, None);
    }
}

pub struct WitherSkeletonSkullBlock;

impl BlockMetadata for WitherSkeletonSkullBlock {
    fn ids() -> Box<[BlockId]> {
        [
            BlockId::WITHER_SKELETON_SKULL,
            BlockId::WITHER_SKELETON_WALL_SKULL,
        ]
        .into()
    }
}

impl BlockBehaviour for WitherSkeletonSkullBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        SkullBlock::on_place(&SkullBlock, args)
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        args.world
            .add_block_entity(Arc::new(SkullBlockEntity::new(*args.position)));
    }

    // Vanilla `setPlacedBy`: `/setblock` and `/fill` do not summon the Wither.
    fn player_placed(&self, args: PlayerPlacedArgs<'_>) {
        check_spawn(args.world, args.position);
    }

    fn on_neighbor_update(&self, args: OnNeighborUpdateArgs<'_>) {
        SkullBlock::on_neighbor_update(&SkullBlock, args);
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }
}
