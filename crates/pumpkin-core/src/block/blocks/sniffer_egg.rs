use pumpkin_data::block_properties::SnifferEggLikeProperties;
use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{BlockState, BlockStateId};
use pumpkin_macros::pumpkin_block;
use pumpkin_world::tick::TickPriority;
use pumpkin_world::world::BlockFlags;
use rand::RngExt;
use uuid::Uuid;

use crate::block::{
    BlockBehaviour, OnPlaceArgs, OnScheduledTickArgs, PathComputationType, PlacedArgs,
};
use crate::entity::r#type::from_type;

#[pumpkin_block("minecraft:sniffer_egg")]
pub struct SnifferEggBlock;

impl SnifferEggBlock {
    fn hatch_boost(
        world: &dyn pumpkin_world::world::BlockAccessor,
        pos: &pumpkin_util::math::position::BlockPos,
    ) -> bool {
        world
            .get_block(&pos.down())
            .has_tag(&tag::Block::MINECRAFT_SNIFFER_EGG_HATCH_BOOST)
    }

    /// Vanilla `SnifferEggBlock.onPlace`, which vanilla runs on every state change (each crack):
    /// moss below boosts the hatch (particles, event 3009) and the next stage comes after a third
    /// of 12000 or 24000 ticks plus up to 300.
    fn on_place_like(
        world: &std::sync::Arc<crate::world::World>,
        block: &pumpkin_data::Block,
        pos: &pumpkin_util::math::position::BlockPos,
    ) {
        let boosted = Self::hatch_boost(world.as_ref(), pos);
        if boosted {
            world.sync_world_event(pumpkin_data::world::WorldEvent::ParticlesEggCrack, *pos, 0);
        }
        let hatch_time: i32 = if boosted { 12000 } else { 24000 };
        world.emit_game_event(
            pumpkin_data::game_event::GameEvent::BlockPlace.name(),
            pos.to_centered_f64(),
        );
        let delay = hatch_time / 3 + rand::rng().random_range(0..300);
        world.schedule_block_tick(block, *pos, delay, TickPriority::Normal);
    }

    /// Vanilla volume 0.7, pitch 0.9 + 0.2 * random.
    fn play_egg_sound(
        world: &crate::world::World,
        sound: Sound,
        pos: &pumpkin_util::math::position::BlockPos,
    ) {
        let pitch = rand::rng().random::<f32>().mul_add(0.2, 0.9);
        world.play_sound_fine(
            sound,
            SoundCategory::Blocks,
            &pos.to_centered_f64(),
            0.7,
            pitch,
        );
    }
}

impl BlockBehaviour for SnifferEggBlock {
    fn on_place(&self, args: OnPlaceArgs<'_>) -> BlockStateId {
        let props = SnifferEggLikeProperties::default(args.block);
        props.to_state_id(args.block)
    }

    fn placed(&self, args: PlacedArgs<'_>) {
        Self::on_place_like(args.world, args.block, args.position);
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_>) {
        let state_id = args.world.get_block_state_id(args.position);
        let mut props = SnifferEggLikeProperties::from_state_id(state_id);

        // Vanilla `SnifferEggBlock.tick`: the sound plays first, then the egg cracks or hatches.
        if props.hatch < 2 {
            Self::play_egg_sound(args.world, Sound::BlockSnifferEggCrack, args.position);
            props.hatch += 1;
            args.world.set_block_state(
                args.position,
                props.to_state_id(args.block),
                BlockFlags::NOTIFY_LISTENERS,
            );
            // Pumpkin only runs `placed` for a new block; vanilla's `onPlace` runs here too.
            Self::on_place_like(args.world, args.block, args.position);
        } else {
            Self::play_egg_sound(args.world, Sound::BlockSnifferEggHatch, args.position);
            args.world
                .break_block(args.position, None, BlockFlags::SKIP_DROPS);

            let sniffer = from_type(
                &EntityType::SNIFFER,
                args.position.to_centered_f64(),
                args.world,
                Uuid::new_v4(),
            );
            if let Some(mob) = sniffer.get_mob() {
                mob.spawn_as_baby();
            }
            // `snapTo(center, wrapDegrees(random * 360), 0)`
            let yaw = pumpkin_util::math::wrap_degrees(rand::rng().random::<f32>() * 360.0);
            sniffer.get_entity().set_rotation(yaw, 0.0);
            args.world.spawn_entity(sniffer);
        }
    }

    fn is_pathfindable(&self, _state: &BlockState, _computation_type: PathComputationType) -> bool {
        false
    }
}
