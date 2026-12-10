use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase, living::LivingEntity};
use crate::server::Server;
use crossbeam::atomic::AtomicCell;
use pumpkin_data::BlockDirection;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_protocol::java::client::play::{CSetEntityMetadata, Metadata};
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::vector3::Vector3;

/// An item frame or glow item frame.
///
/// Holds the displayed item and its rotation so that comparators can read the
/// frame's analog output and so frames from vanilla worlds keep their data
/// across save cycles.
pub struct ItemFrameEntity {
    entity: Entity,
    item_stack: Mutex<ItemStack>,
    /// Rotation of the displayed item, always in `0..8`.
    rotation: AtomicU8,
    /// The direction the frame faces, i.e. the axis pointing away from the
    /// block it hangs on. Stored as the vanilla 3D direction index
    /// (0 = down, 1 = up, 2 = north, 3 = south, 4 = west, 5 = east).
    facing: AtomicU8,
    item_drop_chance: AtomicCell<f32>,
    invisible: AtomicBool,
    fixed: AtomicBool,
    /// Vanilla `BlockAttachedEntity.ticksSinceLastCheck`.
    ticks_since_last_check: AtomicU32,
}

impl ItemFrameEntity {
    /// Facing used when a frame is created without NBT, matching vanilla.
    const DEFAULT_FACING: BlockDirection = BlockDirection::South;

    pub fn new(entity: Entity) -> Self {
        let facing = Self::DEFAULT_FACING.to_index();
        // The spawn packet reads the direction from the entity data field, so
        // it has to agree with `facing` or the frame spawns facing elsewhere.
        entity.data.store(i32::from(facing), Ordering::Relaxed);
        Self {
            entity,
            item_stack: Mutex::new(ItemStack::EMPTY.clone()),
            rotation: AtomicU8::new(0),
            facing: AtomicU8::new(facing),
            item_drop_chance: AtomicCell::new(1.0),
            invisible: AtomicBool::new(false),
            fixed: AtomicBool::new(false),
            ticks_since_last_check: AtomicU32::new(0),
        }
    }

    pub const fn is_glow(&self) -> bool {
        self.entity.entity_type.id == EntityType::GLOW_ITEM_FRAME.id
    }

    pub const fn get_add_item_sound(&self) -> Sound {
        if self.is_glow() {
            Sound::EntityGlowItemFrameAddItem
        } else {
            Sound::EntityItemFrameAddItem
        }
    }

    pub const fn get_remove_item_sound(&self) -> Sound {
        if self.is_glow() {
            Sound::EntityGlowItemFrameRemoveItem
        } else {
            Sound::EntityItemFrameRemoveItem
        }
    }

    pub const fn get_rotate_item_sound(&self) -> Sound {
        if self.is_glow() {
            Sound::EntityGlowItemFrameRotateItem
        } else {
            Sound::EntityItemFrameRotateItem
        }
    }

    pub const fn get_break_sound(&self) -> Sound {
        if self.is_glow() {
            Sound::EntityGlowItemFrameBreak
        } else {
            Sound::EntityItemFrameBreak
        }
    }

    pub const fn get_place_sound(&self) -> Sound {
        if self.is_glow() {
            Sound::EntityGlowItemFramePlace
        } else {
            Sound::EntityItemFramePlace
        }
    }

    pub fn get_facing(&self) -> BlockDirection {
        BlockDirection::from_index(self.facing.load(Ordering::Relaxed))
            .unwrap_or(Self::DEFAULT_FACING)
    }

    pub fn set_facing(&self, facing: BlockDirection) {
        let index = facing.to_index();
        self.facing.store(index, Ordering::Relaxed);
        self.entity.data.store(i32::from(index), Ordering::Relaxed);
    }

