//! Vanilla `ServerPlayer` bookkeeping for the position based advancement triggers:
//! `FALL_FROM_HEIGHT`, `FALL_AFTER_EXPLOSION`, `LEVITATION` and `NETHER_TRAVEL`.

use std::sync::atomic::Ordering;

use pumpkin_data::dimension::Dimension;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::player::Player;
use crate::entity::player::advancement::trigger::AdvancementTrigger;
use crate::world::World;

/// Reads a vanilla `Vec3.CODEC` value (a list of three doubles).
fn read_vec3(nbt: &NbtCompound, key: &str) -> Option<Vector3<f64>> {
    let list = nbt.get_list(key)?;
    if list.len() < 3 {
        return None;
    }
    let [x, y, z] = [0, 1, 2].map(|axis| list[axis].extract_double());
    Some(Vector3::new(x?, y?, z?))
}

fn write_vec3(nbt: &mut NbtCompound, key: &str, value: Option<Vector3<f64>>) {
    if let Some(value) = value {
        nbt.put(
            key,
            NbtTag::List(vec![value.x.into(), value.y.into(), value.z.into()]),
        );
    }
}

impl Player {
    /// Vanilla `ServerPlayer.resetFallDistance`: a living player that was falling triggers
    /// `FALL_FROM_HEIGHT` from where the fall started.
    pub fn on_reset_fall_distance(&self) {
        let start = self.starting_to_fall_position.take();
        if self.living_entity.health.load() > 0.0
            && let Some(start) = start
        {
            self.trigger_advancement(AdvancementTrigger::FallFromHeight { start });
        }
    }

    /// Vanilla `ServerPlayer.trackStartFallingPosition`, every tick: the first tick of a fall
    /// keeps where it started, and a fall starting at or above the last explosion's impact
    /// triggers `FALL_AFTER_EXPLOSION` and forgets the explosion.
    pub(crate) fn track_start_falling_position(&self) {
        if self.living_entity.fall_distance.load() <= 0.0
            || self.starting_to_fall_position.load().is_some()
        {
            return;
        }
        let pos = self.living_entity.entity.pos.load();
        self.starting_to_fall_position.store(Some(pos));
        if let Some(impact) = self.current_explosion_impact_pos.load()
            && impact.y <= pos.y
        {
            let cause = self
                .current_explosion_cause
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            self.trigger_advancement(AdvancementTrigger::FallAfterExplosion {
                start: impact,
                cause,
            });
        }
        self.current_explosion_impact_pos.store(None);
        *self
            .current_explosion_cause
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    /// Vanilla `ServerPlayer.onExplosionHit`: where the explosion hit and what caused it.
    pub(crate) fn record_explosion_hit(&self, source: Option<&dyn crate::entity::EntityBase>) {
        self.current_explosion_impact_pos
            .store(Some(self.living_entity.entity.pos.load()));
        *self
            .current_explosion_cause
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            source.and_then(crate::entity::player::advancement::trigger::EntityRef::of);
    }

    /// Vanilla `ServerPlayer.onEffectAdded` for levitation.
    pub fn start_levitation_tracking(&self) {
        let entity = &self.living_entity.entity;
        self.levitation_start.store(Some((
            entity.pos.load(),
            entity.tick_count.load(Ordering::Relaxed),
        )));
    }

    /// Vanilla `ServerPlayer.tick`: `LEVITATION` every tick while levitating, from where it
    /// started.
    pub(crate) fn tick_levitation_trigger(&self) {
        if let Some((start, start_tick)) = self.levitation_start.load() {
            let tick = self.living_entity.entity.tick_count.load(Ordering::Relaxed);
            self.trigger_advancement(AdvancementTrigger::Levitation {
                start,
                duration: tick.wrapping_sub(start_tick),
            });
        }
    }

    fn is_level(world: &World, dimension: &Dimension) -> bool {
        world.level_key() == dimension.minecraft_name
    }

    /// Vanilla `ServerPlayer.teleport` across dimensions: going from the overworld into the
    /// nether keeps the overworld position the player left from.
    pub(crate) fn record_entered_nether(&self, from: &World, to: &World, from_pos: Vector3<f64>) {
        if Self::is_level(from, &Dimension::OVERWORLD) && Self::is_level(to, &Dimension::THE_NETHER)
        {
            self.entered_nether_position.store(Some(from_pos));
        }
    }

    /// Vanilla `ServerPlayer.triggerDimensionChangeTriggers` (after the player was placed):
    /// `CHANGED_DIMENSION`, then back from the nether into the overworld triggers `NETHER_TRAVEL`; leaving the nether
    /// any other way forgets the entry point.
    pub(crate) fn trigger_dimension_change(&self, from: &World, to: &World) {
        self.trigger_advancement(AdvancementTrigger::EnterDimension {
            from: from.level_key().to_string(),
            to: to.level_key().to_string(),
        });
        if Self::is_level(from, &Dimension::THE_NETHER)
            && Self::is_level(to, &Dimension::OVERWORLD)
            && let Some(entered) = self.entered_nether_position.load()
        {
            self.trigger_advancement(AdvancementTrigger::NetherTravel { start: entered });
        }
        if !Self::is_level(to, &Dimension::THE_NETHER) {
            self.entered_nether_position.store(None);
        }
    }

    /// Vanilla `ServerPlayer.addAdditionalSaveData`: `entered_nether_pos` and
    /// `last_explosion_impact_pos`.
    pub(crate) fn write_distance_trigger_nbt(&self, nbt: &mut NbtCompound) {
        write_vec3(
            nbt,
            "entered_nether_pos",
            self.entered_nether_position.load(),
        );
        write_vec3(
            nbt,
            "last_explosion_impact_pos",
            self.current_explosion_impact_pos.load(),
        );
    }

    /// Vanilla `ServerPlayer.readAdditionalSaveData`.
    pub(crate) fn read_distance_trigger_nbt(&self, nbt: &NbtCompound) {
        self.entered_nether_position
            .store(read_vec3(nbt, "entered_nether_pos"));
        self.current_explosion_impact_pos
            .store(read_vec3(nbt, "last_explosion_impact_pos"));
    }
}
