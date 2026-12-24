//! Vanilla `Mob.finalizeSpawn`: the step run on freshly created mobs before they enter the world.

use std::sync::Arc;

use pumpkin_data::attributes::Attributes;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::entity_variant::{AxolotlVariant, HorseVariant, RabbitVariant};
use rand::RngExt;

use crate::entity::EntityBase;
use crate::entity::attributes::{Modifier, ModifierOperation};
use crate::entity::mob::MobEntity;
use crate::entity::passive::fox::FoxVariant;
use crate::world::World;

pub(crate) const RANDOM_SPAWN_BONUS_ID: &str = "minecraft:random_spawn_bonus";

/// State shared by every mob of one spawn group (vanilla `SpawnGroupData`).
pub enum SpawnGroupData {
    /// Vanilla `Zombie.ZombieGroupData`.
    Zombie {
        is_baby: bool,
        can_spawn_jockey: bool,
    },
    Ageable {
        group_size: u32,
        should_spawn_baby: bool,
        baby_spawn_chance: f32,
    },
    School(std::sync::Weak<dyn EntityBase>),
    TropicalFish {
        leader: std::sync::Weak<dyn EntityBase>,
        variant: i32,
    },
    /// The effect the first spider of a group rolled on hard difficulty.
    SpiderEffects(Option<&'static StatusEffect>),
    /// A llama spawn group sharing the first llama's variant.
    Llama {
        variant: pumpkin_data::entity_variant::LlamaVariant,
        group_size: u32,
    },
    /// A horse spawn group sharing the first horse's coat color.
    Horse {
        color: HorseVariant,
        group_size: u32,
    },
    /// Vanilla `FoxGroupData`: the group's variant and how many joined so far.
    Fox {
        variant: FoxVariant,
        size: u32,
    },
    Rabbit {
        variant: RabbitVariant,
        group_size: u32,
    },
    /// Vanilla `WolfPackData`: the raw id of the pack's variant.
    Wolf {
        variant: u8,
        group_size: u32,
    },
    /// Vanilla `AxolotlGroupData`: the two common variants a group shares and how many
    /// axolotls joined so far.
    Axolotl {
        types: [AxolotlVariant; 2],
        group_size: u32,
    },
}

impl MobEntity {
    /// Vanilla `Mob.finalizeSpawn`: random follow range bonus and left-handedness.
    pub fn finalize_spawn_base(&self) {
        let mut rng = rand::rng();
        {
            let mut attributes = self
                .living_entity
                .attributes
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(follow_range) = attributes.get_mut(&Attributes::FOLLOW_RANGE.id)
                && !follow_range
                    .modifiers
                    .iter()
                    .any(|modifier| modifier.id == RANDOM_SPAWN_BONUS_ID)
            {
                follow_range.add_or_replace_permanent_modifier(Modifier {
                    id: RANDOM_SPAWN_BONUS_ID.to_string(),
                    // Triangle distribution around 0.
                    amount: 0.114_85 * f64::from(rng.random::<f32>() - rng.random::<f32>()),
                    operation: ModifierOperation::MultiplyBase,
                });
            }
        }
        self.set_left_handed(rng.random::<f32>() < 0.05);
    }

    /// Queues a mob to be added and mounted onto this one when it enters the world.
    pub fn add_pending_rider(&self, rider: Arc<dyn EntityBase>) {
        self.pending_riders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(rider);
    }

    /// Queues a vehicle this mob rides as its first passenger once it enters the world.
    pub fn set_pending_vehicle(&self, vehicle: Arc<dyn EntityBase>) {
        *self
            .pending_vehicle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(vehicle);
    }

    pub(crate) fn take_pending_vehicle(&self) -> Option<Arc<dyn EntityBase>> {
        self.pending_vehicle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    pub(crate) fn take_pending_riders(&self) -> Vec<Arc<dyn EntityBase>> {
        std::mem::take(
            &mut *self
                .pending_riders
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
}

/// Why a mob is being spawned, passed to [`finalize_spawn`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntitySpawnReason {
    Natural,
    ChunkGeneration,
    Spawner,
    Structure,
    Breeding,
    MobSummoned,
    Jockey,
    Event,
    Conversion,
    Reinforcement,
    Triggered,
    Bucket,
    SpawnItemUse,
    Command,
    Dispenser,
    Patrol,
    TrialSpawner,
    Load,
    DimensionTravel,
}

impl EntitySpawnReason {
    const ALL: [Self; 19] = [
        Self::Natural,
        Self::ChunkGeneration,
        Self::Spawner,
        Self::Structure,
        Self::Breeding,
        Self::MobSummoned,
        Self::Jockey,
        Self::Event,
        Self::Conversion,
        Self::Reinforcement,
        Self::Triggered,
        Self::Bucket,
        Self::SpawnItemUse,
        Self::Command,
        Self::Dispenser,
        Self::Patrol,
        Self::TrialSpawner,
        Self::Load,
        Self::DimensionTravel,
    ];

    /// The vanilla constant name in lower snake case (`chunk_generation`, `spawn_item_use`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::ChunkGeneration => "chunk_generation",
            Self::Spawner => "spawner",
            Self::Structure => "structure",
            Self::Breeding => "breeding",
            Self::MobSummoned => "mob_summoned",
            Self::Jockey => "jockey",
            Self::Event => "event",
            Self::Conversion => "conversion",
            Self::Reinforcement => "reinforcement",
            Self::Triggered => "triggered",
            Self::Bucket => "bucket",
            Self::SpawnItemUse => "spawn_item_use",
            Self::Command => "command",
            Self::Dispenser => "dispenser",
            Self::Patrol => "patrol",
            Self::TrialSpawner => "trial_spawner",
            Self::Load => "load",
            Self::DimensionTravel => "dimension_travel",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.name() == name)
    }