    pub fn get_item(&self) -> ItemStack {
        self.item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn set_item(&self, mut item_stack: ItemStack, update_neighbours: bool) {
        if !item_stack.is_empty() {
            item_stack.item_count = 1;
        }

        let play_sound = !item_stack.is_empty();
        let item_serializer = ItemStackSerializer::from(item_stack.clone());
        *self
            .item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = item_stack;

        self.entity.set_synced_data(
            pumpkin_data::tracked_data::item_frame::ITEM,
            item_serializer,
        );

        if play_sound {
            self.entity.play_sound(self.get_add_item_sound());
        }

        if update_neighbours {
            let world = self.entity.world.load();
            let pos = self.entity.block_pos.load();
            world.update_neighbors(&pos, None);
        }
    }

    pub fn get_rotation(&self) -> u8 {
        self.rotation.load(Ordering::Relaxed) % 8
    }

    pub fn set_rotation(&self, rotation: u8, update_neighbours: bool) {
        let rot = rotation % 8;
        self.rotation.store(rot, Ordering::Relaxed);

        self.entity
            .set_synced_data(pumpkin_data::tracked_data::item_frame::ROTATION, rot as i32);

        if update_neighbours {
            let world = self.entity.world.load();
            let pos = self.entity.block_pos.load();
            world.update_neighbors(&pos, None);
        }
    }

    pub fn get_drop_chance(&self) -> f32 {
        self.item_drop_chance.load()
    }

    pub fn set_drop_chance(&self, chance: f32) {
        self.item_drop_chance.store(chance);
    }

    pub fn is_fixed(&self) -> bool {
        self.fixed.load(Ordering::Relaxed)
    }

    pub fn set_fixed(&self, fixed: bool) {
        self.fixed.store(fixed, Ordering::Relaxed);
    }

    pub fn is_invisible(&self) -> bool {
        self.invisible.load(Ordering::Relaxed)
    }

    pub fn set_invisible(&self, invisible: bool) {
        self.invisible.store(invisible, Ordering::Relaxed);
    }

    pub fn get_frame_item_stack(&self) -> ItemStack {
        if self.is_glow() {
            ItemStack::new(1, &Item::GLOW_ITEM_FRAME)
        } else {
            ItemStack::new(1, &Item::ITEM_FRAME)
        }
    }

    pub fn get_frame_item_stack_with_data(&self) -> ItemStack {
        let mut stack = self.get_frame_item_stack();
        if let Some(custom_name) = self.entity.custom_name.load().as_ref().clone() {
            stack.set_custom_name(custom_name.to_pretty_console());
        }
        stack
    }

    pub fn get_pick_result(&self) -> ItemStack {
        let framed_stack = self.get_item();
        if framed_stack.is_empty() {
            self.get_frame_item_stack_with_data()
        } else {
            framed_stack
        }
    }

    /// The comparator signal this frame produces.
    ///
    /// Vanilla: `getItem().isEmpty() ? 0 : getRotation() % 8 + 1`.
    pub fn get_analog_output(&self) -> u8 {
        if self
            .item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
        {
            0
        } else {
            self.rotation.load(Ordering::Relaxed) % 8 + 1
        }
    }

    /// Vanilla `ItemFrame.dropItem`: the drops, then the frame change is heard (also for a
    /// fixed frame, which drops nothing).
    pub fn drop_item(&self, caused_by: Option<&dyn EntityBase>, with_frame: bool) {
        self.drop_contents(caused_by, with_frame);
        self.emit_block_change(caused_by);
    }

    fn emit_block_change(&self, source: Option<&dyn EntityBase>) {
        self.entity.world.load().emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::BlockChange.name(),
            self.entity.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: source,
            },
        );
    }

    fn drop_contents(&self, caused_by: Option<&dyn EntityBase>, with_frame: bool) {
        if self.is_fixed() {
            return;
        }

        let world = self.entity.world.load();
        let item_stack = self.get_item();
        let entity_drops = world.level_info.load().game_rules.entity_drops;
        if entity_drops || caused_by.is_none() {
            self.remove_framed_map(&item_stack);
        }
        *self
            .item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = ItemStack::EMPTY.clone();
        let item_serializer = ItemStackSerializer::from(ItemStack::EMPTY.clone());
        self.entity.set_synced_data(
            pumpkin_data::tracked_data::item_frame::ITEM,
            item_serializer,
        );

        let is_creative_player = caused_by.is_some_and(|s| {
            s.cast_any()
                .downcast_ref::<Player>()
                .is_some_and(Player::is_creative)
        });

        if is_creative_player || !entity_drops {
            return;
        }

        // A frame on a ceiling drops its items clear of the block above.
        let offset_y = if self.get_facing() == BlockDirection::Down {
            -0.25
        } else {
            0.0
        };
        let offset = Vector3::new(0.0, offset_y, 0.0);

        if with_frame {
            self.entity
                .spawn_at_location_with_offset(self.get_frame_item_stack_with_data(), offset);
        }

        if !item_stack.is_empty() {
            let drop_chance = self.item_drop_chance.load();
            if rand::random::<f32>() < drop_chance {
                self.entity
                    .spawn_at_location_with_offset(item_stack, offset);
            }
        }
    }
}

