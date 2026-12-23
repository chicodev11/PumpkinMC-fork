use pumpkin_data::{
    Block, BlockStateId,
    entity::EntityType,
    fluid::Fluid,
    sound::{Sound, SoundCategory},
    tag::{self, Taggable},
};
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use pumpkin_world::{
    tick::TickPriority,
    world::{BlockAccessor, BlockFlags},
};
use rand::RngExt;
use uuid::Uuid;

use crate::{
    block::{
        BlockBehaviour, CanPlaceAtArgs, GetStateForNeighborUpdateArgs, OnEntityCollisionArgs,
        OnScheduledTickArgs, PlacedArgs,
    },
    entity::r#type::from_type,
};

const MIN_TADPOLES_SPAWN: u8 = 2;
const MAX_TADPOLES_SPAWN: u8 = 5;
/// Vanilla `FrogspawnBlock.DEFAULT_MIN_HATCH_TICK_DELAY` / `DEFAULT_MAX_HATCH_TICK_DELAY`.
const MIN_HATCH_TICK_DELAY: i32 = 3600;
const MAX_HATCH_TICK_DELAY: i32 = 12000;

/// Vanilla `getRandomTadpolePositionOffset`: clamped, so many tadpoles hatch at the edges.
fn tadpole_offset() -> f64 {
    rand::rng()
        .random::<f64>()
        .clamp(f64::from(0.2f32), 0.799_999_997_019_767_8)
}

#[pumpkin_block("minecraft:frogspawn")]
pub struct FrogspawnBlock;

impl FrogspawnBlock {
    /// Vanilla `FrogspawnBlock.mayPlaceOn` for the block below `pos`.
    #[must_use]
    pub fn may_place_at(accessor: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        Self::supports_frogspawn(accessor, &pos.down())
            && *Fluid::fluid_state_of(accessor.get_block_state(pos).id).0 == Fluid::EMPTY
    }

    /// Vanilla `FrogspawnBlock.supportsFrogSpawn`: a source of a supporting fluid, or a
    /// supporting block.
    #[must_use]
    pub fn supports_frogspawn(accessor: &dyn BlockAccessor, pos: &BlockPos) -> bool {
        let (block, state) = accessor.get_block_and_state(pos);
        let (fluid, fluid_state) = Fluid::fluid_state_of(state.id);
        (fluid_state.is_source && fluid.has_tag(&tag::Fluid::MINECRAFT_SUPPORTS_FROGSPAWN))
            || block.has_tag(&tag::Block::MINECRAFT_SUPPORTS_FROGSPAWN)
    }
}

impl BlockBehaviour for FrogspawnBlock {
    fn can_place_at(&self, args: CanPlaceAtArgs<'_>) -> bool {
        Self::may_place_at(args.block_accessor, args.position)
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        args.world.schedule_block_tick(
            args.block,
            *args.position,
            // `getFrogspawnHatchDelay`: `random.nextInt(min, max)`.
            rand::rng().random_range(MIN_HATCH_TICK_DELAY..MAX_HATCH_TICK_DELAY),
            TickPriority::Normal,
        );
    }

    fn get_state_for_neighbor_update(
        &self,
        args: GetStateForNeighborUpdateArgs<'_>,
    ) -> BlockStateId {
        if !Self::may_place_at(args.world, args.position) {
            return Block::AIR.default_state.id;
        }
        args.state_id
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        if !Self::may_place_at(args.world.as_ref(), args.position) {
            args.world
                .break_block(args.position, None, BlockFlags::SKIP_DROPS);
            return;
        }
        args.world
            .break_block(args.position, None, BlockFlags::SKIP_DROPS);
        args.world.play_sound(
            Sound::BlockFrogspawnHatch,
            SoundCategory::Blocks,
            &args.position.to_centered_f64(),
        );
        let count = rand::rng().random_range(MIN_TADPOLES_SPAWN..=MAX_TADPOLES_SPAWN);
        for _ in 0..count {
            let x_offset = tadpole_offset();
            let z_offset = tadpole_offset();
            let spawn_pos = Vector3::new(
                f64::from(args.position.0.x) + x_offset,
                f64::from(args.position.0.y) - 0.5,
                f64::from(args.position.0.z) + z_offset,
            );
            let tadpole = from_type(&EntityType::TADPOLE, spawn_pos, args.world, Uuid::new_v4());
            let yaw = rand::rng().random_range(1..361) as f32;
            tadpole.get_entity().set_rotation(yaw, 0.0);
            if let Some(mob) = tadpole.get_mob() {
                mob.get_mob_entity()
                    .persistence_required
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            args.world.spawn_entity(tadpole);
        }
    }

    fn on_entity_collision(&self, args: OnEntityCollisionArgs<'_>) {
        if args.entity.get_entity().entity_type == &EntityType::FALLING_BLOCK {
            args.world
                .break_block(args.position, None, BlockFlags::SKIP_DROPS);
        }
    }
}
