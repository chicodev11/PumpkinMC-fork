use pumpkin_data::entity::EntityStatus;
use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::Sound;
use pumpkin_macros::pumpkin_block;
use pumpkin_protocol::bedrock::server::actor_event::ActorEventID;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use rand::RngExt;

use crate::block::{BlockBehaviour, OnEntityCollisionArgs, OnLandedUponArgs, PathComputationType};
use crate::entity::EntityBase;

#[pumpkin_block("minecraft:honey_block")]
pub struct HoneyBlock;

impl HoneyBlock {
    /// Vanilla `HoneyBlock.getOldDeltaY`: the vertical speed before this tick's gravity and drag.
    fn old_delta_y(delta_y: f64) -> f64 {
        delta_y / 0.980_000_019_073_486_3 + 0.08
    }

    /// Vanilla `HoneyBlock.getNewDeltaY`.
    fn new_delta_y(delta_y: f64) -> f64 {
        (delta_y - 0.08) * 0.980_000_019_073_486_3
    }

    /// Vanilla `HoneyBlock.isSlidingDown`: falling along a side of the block, off the ground and
    /// below its top.
    fn is_sliding_down(pos: &BlockPos, entity: &dyn EntityBase) -> bool {
        let base = entity.get_entity();
        if base.on_ground.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        let entity_pos = base.pos.load();
        if entity_pos.y > f64::from(pos.0.y) + 0.9375 - 1.0E-7 {
            return false;
        }
        if Self::old_delta_y(base.velocity.load().y) >= -0.08 {
            return false;
        }
        let dx = (f64::from(pos.0.x) + 0.5 - entity_pos.x).abs();
        let dz = (f64::from(pos.0.z) + 0.5 - entity_pos.z).abs();
        let max = 0.4375 + f64::from(base.entity_dimension.load().width / 2.0);
        dx + 1.0E-7 > max || dz + 1.0E-7 > max
    }

    /// Vanilla `HoneyBlock.doSlideMovement`: slows the fall to 0.05 and resets the fall distance.
    fn do_slide_movement(entity: &dyn EntityBase) {
        let base = entity.get_entity();
        let velocity = base.velocity.load();
        let old_y = Self::old_delta_y(velocity.y);
        let new_velocity = if old_y < -0.13 {
            let scale = -0.05 / old_y;
            Vector3::new(
                velocity.x * scale,
                Self::new_delta_y(-0.05),
                velocity.z * scale,
            )
        } else {
            Vector3::new(velocity.x, Self::new_delta_y(-0.05), velocity.z)
        };
        base.velocity.store(new_velocity);
        crate::entity::reset_fall_distance(entity);
    }

    /// Vanilla `HoneyBlock.doesEntityDoHoneyBlockSlideEffects`.
    fn does_slide_effects(entity: &dyn EntityBase) -> bool {
        let entity_type = entity.get_entity().entity_type;
        entity.get_living_entity().is_some()
            || entity_type == &EntityType::TNT
            || crate::entity::vehicle::minecart::is_minecart(entity_type)
            || entity_type.boat.is_some()
    }
}

impl BlockBehaviour for HoneyBlock {
    /// Vanilla `HoneyBlock.entityInside`.
    fn on_entity_collision(&self, args: OnEntityCollisionArgs<'_>) {
        if !Self::is_sliding_down(args.position, args.entity) {
            return;
        }
        // `maybeDoSlideAchievement`: once a second.
        if let Some(player) = args.entity.get_player()
            && args
                .world
                .level_time
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .world_age
                % 20
                == 0
        {
            player.trigger_advancement(
                crate::entity::player::advancement::trigger::AdvancementTrigger::SlideDownBlock {
                    state: args.world.get_block_state(args.position),
                },
            );
        }
        Self::do_slide_movement(args.entity);
        // `maybeDoSlideEffects`
        if Self::does_slide_effects(args.entity) {
            let mut rng = rand::rng();
            if rng.random_range(0..5) == 0 {
                args.entity
                    .play_entity_sound(Sound::BlockHoneyBlockSlide, 1.0, 1.0);
            }
            if rng.random_range(0..5) == 0 {
                args.world.broadcast_entity_event(
                    args.entity.get_entity(),
                    EntityStatus::HoneySlide,
                    ActorEventID::None,
                );
            }
        }
    }

    /// Vanilla `HoneyBlock.fallOn`.
    fn on_landed_upon(&self, args: OnLandedUponArgs<'_>) {
        args.entity
            .play_entity_sound(Sound::BlockHoneyBlockSlide, 1.0, 1.0);
        args.world.broadcast_entity_event(
            args.entity.get_entity(),
            EntityStatus::HoneyJump,
            ActorEventID::None,
        );
        if crate::entity::cause_fall_damage(
            args.entity,
            args.fall_distance,
            0.2,
            pumpkin_data::damage::DamageType::FALL,
        ) {
            // `SoundType.HONEY_BLOCK`: volume 1, pitch 1.
            args.entity
                .play_entity_sound(Sound::BlockHoneyBlockFall, 0.5, 0.75);
        }
    }

    fn is_pathfindable(
        &self,
        _state: &pumpkin_data::BlockState,
        _computation_type: PathComputationType,
    ) -> bool {
        false
    }
}