impl ItemFrameEntity {
    /// Vanilla `ItemFrame.survives`: fixed frames always stay; otherwise the frame's box
    /// (`getPopBox`, always the non-map size) must be clear and the block behind solid, or a
    /// repeater/comparator for a frame on a wall.
    fn survives(&self) -> bool {
        self.is_fixed() || self.fits()
    }

    /// Vanilla `HangingEntity.canBePlaced`: inside the border too, which only placing checks.
    pub fn can_be_placed(&self) -> bool {
        self.entity
            .world
            .load()
            .no_border_collision(self, self.pop_box())
            && self.survives()
    }

    /// Vanilla `HangingEntity.getPopBox`: always the size without a map.
    fn pop_box(&self) -> BoundingBox {
        let step = self.get_facing().to_offset();
        let pos = self.entity.block_pos.load();
        let center = Vector3::new(
            f64::from(pos.0.x) + 0.5 - f64::from(step.x) * 0.46875,
            f64::from(pos.0.y) + 0.5 - f64::from(step.y) * 0.46875,
            f64::from(pos.0.z) + 0.5 - f64::from(step.z) * 0.46875,
        );
        let size = |axis_step: i32| if axis_step == 0 { 0.75 } else { 0.0625 };
        BoundingBox::of_size(center, size(step.x), size(step.y), size(step.z))
    }

    fn fits(&self) -> bool {
        let entity = &self.entity;
        let facing = self.get_facing();
        let pos = entity.block_pos.load();
        let pop_box = self.pop_box();
        let horizontal = facing.is_horizontal();
        super::hanging_survives(
            entity,
            pop_box,
            facing,
            [pos.offset(facing.opposite().to_offset())],
            |block, state| {
                state.is_solid() || (horizontal && crate::block::blocks::redstone::is_diode(block))
            },
            true,
        )
    }

    /// Vanilla `removeFramedMap`: the map forgets this frame's marker.
    fn remove_framed_map(&self, stack: &ItemStack) {
        let Some(id) = stack.get_data_component::<pumpkin_data::data_component_impl::MapIdImpl>()
        else {
            return;
        };
        let world = self.entity.world.load();
        if let Some(map) = world
            .server
            .upgrade()
            .and_then(|server| server.map_manager.get_map(id.id))
        {
            map.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .removed_from_frame(&self.entity.block_pos.load(), self.entity.entity_id);
        }
    }

    /// Vanilla `ServerEntity.sendChanges` for item frames: every 10 ticks the framed map is
    /// ticked for, and sent to, every player in the level.
    fn tick_framed_map(&self, server: &Server) {
        if self.entity.tick_count.load(Ordering::Relaxed) % 10 != 0 {
            return;
        }
        let stack = self.get_item();
        let Some(id) = stack
            .get_data_component::<pumpkin_data::data_component_impl::MapIdImpl>()
            .map(|id| id.id)
        else {
            return;
        };
        let Some(map) = server.map_manager.get_map(id) else {
            return;
        };
        // `Direction.get2DDataValue`
        let direction_2d = match self.get_facing() {
            BlockDirection::South => 0,
            BlockDirection::West => 1,
            BlockDirection::North => 2,
            BlockDirection::East => 3,
            BlockDirection::Up | BlockDirection::Down => -1,
        };
        let frame = crate::world::map::FrameRef {
            pos: self.entity.block_pos.load(),
            direction_2d,
            entity_id: self.entity.entity_id,
        };
        let decorations = crate::world::map::stack_decorations(&stack);
        let world = self.entity.world.load();
        let mut map = map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for player in world.players.load().iter() {
            map.tick_carried_by(player, id, &decorations, Some(frame));
            map.send_update(id, player);
        }
    }
}

