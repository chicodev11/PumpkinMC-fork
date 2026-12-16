use pumpkin_data::data_component_impl::IDSetContent;
use pumpkin_data::tag::Taggable;
use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use pumpkin_data::Block;
use pumpkin_data::effect::StatusEffect;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use crate::block::entities::BlockEntity;
use crate::world::World;
use pumpkin_inventory::{Clearable, Inventory};

pub struct BeaconBlockEntity {
    pub position: BlockPos,
    pub primary_effect: AtomicI32,
    pub secondary_effect: AtomicI32,
    pub levels: AtomicI32,
    pub dirty: AtomicBool,
    pub payment: Arc<Mutex<ItemStack>>,

    // Vanilla Parity Fields
    pub custom_name: Mutex<Option<String>>,
    pub lock_key: Mutex<Option<String>>,
    pub metadata: super::ContainerMetadata,
    pub last_check_y: AtomicI32,
    /// Vanilla `checkingBeamSections` is not empty (the scan in progress still sees the sky).
    checking_beam: AtomicBool,
    /// Vanilla `beamSections` is not empty (the last finished scan reached the sky).
    beam: AtomicBool,
}

impl BeaconBlockEntity {
    pub const ID: &'static str = "minecraft:beacon";

    // ContainerData Property Constants
    pub const DATA_LEVELS: usize = 0;
    pub const DATA_PRIMARY: usize = 1;
    pub const DATA_SECONDARY: usize = 2;
    pub const NUM_DATA_VALUES: usize = 3;

    #[must_use]
    pub fn new(position: BlockPos) -> Self {
        Self {
            position,
            primary_effect: AtomicI32::new(-1),
            secondary_effect: AtomicI32::new(-1),
            levels: AtomicI32::new(0),
            dirty: AtomicBool::new(false),
            payment: Arc::new(Mutex::new(ItemStack::EMPTY.clone())),
            custom_name: Mutex::new(None),
            lock_key: Mutex::new(None),
            metadata: super::ContainerMetadata::default(),
            // Vanilla `lastCheckY` starts at 0.
            last_check_y: AtomicI32::new(0),
            checking_beam: AtomicBool::new(false),
            beam: AtomicBool::new(false),
        }
    }

    /// Replicates the Java `ContainerData` used to sync values to the `BeaconMenu`
    pub fn get_data(&self, id: usize) -> i32 {
        match id {
            Self::DATA_LEVELS => self.levels.load(Ordering::Relaxed),
            // Vanilla `BeaconMenu.encodeEffect`: registry id + 1, 0 for none.
            Self::DATA_PRIMARY => Self::encode_effect(self.primary_effect.load(Ordering::Relaxed)),
            Self::DATA_SECONDARY => {
                Self::encode_effect(self.secondary_effect.load(Ordering::Relaxed))
            }
            _ => 0,
        }
    }

    pub fn set_data(&self, id: usize, value: i32) {
        match id {
            Self::DATA_LEVELS => self.levels.store(value, Ordering::Relaxed),
            Self::DATA_PRIMARY => self
                .primary_effect
                .store(Self::filter_effect(value - 1), Ordering::Relaxed),
            Self::DATA_SECONDARY => self
                .secondary_effect
                .store(Self::filter_effect(value - 1), Ordering::Relaxed),
            _ => {}
        }
        self.mark_dirty();
    }

