use pumpkin_data::BlockState;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_data::tracked_data;
use pumpkin_data::world::WorldEvent;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::position::BlockPos;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use crate::entity::{
    Entity, EntityBase,
    mob::{
        Mob, MobEntity,
        conversion::{ConversionParams, ConversionTracker, convert_to},
        equipment::RegionalDifficulty,
        skeleton::SkeletonEntityBase,
    },
};
use crate::world::World;

/// Vanilla `Skeleton`'s `freezingTracker`: 140 ticks in powder snow, then 300 to turn into a
/// stray.
const FREEZE_AFFLICTION_TICKS: i32 = 140;
const STRAY_CONVERSION_TICKS: i32 = 300;

pub struct SkeletonEntity {
    entity: Arc<SkeletonEntityBase>,
    freezing: ConversionTracker,
}

impl SkeletonEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let entity = SkeletonEntityBase::new(entity);
        let skeleton = Self {
            entity,
            freezing: ConversionTracker::new(
                tracked_data::skeleton::DATA_STRAY_CONVERSION_ID,
                "FreezingTime",
                FREEZE_AFFLICTION_TICKS,
                "StrayConversionTime",
                STRAY_CONVERSION_TICKS,
            ),
        };
        Arc::new(skeleton)
    }

    fn is_in_powder_snow(&self) -> bool {
        self.entity
            .mob_entity
            .living_entity
            .entity
            .is_in_powder_snow
            .load(Relaxed)
    }
}

impl Mob for SkeletonEntity {
    fn finalize_spawn(
        &self,
        world: &Arc<crate::world::World>,
        _reason: crate::entity::mob::spawn::EntitySpawnReason,
        group_data: Option<crate::entity::mob::spawn::SpawnGroupData>,
    ) -> Option<crate::entity::mob::spawn::SpawnGroupData> {
        super::finalize_spawn(self, world, group_data)
    }

    fn get_preferred_weapon_type(&self) -> Option<&'static pumpkin_data::tag::Tag> {
        Some(&pumpkin_data::tag::Item::MINECRAFT_SKELETON_PREFERRED_WEAPONS)
    }

    /// Vanilla `AbstractSkeleton.rideTick`.
    fn mob_ride_tick(&self) {
        crate::entity::mob::face_like_controlled_vehicle(self.get_entity());
    }

    /// Vanilla `Skeleton.tick`: the freezing tracker runs before the rest of the tick; it
    /// converts to a stray (keeping equipment) with level event 1048.
    fn mob_tick(&self, _caller: &dyn EntityBase) {
        self.freezing.tick(self, self.is_in_powder_snow(), || {
            let world = self.get_entity().world.load_full();
            convert_to(
                self,
                &EntityType::STRAY,
                ConversionParams::single(true, true),
                |converted| {
                    let converted = converted.get_entity();
                    if !converted.is_silent() {
                        world.sync_world_event(
                            WorldEvent::SoundSkeletonToStray,
                            converted.block_pos.load(),
                            0,
                        );
                    }
                },
            );
        });
    }

    /// Vanilla `Skeleton.canFreeze`: skeletons never take freezing damage.
    fn mob_can_freeze(&self) -> bool {
        false
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        self.freezing.write_nbt(nbt, self.is_in_powder_snow());
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        self.freezing
            .read_nbt(&self.entity.mob_entity.living_entity.entity, nbt);
    }

    fn wants_to_pick_up(&self, stack: &ItemStack) -> bool {
        super::wants_to_pick_up(self, stack)
    }

    fn mob_play_step_sound(&self, _pos: &BlockPos, _state: &BlockState) {
        self.play_entity_sound(Sound::EntitySkeletonStep, 0.15, 1.0);
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.entity.mob_entity
    }

    fn populate_default_equipment_slots(
        &self,
        world: &Arc<World>,
        difficulty: &RegionalDifficulty,
    ) {
        self.entity
            .populate_default_equipment_slots(world, difficulty);
    }

    fn populate_default_equipment_enchantments(&self, difficulty: &RegionalDifficulty) {
        self.entity
            .populate_default_equipment_enchantments(difficulty);
    }
}