impl EntityBase for ItemFrameEntity {
    /// Vanilla `BlockAttachedEntity.tick`: no base tick; below-world check, and every 100
    /// ticks the frame pops off when its support is gone.
    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        let entity = &self.entity;
        entity.update_last_pos();
        entity.check_out_of_world(caller);
        let ticks = self.ticks_since_last_check.fetch_add(1, Ordering::Relaxed);
        if ticks >= super::SURVIVAL_CHECK_INTERVAL {
            self.ticks_since_last_check.store(0, Ordering::Relaxed);
            if !entity.is_removed() && !self.survives() && !super::fire_hanging_break(entity, None)
            {
                // `ItemFrame.dropItem(level, null)`: break sound, frame and item drop.
                entity.play_sound(self.get_break_sound());
                self.drop_item(None, true);
                entity.remove();
                return;
            }
        }
        self.tick_framed_map(server);
    }

    fn can_hit(&self) -> bool {
        true
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        let item = self
            .item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(item_compound) = item.to_nbt() {
            nbt.put_compound("Item", item_compound);
        }
        nbt.put_float("ItemDropChance", self.item_drop_chance.load());
        nbt.put_byte("ItemRotation", self.rotation.load(Ordering::Relaxed) as i8);
        nbt.put_byte("Facing", self.facing.load(Ordering::Relaxed) as i8);
        nbt.put_bool("Invisible", self.invisible.load(Ordering::Relaxed));
        nbt.put_bool("Fixed", self.fixed.load(Ordering::Relaxed));
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        if let Some(item_compound) = nbt.get_compound("Item")
            && let Some(stack) = ItemStack::read_item_stack(item_compound)
        {
            *self
                .item_stack
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = stack;
        }
        self.rotation.store(
            (nbt.get_byte("ItemRotation").unwrap_or(0) as u8) % 8,
            Ordering::Relaxed,
        );
        let facing = nbt.get_byte("Facing").unwrap_or(0) as u8 % 6;
        self.facing.store(facing, Ordering::Relaxed);
        // The spawn packet's data field carries the frame's direction.
        self.entity.data.store(i32::from(facing), Ordering::Relaxed);
        self.item_drop_chance
            .store(nbt.get_float("ItemDropChance").unwrap_or(1.0));
        self.invisible.store(
            nbt.get_bool("Invisible").unwrap_or(false),
            Ordering::Relaxed,
        );
        self.fixed
            .store(nbt.get_bool("Fixed").unwrap_or(false), Ordering::Relaxed);
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn init_data_tracker(&self) {
        let item_serializer = ItemStackSerializer::from(
            self.item_stack
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        );
        let rotation = self.get_rotation() as i32;

        self.entity.set_synced_data(
            pumpkin_data::tracked_data::item_frame::ITEM,
            item_serializer,
        );
        self.entity
            .set_synced_data(pumpkin_data::tracked_data::item_frame::ROTATION, rotation);
    }

    fn send_java_spawn_packet(&self, client: &crate::net::java::JavaClient) {
        let spawn_packet = self.entity.create_spawn_packet();
        if let Ok(data) = client.serialize_packet(&spawn_packet) {
            client.try_enqueue_packet(data);
        }

        let ver = pumpkin_data::packet::CURRENT_MC_VERSION;
        let item_serializer = ItemStackSerializer::from(
            self.item_stack
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        );
        let rotation = self.get_rotation() as i32;

        let mut data = Vec::new();
        let meta_item = Metadata::new(
            pumpkin_data::tracked_data::item_frame::ITEM,
            item_serializer,
        );
        let meta_rot = Metadata::new(pumpkin_data::tracked_data::item_frame::ROTATION, rotation);

        if meta_item.write(&mut data, &ver).is_ok() && meta_rot.write(&mut data, &ver).is_ok() {
            data.push(255);
            let meta_packet = CSetEntityMetadata::new(self.entity.entity_id.into(), data.into());
            if let Ok(meta_data) = client.serialize_packet(&meta_packet) {
                client.try_enqueue_packet(meta_data);
            }
        }
    }

    fn interact(&self, player: &Arc<Player>, item_stack: &mut ItemStack) -> bool {
        if self.is_fixed() {
            return false;
        }

        let frame_has_item = !self.get_item().is_empty();
        let has_held_item = !item_stack.is_empty();

        // Paper `PlayerItemFrameChangeEvent` (rotate or place)
        let action = if frame_has_item {
            "ROTATE"
        } else if has_held_item && !self.entity.removed.load(Ordering::Relaxed) {
            "PLACE"
        } else {
            ""
        };
        if !action.is_empty()
            && let Some(frame) = self.entity.world.load().get_entity_by_id(self.entity.entity_id)
            && player
                .plugin_event(|player| {
                    crate::plugin::api::events::player::player_item_frame_change::PlayerItemFrameChangeEvent {
                        player,
                        item_frame: frame,
                        item: if frame_has_item {
                            self.get_item()
                        } else {
                            item_stack.copy_with_count(1)
                        },
                        action: action.to_string(),
                        cancelled: false,
                    }
                })
                .is_some_and(|event| event.cancelled)
        {
            return true;
        }

        if frame_has_item {
            let new_rot = self.get_rotation() + 1;
            self.set_rotation(new_rot, true);
            self.entity.play_sound(self.get_rotate_item_sound());
            self.emit_block_change(Some(player.as_ref()));
            true
        } else if has_held_item && !self.entity.removed.load(Ordering::Relaxed) {
            let mut new_stack = item_stack.clone();
            new_stack.item_count = 1;
            self.set_item(new_stack, true);
            self.emit_block_change(Some(player.as_ref()));

            if !player.is_creative() {
                item_stack.decrement(1);
            }
            true
        } else {
            false
        }
    }

    fn damage_with_context(
        &self,
        _caller: &dyn EntityBase,
        _amount: f32,
        damage_type: DamageType,
        _position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        // Vanilla `DamageSource.getEntity`: the attacker drops and is heard
        let attacker = cause.or(source);
        let fixed = self.is_fixed();
        let is_creative_player = source.is_some_and(|s| {
            s.cast_any()
                .downcast_ref::<Player>()
                .is_some_and(Player::is_creative)
        });
        let bypasses_invuln =
            damage_type == DamageType::OUT_OF_WORLD || damage_type == DamageType::GENERIC_KILL;

        if fixed {
            if !bypasses_invuln && !is_creative_player {
                return false;
            }
            if super::fire_hanging_break(&self.entity, source) {
                return false;
            }
            self.drop_item(attacker, true);
            self.entity.kill_by(self, attacker);
            return true;
        }

        if self.entity.is_invulnerable_to(&damage_type, attacker) {
            return false;
        }
        let has_item = !self.get_item().is_empty();
        let is_explosion =
            damage_type == DamageType::EXPLOSION || damage_type == DamageType::PLAYER_EXPLOSION;

        if !is_explosion && has_item {
            self.drop_item(attacker, false);
            self.entity.play_sound(self.get_remove_item_sound());
        } else {
            if super::is_mob_griefing_denied(&self.entity, attacker)
                || super::fire_hanging_break(&self.entity, source)
            {
                return false;
            }
            self.drop_item(attacker, true);
            self.entity.play_sound(self.get_break_sound());
            self.entity.kill_by(self, attacker);
        }
        true
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}