    /// Vanilla `BeaconBlockEntity.BEACON_EFFECTS`, by the levels each tier needs.
    const BEACON_EFFECTS: [&'static [&'static StatusEffect]; 4] = [
        &[&StatusEffect::SPEED, &StatusEffect::HASTE],
        &[&StatusEffect::RESISTANCE, &StatusEffect::JUMP_BOOST],
        &[&StatusEffect::STRENGTH],
        &[&StatusEffect::REGENERATION],
    ];

    const fn encode_effect(effect: i32) -> i32 {
        if effect < 0 { 0 } else { effect + 1 }
    }

    /// Vanilla `filterEffect` (`VALID_EFFECTS`): -1 for anything that is not a beacon effect.
    #[must_use]
    pub fn filter_effect(effect: i32) -> i32 {
        let valid = Self::BEACON_EFFECTS
            .iter()
            .flat_map(|tier| tier.iter())
            .any(|candidate| i32::from(candidate.id) == effect);
        if valid { effect } else { -1 }
    }

    /// Vanilla `getRequiredLevelsFor`: 0 for no effect, `i32::MAX` for a non-beacon effect.
    fn required_levels_for(effect: Option<i32>) -> i32 {
        let Some(effect) = effect else {
            return 0;
        };
        Self::BEACON_EFFECTS
            .iter()
            .position(|tier| {
                tier.iter()
                    .any(|candidate| i32::from(candidate.id) == effect)
            })
            .map_or(i32::MAX, |tier| tier as i32 + 1)
    }

    /// Vanilla `BeaconBlockEntity.validateEffects` (effects are registry ids).
    #[must_use]
    pub fn validate_effects(primary: Option<i32>, secondary: Option<i32>, levels: i32) -> bool {
        if secondary.is_some() && levels < 4 {
            return false;
        }
        let primary_levels = Self::required_levels_for(primary);
        let secondary_levels = Self::required_levels_for(secondary);
        if primary_levels > levels || secondary_levels > levels || primary_levels >= 4 {
            return false;
        }
        !(secondary_levels != 0 && secondary_levels < 4 && primary != secondary)
    }

    /// Vanilla `beamSections` is not empty.
    #[must_use]
    pub fn has_beam(&self) -> bool {
        self.beam.load(Ordering::Relaxed)
    }

    /// Vanilla `BeaconBeamBlock`: the beacon, stained glass and stained glass panes.
    fn is_beam_block(block: &Block) -> bool {
        block == &Block::BEACON
            || block.name.ends_with("_stained_glass")
            || block.name.ends_with("_stained_glass_pane")
    }

    /// Vanilla `BeaconBlockEntity.playSound`: blocks category, volume and pitch 1.
    pub fn play_beacon_sound(world: &World, position: &BlockPos, sound: Sound) {
        world.play_sound_fine(
            sound,
            SoundCategory::Blocks,
            &position.to_centered_f64(),
            1.0,
            1.0,
        );
    }

    pub fn update_base(&self, world: &Arc<World>) -> i32 {
        let x = self.position.0.x;
        let y = self.position.0.y;
        let z = self.position.0.z;

        let mut current_level = 0;

        for level in 1..=4 {
            let layer_y = y - level;
            if layer_y < world.dimension.min_y {
                break;
            }

            let mut layer_valid = true;
            for dx in -level..=level {
                for dz in -level..=level {
                    let block_pos = BlockPos::new(x + dx, layer_y, z + dz);
                    let state = world.get_block_state(&block_pos);
                    let block = world.get_block(&block_pos);

                    if !block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_BEACON_BASE_BLOCKS) {
                        layer_valid = false;
                        break;
                    }

                    // Optional: Stricter block type validations can happen here
                    let _ = state;
                }
                if !layer_valid {
                    break;
                }
            }

            if layer_valid {
                current_level = level;
            } else {
                break;
            }
        }

        current_level
    }

    /// Paper `BeaconEffectEvent`: `None` when a plugin cancelled the effect for this player.
    fn beacon_effect_event(
        &self,
        player: &Arc<crate::entity::player::Player>,
        effect: pumpkin_data::potion::Effect,
        is_primary: bool,
    ) -> Option<pumpkin_data::potion::Effect> {
        let Some(event) = player.plugin_event(|player| {
            crate::plugin::api::events::block::beacon_effect::BeaconEffectEvent {
                block: self.position,
                player,
                effect_type: effect.effect_type.minecraft_name.to_string(),
                amplifier: i32::from(effect.amplifier),
                duration: effect.duration,
                is_primary,
                cancelled: false,
            }
        }) else {
            return Some(effect);
        };
        if event.cancelled {
            return None;
        }
        Some(pumpkin_data::potion::Effect {
            effect_type: StatusEffect::from_minecraft_name(&event.effect_type)
                .unwrap_or(effect.effect_type),
            amplifier: u8::try_from(event.amplifier.clamp(0, 255)).unwrap_or(u8::MAX),
            duration: event.duration,
            ..effect
        })
    }

    pub fn apply_effects(&self, world: &Arc<World>, levels: i32) {
        let primary_id = self.primary_effect.load(Ordering::Relaxed);
        let secondary_id = self.secondary_effect.load(Ordering::Relaxed);

        if primary_id < 0 {
            return;
        }

        let primary_effect = StatusEffect::from_id(primary_id as u16);
        let secondary_effect = StatusEffect::from_id(secondary_id as u16);

        // Vanilla duration: (9 + levels * 2) * 20 ticks
        let duration_ticks = (9 + levels * 2) * 20;

        // Base amplifier: primary gets amp 1 (Level II) if secondary matches primary
        let base_amp = i32::from(levels >= 4 && primary_id == secondary_id);

        // Vanilla Range is level * 10 + 10 blocks in each horizontal direction
        let range = f64::from(levels * 10 + 10);
        let pos = self.position.0.to_f64();
        let box_min = [pos.x - range, pos.y - range, pos.z - range];
        let box_max = [
            pos.x + range + 1.0,
            // `expandTowards(0, level.getHeight(), 0)`
            pos.y + range + 1.0 + f64::from(world.dimension.height),
            pos.z + range + 1.0,
        ];
        let bounds = BoundingBox::new_array(box_min, box_max);

        // Apply effect to all players in range
        let players = world.players.load();
        for player in players.iter() {
            if !bounds.intersects(&player.living_entity.entity.bounding_box.load()) {
                continue;
            }

            if let Some(effect) = primary_effect
                && let Some(effect) = self.beacon_effect_event(
                    player,
                    pumpkin_data::potion::Effect {
                        effect_type: effect,

                        duration: duration_ticks,

                        amplifier: base_amp as u8,

                        ambient: true,

                        show_particles: true,

                        show_icon: true,

                        blend: false,
                    },
                    true,
                )
            {
                player.add_effect(effect);
            }

            if levels >= 4
                && primary_id != secondary_id
                && let Some(effect) = secondary_effect
                && let Some(effect) = self.beacon_effect_event(
                    player,
                    pumpkin_data::potion::Effect {
                        effect_type: effect,

                        duration: duration_ticks,

                        amplifier: 0,

                        ambient: true,

                        show_particles: true,

                        show_icon: true,

                        blend: false,
                    },
                    false,
                )
            {
                player.add_effect(effect);
            }
        }
    }
}