    /// The closest Bukkit `CreatureSpawnEvent.SpawnReason`, for Paper's `Paper.SpawnReason` tag.
    #[must_use]
    pub const fn bukkit_name(self) -> &'static str {
        match self {
            Self::Natural => "NATURAL",
            Self::ChunkGeneration | Self::Structure => "CHUNK_GEN",
            Self::Spawner => "SPAWNER",
            Self::Breeding => "BREEDING",
            Self::Jockey => "JOCKEY",
            Self::Reinforcement => "REINFORCEMENTS",
            Self::Triggered => "TRAP",
            Self::Bucket => "BUCKET",
            Self::SpawnItemUse => "SPAWNER_EGG",
            Self::Command => "COMMAND",
            Self::Dispenser => "DISPENSE_EGG",
            Self::Patrol => "PATROL",
            Self::TrialSpawner => "TRIAL_SPAWNER",
            Self::DimensionTravel => "NETHER_PORTAL",
            Self::MobSummoned | Self::Event | Self::Conversion | Self::Load => "DEFAULT",
        }
    }

    /// Reads a Bukkit spawn reason name back (entities saved by Paper); Bukkit reasons without a
    /// vanilla counterpart give None.
    #[must_use]
    pub fn from_bukkit_name(name: &str) -> Option<Self> {
        Some(match name {
            "NATURAL" => Self::Natural,
            "CHUNK_GEN" => Self::ChunkGeneration,
            "SPAWNER" => Self::Spawner,
            "BREEDING" | "EGG" | "OCELOT_BABY" => Self::Breeding,
            "JOCKEY" | "MOUNT" => Self::Jockey,
            "REINFORCEMENTS" | "VILLAGE_DEFENSE" => Self::Reinforcement,
            "TRAP" | "LIGHTNING" => Self::Triggered,
            "BUCKET" => Self::Bucket,
            "SPAWNER_EGG" => Self::SpawnItemUse,
            "COMMAND" => Self::Command,
            "DISPENSE_EGG" => Self::Dispenser,
            "PATROL" => Self::Patrol,
            "TRIAL_SPAWNER" => Self::TrialSpawner,
            "NETHER_PORTAL" => Self::DimensionTravel,
            "RAID" | "VILLAGE_INVASION" => Self::Event,
            "INFECTION" | "CURED" | "DROWNED" | "PIGLIN_ZOMBIFIED" | "FROZEN" | "METAMORPHOSIS" => {
                Self::Conversion
            }
            _ => return None,
        })
    }

    #[must_use]
    pub const fn is_spawner(self) -> bool {
        matches!(self, Self::Spawner | Self::TrialSpawner)
    }

    #[must_use]
    pub const fn ignores_light_requirements(self) -> bool {
        matches!(self, Self::TrialSpawner)
    }
}

/// Finalizes `entity` if it is a mob, and returns the group data for the next mob of the group.
pub fn finalize_spawn(
    entity: &Arc<dyn EntityBase>,
    world: &Arc<World>,
    reason: EntitySpawnReason,
    group_data: Option<SpawnGroupData>,
) -> Option<SpawnGroupData> {
    entity.get_entity().spawn_reason.store(Some(reason));
    match entity.get_mob() {
        Some(mob) => {
            // `PatrollingMonster.finalizeSpawn` runs ahead of the generic mob finalize.
            if let Some(patrol) = mob.as_patrolling_monster() {
                patrol.finalize_patrol_spawn(reason);
            }
            mob.finalize_spawn(world, reason, group_data)
        }
        None => group_data,
    }
}

impl MobEntity {
    /// Baby state kept only as a negative age and the shared baby flag (zombified piglins,
    /// which never grow up).
    pub fn set_baby_by_age(&self) {
        let entity = &self.living_entity.entity;
        entity
            .age
            .store(-24000, std::sync::atomic::Ordering::Relaxed);
        entity.set_synced_data(pumpkin_data::tracked_data::ageable_mob::DATA_BABY_ID, true);
        entity.refresh_dimensions();
    }

    /// Baby state kept as a mob's own flag and synced key (vanilla zombies and piglins), so it
    /// never ages up.
    pub fn set_baby_flag(
        &self,
        flag: &std::sync::atomic::AtomicBool,
        tracked: pumpkin_data::tracked_data::TrackedData,
        baby: bool,
    ) {
        flag.store(baby, std::sync::atomic::Ordering::Relaxed);
        let entity = &self.living_entity.entity;
        entity.set_synced_data(tracked, baby);
        // Pumpkin's negative age is what reports the Bedrock baby flag.
        entity.age.store(
            if baby { -24000 } else { 0 },
            std::sync::atomic::Ordering::Relaxed,
        );
        entity.refresh_dimensions();
    }
}

#[cfg(test)]
mod tests {
    use super::EntitySpawnReason;

    #[test]
    fn spawn_reason_names_round_trip() {
        for reason in EntitySpawnReason::ALL {
            assert_eq!(EntitySpawnReason::from_name(reason.name()), Some(reason));
            // Paper's tag reads back to a reason (lossy for the shared Bukkit names).
            let bukkit = reason.bukkit_name();
            if bukkit != "DEFAULT" {
                assert!(
                    EntitySpawnReason::from_bukkit_name(bukkit).is_some(),
                    "{bukkit}"
                );
            }
        }
        assert_eq!(
            EntitySpawnReason::from_bukkit_name("SPAWNER_EGG"),
            Some(EntitySpawnReason::SpawnItemUse)
        );
    }
}