impl pumpkin_inventory::window_property::PropertyDelegate for BeaconBlockEntity {
    fn get_property(&self, index: i32) -> i32 {
        usize::try_from(index).map_or(0, |index| self.get_data(index))
    }

    fn set_property(&self, index: i32, value: i32) {
        if let Ok(index) = usize::try_from(index) {
            self.set_data(index, value);
        }
    }

    fn get_properties_size(&self) -> i32 {
        3
    }
}

impl BlockEntity for BeaconBlockEntity {
    fn to_property_delegate(
        self: Arc<Self>,
    ) -> Option<Arc<dyn pumpkin_inventory::window_property::PropertyDelegate>> {
        Some(self)
    }

    fn resource_location(&self) -> &'static str {
        Self::ID
    }

    fn get_position(&self) -> BlockPos {
        self.position
    }

    fn from_nbt(nbt: &pumpkin_nbt::compound::NbtCompound, position: BlockPos) -> Self
    where
        Self: Sized,
    {
        let primary = nbt
            .get_string("primary_effect")
            .and_then(|s| {
                StatusEffect::from_minecraft_name(s)
                    .or_else(|| StatusEffect::from_name(s))
                    .map(|e| e.id as i32)
            })
            .or_else(|| nbt.get_int("primary_effect"))
            .map_or(-1, Self::filter_effect);
        let secondary = nbt
            .get_string("secondary_effect")
            .and_then(|s| {
                StatusEffect::from_minecraft_name(s)
                    .or_else(|| StatusEffect::from_name(s))
                    .map(|e| e.id as i32)
            })
            .or_else(|| nbt.get_int("secondary_effect"))
            .map_or(-1, Self::filter_effect);
        let levels = nbt.get_int("Levels").unwrap_or(0);
        let custom_name = nbt
            .get_string("CustomName")
            .or_else(|| nbt.get_string("custom_name"))
            .map(std::string::ToString::to_string);
        let lock_key = nbt.get_string("Lock").map(std::string::ToString::to_string);

        Self {
            position,
            primary_effect: AtomicI32::new(primary),
            secondary_effect: AtomicI32::new(secondary),
            levels: AtomicI32::new(levels),
            dirty: AtomicBool::new(false),
            payment: Arc::new(Mutex::new(ItemStack::EMPTY.clone())),
            custom_name: Mutex::new(custom_name),
            lock_key: Mutex::new(lock_key),
            metadata: super::ContainerMetadata::from_nbt(nbt),
            // Vanilla `lastCheckY` starts at 0.
            last_check_y: AtomicI32::new(0),
            checking_beam: AtomicBool::new(false),
            beam: AtomicBool::new(false),
        }
    }

    fn write_nbt(&self, nbt: &mut NbtCompound) {
        let primary = self.primary_effect.load(Ordering::Relaxed);
        if primary >= 0 {
            if let Some(eff) = <StatusEffect as IDSetContent>::from_id(primary as u16) {
                nbt.put_string("primary_effect", eff.minecraft_name.to_string());
            } else {
                nbt.put_int("primary_effect", primary);
            }
        }
        let secondary = self.secondary_effect.load(Ordering::Relaxed);
        if secondary >= 0 {
            if let Some(eff) = <StatusEffect as IDSetContent>::from_id(secondary as u16) {
                nbt.put_string("secondary_effect", eff.minecraft_name.to_string());
            } else {
                nbt.put_int("secondary_effect", secondary);
            }
        }
        nbt.put_int("Levels", self.levels.load(Ordering::Relaxed));

        if let Some(name) = &*self
            .custom_name
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            nbt.put_string("CustomName", name.clone());
        }
        if let Some(lock) = &*self
            .lock_key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            nbt.put_string("Lock", lock.clone());
        }
        self.metadata.write_nbt(nbt);
    }

    fn apply_item_components(&self, stack: &ItemStack) {
        self.metadata.apply_item_components(stack);
    }

    fn collect_item_components(&self, stack: &mut ItemStack) {
        self.metadata.collect_name_only(stack);
    }

    fn collect_pick_item_components(&self, stack: &mut ItemStack) {
        self.metadata.collect_item_components(stack);
    }

    fn get_lock(&self) -> Option<pumpkin_data::data_component_impl::LockImpl> {
        self.metadata.get_lock()
    }

    fn get_custom_name(&self) -> Option<pumpkin_util::text::TextComponent> {
        self.metadata.get_custom_name()
    }

    /// Vanilla `BeaconBlockEntity.tick`: the beam scan climbs 10 blocks a tick from the beacon to
    /// the world surface (stained glass and blocks letting light through keep it, bedrock too);
    /// every 80 game ticks the pyramid is measured (while there is a beam) and the effects and
    /// ambient sound apply; a finished scan that turns the beacon on or off plays its sound, and
    /// turning on triggers `CONSTRUCT_BEACON` for players next to it.
    fn tick(&self, world: &Arc<World>) {
        let (x, y, z) = (self.position.0.x, self.position.0.y, self.position.0.z);
        let mut check_pos = if self.last_check_y.load(Ordering::Relaxed) < y {
            self.checking_beam.store(false, Ordering::Relaxed);
            self.last_check_y.store(y - 1, Ordering::Relaxed);
            self.position
        } else {
            BlockPos::new(x, self.last_check_y.load(Ordering::Relaxed) + 1, z)
        };
        let height = world.get_heightmap_height(
            pumpkin_world::chunk::ChunkHeightmapType::WorldSurface,
            x,
            z,
        );
        for _ in 0..10 {
            if check_pos.0.y > height {
                break;
            }
            let (block, state) = world.get_block_and_state(&check_pos);
            if Self::is_beam_block(block) {
                // A beam block starts or continues a section.
                self.checking_beam.store(true, Ordering::Relaxed);
            } else if !self.checking_beam.load(Ordering::Relaxed)
                || (state.opacity >= 15 && block != &Block::BEDROCK)
            {
                self.checking_beam.store(false, Ordering::Relaxed);
                self.last_check_y.store(height, Ordering::Relaxed);
                break;
            }
            check_pos = check_pos.up();
            self.last_check_y.fetch_add(1, Ordering::Relaxed);
        }

        let levels_before = self.levels.load(Ordering::Relaxed);
        if world.get_world_age() % 80 == 0 {
            if self.has_beam() {
                let levels = self.update_base(world);
                self.levels.store(levels, Ordering::Relaxed);
            }
            let levels = self.levels.load(Ordering::Relaxed);
            if levels > 0 && self.has_beam() {
                self.apply_effects(world, levels);
                Self::play_beacon_sound(world, &self.position, Sound::BlockBeaconAmbient);
            }
        }

        if self.last_check_y.load(Ordering::Relaxed) >= height {
            self.last_check_y
                .store(world.dimension.min_y - 1, Ordering::Relaxed);
            let was_active = levels_before > 0;
            self.beam.store(
                self.checking_beam.load(Ordering::Relaxed),
                Ordering::Relaxed,
            );
            let levels = self.levels.load(Ordering::Relaxed);
            let is_active = levels > 0;
            if !was_active && is_active {
                Self::play_beacon_sound(world, &self.position, Sound::BlockBeaconActivate);
                let min = self.position.0.to_f64();
                let area = BoundingBox::new(
                    Vector3::new(min.x, min.y - 4.0, min.z),
                    Vector3::new(min.x, min.y, min.z),
                )
                .expand(10.0, 5.0, 10.0);
                for player in world.get_players_at_box(&area) {
                    player.trigger_advancement(
                        crate::entity::player::advancement::trigger::AdvancementTrigger::ConstructBeacon {
                            level: levels,
                        },
                    );
                }
                world.plugin_event(|| {
                    crate::plugin::api::events::block::beacon_activated::BeaconActivatedEvent {
                        block: self.position,
                        levels,
                    }
                });
            } else if was_active && !is_active {
                Self::play_beacon_sound(world, &self.position, Sound::BlockBeaconDeactivate);
                world.plugin_event(|| {
                    crate::plugin::api::events::block::beacon_deactivated::BeaconDeactivatedEvent {
                        block: self.position,
                    }
                });
            }
        }
    }

    /// Vanilla `BeaconBlockEntity.setRemoved`: the deactivate sound, then the usual removal.
    fn on_block_replaced(self: Arc<Self>, world: &Arc<World>, position: &BlockPos) {
        Self::play_beacon_sound(world, position, Sound::BlockBeaconDeactivate);
        world.scatter_inventory(position, &(self as Arc<dyn Inventory>));
    }

    fn chunk_data_nbt(&self) -> Option<NbtCompound> {
        let mut nbt = NbtCompound::new();
        let primary = self.primary_effect.load(Ordering::Relaxed);
        if primary >= 0 {
            if let Some(eff) = <StatusEffect as IDSetContent>::from_id(primary as u16) {
                nbt.put_string("primary_effect", eff.minecraft_name.to_string());
            } else {
                nbt.put_int("primary_effect", primary);
            }
        }
        let secondary = self.secondary_effect.load(Ordering::Relaxed);
        if secondary >= 0 {
            if let Some(eff) = <StatusEffect as IDSetContent>::from_id(secondary as u16) {
                nbt.put_string("secondary_effect", eff.minecraft_name.to_string());
            } else {
                nbt.put_int("secondary_effect", secondary);
            }
        }
        nbt.put_int("Levels", self.levels.load(Ordering::Relaxed));
        if let Ok(name) = self.custom_name.try_lock()
            && let Some(ref name) = *name
        {
            nbt.put_string("CustomName", name.clone());
        }
        if let Ok(lock) = self.lock_key.try_lock()
            && let Some(ref lock) = *lock
        {
            nbt.put_string("Lock", lock.clone());
        }
        Some(nbt)
    }

    fn bedrock_block_actor_data(
        &self,
        _state_id: pumpkin_data::BlockStateId,
    ) -> Option<NbtCompound> {
        let name_guard = self.custom_name.lock().ok();
        let name = name_guard.as_ref().and_then(|n| n.as_deref());
        Some(build_beacon_actor(
            self.position,
            self.primary_effect.load(Ordering::Relaxed),
            self.secondary_effect.load(Ordering::Relaxed),
            name,
        ))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Inventory for BeaconBlockEntity {
    fn size(&self) -> usize {
        1
    }

    fn is_empty(&self) -> bool {
        self.payment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
    }

    fn get_stack(&self, slot: usize) -> ItemStack {
        if slot == 0 {
            self.payment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        } else {
            ItemStack::EMPTY.clone()
        }
    }

    fn remove_stack(&self, slot: usize) -> ItemStack {
        if slot == 0 {
            let mut removed = ItemStack::EMPTY.clone();
            let mut guard = self
                .payment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::swap(&mut removed, &mut *guard);
            self.mark_dirty();
            removed
        } else {
            ItemStack::EMPTY.clone()
        }
    }

    fn remove_stack_specific(&self, slot: usize, amount: u8) -> ItemStack {
        if slot == 0 {
            let mut stack = self
                .payment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if stack.is_empty() {
                return ItemStack::EMPTY.clone();
            }
            let res = stack.split(amount);
            self.mark_dirty();
            res
        } else {
            ItemStack::EMPTY.clone()
        }
    }

    fn set_stack(&self, slot: usize, stack: ItemStack) {
        if slot == 0 {
            *self
                .payment
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = stack;
            self.mark_dirty();
        }
    }

    fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Clearable for BeaconBlockEntity {
    fn clear(&self) {
        if let Ok(mut payment) = self.payment.try_lock() {
            *payment = ItemStack::EMPTY.clone();
        }
    }
}

/// Builds the Bedrock block-actor NBT for beacons.
#[must_use]
pub fn build_beacon_actor(
    position: BlockPos,
    primary: i32,
    secondary: i32,
    custom_name: Option<&str>,
) -> NbtCompound {
    super::bedrock::BedrockBlockActorBuilder::new("Beacon", position)
        .movable(false)
        .custom_name(custom_name)
        .put_int("primary", primary.max(0))
        .put_int("secondary", secondary.max(0))
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beacon_actor_builder() {
        let pos = BlockPos::new(5, 64, 5);
        let nbt = build_beacon_actor(pos, 1, 1, None);
        assert_eq!(nbt.get_string("id"), Some("Beacon"));
        assert_eq!(nbt.get_int("primary"), Some(1));
        assert_eq!(nbt.get_int("secondary"), Some(1));
        assert_eq!(nbt.get_bool("isMovable"), Some(false));
    }
}
