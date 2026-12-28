mod chest;
pub mod command_block;
pub(crate) mod container;
mod furnace;
mod hopper;
mod new_movement;
mod rideable;
mod spawner;
mod tnt;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crossbeam::atomic::AtomicCell;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_protocol::codec::var_int::VarInt;

use pumpkin_protocol::java::client::play::MinecartStep;
use pumpkin_protocol::java::server::play::SPlayerInput;
use rand::RngExt;

use crate::entity::projectile::abstract_arrow::is_abstract_arrow;
use crate::{
    entity::{Entity, EntityBase, living::LivingEntity, player::Player},
    server::Server,
};
use pumpkin_data::block_properties::{
    PoweredRailLikeProperties, RailLikeProperties, RailShape, RailShapeStraight,
};
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockStateId};
use pumpkin_inventory::Inventory;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::vehicle::vehicle::VehicleEntity;
use chest::ChestMinecart;
use command_block::CommandBlockMinecart;
use container::MinecartInventory;
use furnace::FurnaceMinecart;
use hopper::HopperMinecart;
use new_movement::NewMovement;
use rideable::RideableMinecart;
use spawner::SpawnerMinecart;
use tnt::TntMinecart;

/// Vanilla `AbstractMinecart.exits`: the two block offsets a rail shape connects.
const fn get_exits(shape: RailShape) -> ([i32; 3], [i32; 3]) {
    const NORTH: [i32; 3] = [0, 0, -1];
    const SOUTH: [i32; 3] = [0, 0, 1];
    const WEST: [i32; 3] = [-1, 0, 0];
    const EAST: [i32; 3] = [1, 0, 0];
    match shape {
        RailShape::NorthSouth => (NORTH, SOUTH),
        RailShape::EastWest => (WEST, EAST),
        RailShape::AscendingEast => ([-1, -1, 0], EAST),
        RailShape::AscendingWest => (WEST, [1, -1, 0]),
        RailShape::AscendingNorth => (NORTH, [0, -1, 1]),
        RailShape::AscendingSouth => ([0, -1, -1], SOUTH),
        RailShape::SouthEast => (SOUTH, EAST),
        RailShape::SouthWest => (SOUTH, WEST),
        RailShape::NorthWest => (NORTH, WEST),
        RailShape::NorthEast => (NORTH, EAST),
    }
}

/// The shape of a rail block state (`BaseRailBlock.getShapeProperty`).
fn rail_shape(block: &Block, state_id: BlockStateId) -> RailShape {
    if block == &Block::RAIL {
        RailLikeProperties::from_state_id(state_id).shape
    } else {
        match PoweredRailLikeProperties::from_state_id(state_id).shape {
            RailShapeStraight::NorthSouth => RailShape::NorthSouth,
            RailShapeStraight::EastWest => RailShape::EastWest,
            RailShapeStraight::AscendingEast => RailShape::AscendingEast,
            RailShapeStraight::AscendingWest => RailShape::AscendingWest,
            RailShapeStraight::AscendingNorth => RailShape::AscendingNorth,
            RailShapeStraight::AscendingSouth => RailShape::AscendingSouth,
        }
    }
}

fn is_rail(block: &Block) -> bool {
    block.has_tag(&tag::Block::MINECRAFT_RAILS)
}

/// Vanilla `Entity.getInputVector(input, 1.0, yRot)` for a rider's `getLastClientMoveIntent`.
fn rider_move_intent(input: i8, yaw: f32) -> Vector3<f64> {
    let pressed = |flag: i8| input & flag != 0;
    let axis = |positive: bool, negative: bool| -> f64 {
        if positive == negative {
            0.0
        } else if positive {
            1.0
        } else {
            -1.0
        }
    };
    let mut x = axis(pressed(SPlayerInput::LEFT), pressed(SPlayerInput::RIGHT));
    let mut z = axis(
        pressed(SPlayerInput::FORWARD),
        pressed(SPlayerInput::BACKWARD),
    );
    let length_squared = x * x + z * z;
    if length_squared < 1.0e-7 {
        return Vector3::new(0.0, 0.0, 0.0);
    }
    if length_squared > 1.0 {
        let length = length_squared.sqrt();
        x /= length;
        z /= length;
    }
    let radians = yaw * (std::f32::consts::PI / 180.0);
    let sin = f64::from(radians.sin());
    let cos = f64::from(radians.cos());
    Vector3::new(x * cos - z * sin, 0.0, z * cos + x * sin)
}

pub(crate) const fn is_minecart(entity_type: &EntityType) -> bool {
    entity_type.id == EntityType::MINECART.id
        || entity_type.id == EntityType::CHEST_MINECART.id
        || entity_type.id == EntityType::COMMAND_BLOCK_MINECART.id
        || entity_type.id == EntityType::FURNACE_MINECART.id
        || entity_type.id == EntityType::HOPPER_MINECART.id
        || entity_type.id == EntityType::SPAWNER_MINECART.id
        || entity_type.id == EntityType::TNT_MINECART.id
}

pub struct MinecartEntity {
    pub vehicle: VehicleEntity,
    kind: MinecartKind,
    /// Vanilla `flipped` (`FlippedRotation`): the cart faces against its yaw.
    flipped: AtomicBool,
    /// Vanilla `DisplayState`: the block shown instead of the cart's own.
    display_state: AtomicCell<Option<BlockStateId>>,
    display_offset: AtomicI32,
    /// The movement of the `minecart_improvements` experiment, if it is enabled. Vanilla also
    /// picks the behavior when the cart is created.
    new_movement: Option<NewMovement>,
}

enum MinecartKind {
    Rideable(RideableMinecart),
    Chest(ChestMinecart),
    CommandBlock(CommandBlockMinecart),
    Furnace(FurnaceMinecart),
    Hopper(HopperMinecart),
    Spawner(SpawnerMinecart),
    Tnt(TntMinecart),
    Other,
}

impl MinecartKind {
    /// Vanilla `getDefaultDisplayOffset`.
    const fn default_display_offset(&self) -> i32 {
        match self {
            Self::Chest(_) => 8,
            Self::Hopper(_) => 1,
            _ => 6,
        }
    }
}

impl MinecartEntity {
    fn send_display_metadata(&self) {
        let entity = &self.vehicle.entity;
        entity.set_synced_data(
            pumpkin_data::tracked_data::minecart::DATA_ID_CUSTOM_DISPLAY_BLOCK,
            VarInt(
                self.display_state
                    .load()
                    .map_or(0, |state| i32::from(state.as_u16())),
            ),
        );
        entity.set_synced_data(
            pumpkin_data::tracked_data::minecart::DATA_ID_DISPLAY_OFFSET,
            VarInt(self.display_offset.load(Ordering::Relaxed)),
        );
    }

    pub fn new(mut entity: Entity) -> Self {
        entity.blocks_building = true;
        let kind = match entity.entity_type.id {
            id if id == EntityType::MINECART.id => MinecartKind::Rideable(RideableMinecart),
            id if id == EntityType::CHEST_MINECART.id => MinecartKind::Chest(ChestMinecart::new()),
            id if id == EntityType::COMMAND_BLOCK_MINECART.id => {
                MinecartKind::CommandBlock(CommandBlockMinecart::new())
            }
            id if id == EntityType::FURNACE_MINECART.id => {
                MinecartKind::Furnace(FurnaceMinecart::new())
            }
            id if id == EntityType::HOPPER_MINECART.id => {
                MinecartKind::Hopper(HopperMinecart::new())
            }
            id if id == EntityType::SPAWNER_MINECART.id => {
                MinecartKind::Spawner(SpawnerMinecart::new())
            }
            id if id == EntityType::TNT_MINECART.id => MinecartKind::Tnt(TntMinecart::new()),
            _ => MinecartKind::Other,
        };
        // Vanilla `AbstractMinecart.useExperimentalMovement`.
        let new_movement = entity
            .world
            .load()
            .server
            .upgrade()
            .is_some_and(|server| server.is_feature_enabled("minecraft:minecart_improvements"))
            .then(NewMovement::default);
        let display_offset = kind.default_display_offset();
        Self {
            vehicle: VehicleEntity::new(entity),
            display_state: AtomicCell::new(None),
            display_offset: AtomicI32::new(display_offset),
            kind,
            flipped: AtomicBool::new(false),
            new_movement,
        }
    }

    /// Puts a cart that was just placed on its rail (`AbstractMinecart.createMinecart`); only
    /// the new movement does this before the first tick.
    pub fn adjust_to_placement(&self) {
        if let Some(movement) = &self.new_movement {
            self.adjust_to_rails(movement, true);
        }
    }

    /// With the new movement, a cart item does not place a cart into another one.
    pub fn placement_blocked(&self) -> bool {
        let entity = &self.vehicle.entity;
        self.new_movement.is_some()
            && entity
                .world
                .load()
                .get_entities_at_box(&entity.bounding_box.load())
                .iter()
                .any(|other| is_minecart(other.get_entity().entity_type))
    }

    #[must_use]
    pub const fn command_block(&self) -> Option<&CommandBlockMinecart> {
        match &self.kind {
            MinecartKind::CommandBlock(minecart) => Some(minecart),
            _ => None,
        }
    }

    const fn container(&self) -> Option<&Arc<MinecartInventory>> {
        match &self.kind {
            MinecartKind::Chest(minecart) => Some(minecart.inventory()),
            MinecartKind::Hopper(minecart) => Some(minecart.inventory()),
            _ => None,
        }
    }

    /// Vanilla `AbstractMinecart.getMaxSpeed` (of either behavior, with the furnace override).
    fn max_speed(&self) -> f64 {
        let in_water = self.vehicle.entity.is_in_water();
        let base = if self.new_movement.is_some() {
            let world = self.vehicle.entity.world.load();
            let blocks_per_second = world.level_info.load().game_rules.max_minecart_speed as f64;
            blocks_per_second * if in_water { 0.5 } else { 1.0 } / 20.0
        } else if in_water {
            0.2
        } else {
            0.4
        };
        if matches!(self.kind, MinecartKind::Furnace(_)) {
            base * if in_water { 0.75 } else { 0.5 }
        } else {
            base
        }
    }

    /// Vanilla `applyNaturalSlowdown` for each minecart kind.
    fn apply_natural_slowdown(&self, velocity: Vector3<f64>) -> Vector3<f64> {
        let entity = &self.vehicle.entity;
        match &self.kind {
            MinecartKind::Furnace(minecart) => {
                minecart.velocity(entity, velocity, self.slowdown_factor())
            }
            _ => self.container().map_or_else(
                || self.base_slowdown(velocity),
                |inventory| container::velocity(entity, inventory, velocity),
            ),
        }
    }

    /// Vanilla `MinecartBehavior.getSlowdownFactor`.
    fn slowdown_factor(&self) -> f64 {
        if self.vehicle.entity.has_passengers() {
            0.997
        } else if self.new_movement.is_some() {
            0.975
        } else {
            0.96
        }
    }

    /// Vanilla `AbstractMinecart.applyNaturalSlowdown`.
    fn base_slowdown(&self, velocity: Vector3<f64>) -> Vector3<f64> {
        let entity = &self.vehicle.entity;
        let factor = self.slowdown_factor();
        let slowed = velocity.multiply(factor, 0.0, factor);
        if entity.is_in_water() {
            slowed.multiply(0.95, 0.95, 0.95)
        } else {
            slowed
        }
    }

    /// Vanilla `AbstractMinecart.getCurrentBlockPosOrRailBelow`.
    fn current_block_pos_or_rail_below(&self) -> BlockPos {
        let pos = self.vehicle.entity.pos.load();
        let x = pos.x.floor() as i32;
        let mut y = pos.y.floor() as i32;
        let z = pos.z.floor() as i32;
        let world = self.vehicle.entity.world.load();
        let below = if self.new_movement.is_some() {
            (pos.y - 0.1 - 1.0e-5).floor() as i32
        } else {
            y - 1
        };
        if is_rail(world.get_block(&BlockPos::new(x, below, z))) {
            y = below;
        }
        BlockPos::new(x, y, z)
    }

    /// Vanilla `OldMinecartBehavior.getPos`: the point on the rail at (x, z), `None` off rails.
    fn rail_pos(&self, x: f64, y: f64, z: f64) -> Option<Vector3<f64>> {
        let world = self.vehicle.entity.world.load();
        let bx = x.floor() as i32;
        let mut by = y.floor() as i32;
        let bz = z.floor() as i32;
        if is_rail(world.get_block(&BlockPos::new(bx, by - 1, bz))) {
            by -= 1;
        }
        let (block, state_id) = world.get_block_and_state_id(&BlockPos::new(bx, by, bz));
        if !is_rail(block) {
            return None;
        }
        let (e0, e1) = get_exits(rail_shape(block, state_id));
        let x0 = f64::from(bx) + 0.5 + f64::from(e0[0]) * 0.5;
        let y0 = f64::from(by) + 0.0625 + f64::from(e0[1]) * 0.5;
        let z0 = f64::from(bz) + 0.5 + f64::from(e0[2]) * 0.5;
        let x1 = f64::from(bx) + 0.5 + f64::from(e1[0]) * 0.5;
        let y1 = f64::from(by) + 0.0625 + f64::from(e1[1]) * 0.5;
        let z1 = f64::from(bz) + 0.5 + f64::from(e1[2]) * 0.5;
        let dx = x1 - x0;
        let dy = (y1 - y0) * 2.0;
        let dz = z1 - z0;
        let t = if dx == 0.0 {
            z - f64::from(bz)
        } else if dz == 0.0 {
            x - f64::from(bx)
        } else {
            ((x - x0) * dx + (z - z0) * dz) * 2.0
        };
        let mut y = y0 + dy * t;
        if dy < 0.0 {
            y += 1.0;
        } else if dy > 0.0 {
            y += 0.5;
        }
        Some(Vector3::new(x0 + dx * t, y, z0 + dz * t))
    }

    /// Vanilla `AbstractMinecart.move`: the old movement applies block effects here, the new one
    /// after each step, and goes on after picking up a rider that was in the way.
    fn move_cart(&self, caller: &dyn EntityBase, motion: Vector3<f64>) {
        let entity = &self.vehicle.entity;
        if self.new_movement.is_some() {
            let target = entity.pos.load() + motion;
            entity.move_entity(caller, motion);
            if self.new_push_and_pickup_entities() {
                entity.move_entity(caller, target - entity.pos.load());
            }
            return;
        }
        let old_y = entity.pos.load().y;
        entity.move_entity(caller, motion);
        self.apply_effects_here(caller);
        entity.update_fall_distance_and_check_fall_damage(
            caller,
            entity.pos.load().y - old_y,
            entity.on_ground.load(Ordering::Relaxed),
        );
    }

    /// Vanilla `AbstractMinecart.applyEffectsFromBlocks` for the old movement: only the blocks
    /// the cart is in, not those it passed.
    fn apply_effects_here(&self, caller: &dyn EntityBase) {
        let entity = &self.vehicle.entity;
        entity.tick_block_collisions_from(caller, entity.pos.load(), true);
    }

    /// Vanilla `AbstractMinecart.applyGravity`.
    fn apply_cart_gravity(&self) {
        let entity = &self.vehicle.entity;
        if !entity.has_no_gravity() {
            let gravity = if entity.is_in_water() { 0.005 } else { 0.04 };
            let velocity = entity.velocity.load();
            entity
                .velocity
                .store(Vector3::new(velocity.x, velocity.y - gravity, velocity.z));
        }
    }

    /// The move intent of a riding player (`getLastClientMoveIntent`), `None` without one.
    fn rider_intent(&self) -> Option<Vector3<f64>> {
        let passengers = self
            .vehicle
            .entity
            .passengers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let player = passengers.first()?.get_player()?;
        Some(rider_move_intent(
            player.last_input.load(Ordering::Relaxed),
            player.get_entity().yaw.load(),
        ))
    }

    /// Vanilla `getRedstoneDirection` on a powered rail: away from a solid block at one end.
    fn redstone_direction(&self, rail: BlockPos, shape: RailShape) -> Option<Vector3<f64>> {
        let world = self.vehicle.entity.world.load();
        let conductor = |pos: BlockPos| world.get_block_state(&pos).is_solid_block();
        match shape {
            RailShape::EastWest if conductor(rail.west()) => Some(Vector3::new(1.0, 0.0, 0.0)),
            RailShape::EastWest if conductor(rail.east()) => Some(Vector3::new(-1.0, 0.0, 0.0)),
            RailShape::NorthSouth if conductor(rail.north()) => Some(Vector3::new(0.0, 0.0, 1.0)),
            RailShape::NorthSouth if conductor(rail.south()) => Some(Vector3::new(0.0, 0.0, -1.0)),
            _ => None,
        }
    }

    /// Vanilla `OldMinecartBehavior.tick` on the server.
    fn behavior_tick(&self, caller: &dyn EntityBase, old_yaw: f32) {
        let entity = &self.vehicle.entity;
        let world = entity.world.load();
        self.apply_cart_gravity();
        let rail_pos = self.current_block_pos_or_rail_below();
        let (block, state_id) = world.get_block_and_state_id(&rail_pos);
        if is_rail(block) {
            self.move_along_track(caller, rail_pos, block, state_id);
            if block == &Block::ACTIVATOR_RAIL {
                self.activate_minecart(PoweredRailLikeProperties::from_state_id(state_id).powered);
            }
        } else {
            self.come_off_track(caller);
        }
        if entity.is_removed() {
            return;
        }
        self.apply_effects_here(caller);
        if entity.is_removed() {
            return;
        }

        entity.pitch.store(0.0);
        let last = entity.last_pos.load();
        let pos = entity.pos.load();
        let dx = last.x - pos.x;
        let dz = last.z - pos.z;
        let mut yaw = entity.yaw.load();
        if dx * dx + dz * dz > 0.001 {
            yaw = (dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32;
            if self.flipped.load(Ordering::Relaxed) {
                yaw += 180.0;
            }
        }
        let turned = f64::from(pumpkin_util::math::wrap_degrees(yaw - old_yaw));
        if !(-170.0..170.0).contains(&turned) {
            yaw += 180.0;
            self.flipped.fetch_xor(true, Ordering::Relaxed);
        }
        entity.yaw.store(yaw % 360.0);

        self.push_and_pickup_entities();
    }

    /// Vanilla `AbstractMinecart.comeOffTrack`.
    fn come_off_track(&self, caller: &dyn EntityBase) {
        let entity = &self.vehicle.entity;
        let max = self.max_speed();
        let velocity = entity.velocity.load();
        let mut velocity = Vector3::new(
            velocity.x.clamp(-max, max),
            velocity.y,
            velocity.z.clamp(-max, max),
        );
        if entity.on_ground.load(Ordering::Relaxed) {
            velocity = velocity.multiply(0.5, 0.5, 0.5);
        }
        entity.velocity.store(velocity);
        self.move_cart(caller, velocity);
        if !entity.on_ground.load(Ordering::Relaxed) {
            let air_drag = f64::from(0.95f32);
            entity.velocity.store(
                entity
                    .velocity
                    .load()
                    .multiply(air_drag, air_drag, air_drag),
            );
        }
    }

    /// Vanilla `OldMinecartBehavior.moveAlongTrack`.
    #[allow(clippy::too_many_lines)]
    fn move_along_track(
        &self,
        caller: &dyn EntityBase,
        rail: BlockPos,
        block: &'static Block,
        state_id: BlockStateId,
    ) {
        let entity = &self.vehicle.entity;
        let pos = entity.pos.load();
        let (mut x, mut z) = (pos.x, pos.z);
        let old_rail_pos = self.rail_pos(pos.x, pos.y, pos.z);
        let mut y = f64::from(rail.0.y);
        let powered = block == &Block::POWERED_RAIL
            && PoweredRailLikeProperties::from_state_id(state_id).powered;
        let mut slow_down = block == &Block::POWERED_RAIL && !powered;
        let mut slope = 0.0078125;
        if entity.is_in_water() {
            slope *= 0.2;
        }
        let shape = rail_shape(block, state_id);
        let mut velocity = entity.velocity.load();
        match shape {
            RailShape::AscendingEast => {
                velocity.x -= slope;
                y += 1.0;
            }
            RailShape::AscendingWest => {
                velocity.x += slope;
                y += 1.0;
            }
            RailShape::AscendingNorth => {
                velocity.z += slope;
                y += 1.0;
            }
            RailShape::AscendingSouth => {
                velocity.z -= slope;
                y += 1.0;
            }
            _ => {}
        }
        let (e0, e1) = get_exits(shape);
        let mut dx = f64::from(e1[0] - e0[0]);
        let mut dz = f64::from(e1[2] - e0[2]);
        let length = dx.hypot(dz);
        if velocity.x * dx + velocity.z * dz < 0.0 {
            dx = -dx;
            dz = -dz;
        }
        let speed = 2.0f64.min(velocity.horizontal_length());
        velocity = Vector3::new(speed * dx / length, velocity.y, speed * dz / length);

        // A riding player only nudges a nearly stopped cart.
        if let Some(intent) = self.rider_intent()
            && intent.length_squared() > 0.0
            && velocity.horizontal_length_squared() < 0.01
        {
            velocity.x += intent.x * 0.001;
            velocity.z += intent.z * 0.001;
            slow_down = false;
        }
        if slow_down {
            if velocity.horizontal_length() < 0.03 {
                velocity = Vector3::new(0.0, 0.0, 0.0);
            } else {
                velocity = velocity.multiply(0.5, 0.0, 0.5);
            }
        }

        let x0 = f64::from(rail.0.x) + 0.5 + f64::from(e0[0]) * 0.5;
        let z0 = f64::from(rail.0.z) + 0.5 + f64::from(e0[2]) * 0.5;
        let x1 = f64::from(rail.0.x) + 0.5 + f64::from(e1[0]) * 0.5;
        let z1 = f64::from(rail.0.z) + 0.5 + f64::from(e1[2]) * 0.5;
        let dx = x1 - x0;
        let dz = z1 - z0;
        let t = if dx == 0.0 {
            z - f64::from(rail.0.z)
        } else if dz == 0.0 {
            x - f64::from(rail.0.x)
        } else {
            ((x - x0) * dx + (z - z0) * dz) * 2.0
        };
        x = x0 + dx * t;
        z = z0 + dz * t;
        entity.set_pos(Vector3::new(x, y, z));
        entity.velocity.store(velocity);

        let scale = if entity.has_passengers() { 0.75 } else { 1.0 };
        let max = self.max_speed();
        self.move_cart(
            caller,
            Vector3::new(
                (scale * velocity.x).clamp(-max, max),
                0.0,
                (scale * velocity.z).clamp(-max, max),
            ),
        );
        if entity.is_removed() {
            return;
        }

        // Stepping off the low end of a slope drops the cart onto the next block.
        let moved = entity.pos.load();
        let column_x = moved.x.floor() as i32 - rail.0.x;
        let column_z = moved.z.floor() as i32 - rail.0.z;
        if e0[1] != 0 && column_x == e0[0] && column_z == e0[2] {
            entity.set_pos(Vector3::new(moved.x, moved.y + f64::from(e0[1]), moved.z));
        } else if e1[1] != 0 && column_x == e1[0] && column_z == e1[2] {
            entity.set_pos(Vector3::new(moved.x, moved.y + f64::from(e1[1]), moved.z));
        }

        let mut velocity = self.apply_natural_slowdown(entity.velocity.load());
        let moved = entity.pos.load();
        if let Some(new_rail_pos) = self.rail_pos(moved.x, moved.y, moved.z)
            && let Some(old_rail_pos) = old_rail_pos
        {
            let energy = (old_rail_pos.y - new_rail_pos.y) * 0.05;
            let horizontal = velocity.horizontal_length();
            if horizontal > 0.0 {
                let factor = (horizontal + energy) / horizontal;
                velocity = velocity.multiply(factor, 1.0, factor);
            }
            entity.set_pos(Vector3::new(moved.x, new_rail_pos.y, moved.z));
        }

        let moved = entity.pos.load();
        let block_x = moved.x.floor() as i32;
        let block_z = moved.z.floor() as i32;
        if block_x != rail.0.x || block_z != rail.0.z {
            let horizontal = velocity.horizontal_length();
            velocity = Vector3::new(
                horizontal * f64::from(block_x - rail.0.x),
                velocity.y,
                horizontal * f64::from(block_z - rail.0.z),
            );
        }

        if powered {
            let horizontal = velocity.horizontal_length();
            if horizontal > 0.01 {
                velocity.x += velocity.x / horizontal * 0.06;
                velocity.z += velocity.z / horizontal * 0.06;
            } else {
                // A stopped cart is kicked away from a solid block at one end.
                if let Some(direction) = self.redstone_direction(rail, shape) {
                    if direction.x == 0.0 {
                        velocity.z = direction.z * 0.02;
                    } else {
                        velocity.x = direction.x * 0.02;
                    }
                }
            }
        }
        entity.velocity.store(velocity);
    }

    /// Vanilla `activateMinecart` for each kind, run on an activator rail.
    fn activate_minecart(&self, powered: bool) {
        let entity = &self.vehicle.entity;
        match &self.kind {
            MinecartKind::Hopper(minecart) => minecart.set_enabled(!powered),
            MinecartKind::CommandBlock(minecart) if powered => minecart.activate(entity),
            MinecartKind::Tnt(minecart) if powered => minecart.prime(entity, None),
            MinecartKind::Rideable(_) if powered => {
                let passenger_ids: Vec<i32> = entity
                    .passengers
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .iter()
                    .map(|passenger| passenger.get_entity().entity_id)
                    .collect();
                for passenger_id in passenger_ids {
                    entity.remove_passenger_sync(passenger_id);
                }
                if self.vehicle.get_hurt_time() == 0 {
                    self.vehicle.set_hurt_dir(-self.vehicle.get_hurt_dir());
                    self.vehicle.set_hurt_time(10);
                    self.vehicle.set_damage(50.0);
                    self.vehicle
                        .entity
                        .velocity_dirty
                        .store(true, Ordering::SeqCst);
                    self.vehicle.send_wobble_metadata();
                }
            }
            _ => {}
        }
    }

    /// Everything this cart can push in `area` (`EntitySelector.pushableBy`).
    fn pushable_entities(&self, area: &BoundingBox) -> Vec<Arc<dyn EntityBase>> {
        let entity = &self.vehicle.entity;
        let team = self.get_team();
        let mut others = entity.world.load().get_all_at_box(area);
        others.retain(|other| {
            other.get_entity().entity_id != entity.entity_id
                && crate::entity::is_pushable_by(team.as_ref(), other.as_ref())
        });
        others
    }

    /// Vanilla `OldMinecartBehavior.pushAndPickupEntities`.
    fn push_and_pickup_entities(&self) {
        let entity = &self.vehicle.entity;
        let world = entity.world.load();
        let area = entity.bounding_box.load().expand(0.2, 0.0, 0.2);
        if matches!(self.kind, MinecartKind::Rideable(_))
            && entity.velocity.load().horizontal_length_squared() >= 0.01
        {
            for other in self.pushable_entities(&area) {
                let other_type = other.get_entity().entity_type;
                if other.get_player().is_some()
                    || other_type == &EntityType::IRON_GOLEM
                    || is_minecart(other_type)
                    || entity.has_passengers()
                    || other.is_passenger()
                {
                    other.push(self);
                } else if let Some(me) = world.get_entity_by_id(entity.entity_id) {
                    // `Entity.canAddPassenger`: only an empty cart takes a rider.
                    let can_add = !entity.has_passengers();
                    crate::entity::start_riding(&other, &me, can_add);
                }
            }
        } else {
            for other in world.get_entities_at_box(&area) {
                if other.get_entity().entity_id != entity.entity_id
                    && !self.has_passenger(other.as_ref())
                    && other.is_pushable()
                    && is_minecart(other.get_entity().entity_type)
                {
                    other.push(self);
                }
            }
        }
    }
}

const LOWERED_PASSENGER_ATTACHMENT: Vector3<f64> = Vector3::new(0.0, 0.0, 0.0);

impl EntityBase for MinecartEntity {
    /// Vanilla `MinecartTNT.causeFallDamage`: a fall of 3 or more sets it off.
    fn cause_non_living_fall_damage(
        &self,
        caller: &dyn EntityBase,
        fall_distance: f32,
        damage_modifier: f32,
        damage_type: pumpkin_data::damage::DamageType,
    ) -> bool {
        if let MinecartKind::Tnt(minecart) = &self.kind
            && f64::from(fall_distance) >= 3.0
        {
            let power = f64::from(fall_distance) / 10.0;
            minecart.explode(caller, power * power, minecart.ignition_source());
        }
        if self
            .vehicle
            .entity
            .entity_type
            .has_tag(&pumpkin_data::tag::EntityType::MINECRAFT_FALL_DAMAGE_IMMUNE)
        {
            return false;
        }
        crate::entity::propagate_fall_to_passengers(
            &self.vehicle.entity,
            fall_distance,
            damage_modifier,
            damage_type,
        );
        false
    }

    fn passenger_attachment_point(
        &self,
        passenger: &dyn EntityBase,
        _index: usize,
    ) -> Option<Vector3<f64>> {
        let passenger_type = passenger.get_entity().entity_type;
        (passenger_type == &EntityType::VILLAGER || passenger_type == &EntityType::WANDERING_TRADER)
            .then_some(LOWERED_PASSENGER_ATTACHMENT)
    }

    fn custom_dismount_location(&self, passenger: &dyn EntityBase) -> Option<Vector3<f64>> {
        Some(crate::entity::dismount_helper::minecart_dismount_location(
            &self.vehicle.entity,
            self.flipped.load(Ordering::Relaxed),
            passenger,
        ))
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        if let Some(state) = self.display_state.load() {
            nbt.put_compound(
                "DisplayState",
                pumpkin_world::block::BlockStateCodec::state_to_nbt(state),
            );
        }
        let display_offset = self.display_offset.load(Ordering::Relaxed);
        if display_offset != self.kind.default_display_offset() {
            nbt.put_int("DisplayOffset", display_offset);
        }
        nbt.put_bool("FlippedRotation", self.flipped.load(Ordering::Relaxed));
        nbt.put_bool(
            "HasTicked",
            self.vehicle.entity.first_tick.load(Ordering::Relaxed),
        );
        match &self.kind {
            MinecartKind::Chest(minecart) => minecart.write_nbt(nbt),
            MinecartKind::CommandBlock(minecart) => minecart.write_nbt(nbt),
            MinecartKind::Furnace(minecart) => minecart.write_nbt(nbt),
            MinecartKind::Hopper(minecart) => minecart.write_nbt(nbt),
            MinecartKind::Spawner(minecart) => minecart.write_nbt(nbt),
            MinecartKind::Tnt(minecart) => minecart.write_nbt(nbt),
            MinecartKind::Rideable(_) | MinecartKind::Other => {}
        }
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        self.display_state.store(
            nbt.get_compound("DisplayState")
                .and_then(pumpkin_world::block::BlockStateCodec::state_from_nbt),
        );
        self.display_offset.store(
            nbt.get_int("DisplayOffset")
                .unwrap_or_else(|| self.kind.default_display_offset()),
            Ordering::Relaxed,
        );
        self.send_display_metadata();
        self.flipped.store(
            nbt.get_bool("FlippedRotation").unwrap_or(false),
            Ordering::Relaxed,
        );
        self.vehicle.entity.first_tick.store(
            nbt.get_bool("HasTicked").unwrap_or(false),
            Ordering::Relaxed,
        );
        match &self.kind {
            MinecartKind::Chest(minecart) => minecart.read_nbt(nbt),
            MinecartKind::CommandBlock(minecart) => minecart.read_nbt(&self.vehicle.entity, nbt),
            MinecartKind::Furnace(minecart) => minecart.read_nbt(nbt),
            MinecartKind::Hopper(minecart) => minecart.read_nbt(nbt),
            MinecartKind::Spawner(minecart) => minecart.read_nbt(nbt),
            MinecartKind::Tnt(minecart) => minecart.read_nbt(nbt),
            MinecartKind::Rideable(_) | MinecartKind::Other => {}
        }
    }

    /// Vanilla `AbstractMinecart.tick`.
    fn tick(&self, caller: &dyn EntityBase, _server: &Server) {
        let entity = &self.vehicle.entity;
        entity.update_last_pos();
        let old_yaw = entity.yaw.load();
        // Hurt time / damage decay.
        self.vehicle.tick();
        if let MinecartKind::CommandBlock(minecart) = &self.kind {
            minecart.step_tick();
        }
        // `checkBelowWorld`, `handlePortal`.
        entity.check_out_of_world(caller);
        if entity.is_removed() {
            return;
        }
        entity.tick_portal(caller);
        if entity.is_removed() {
            return;
        }

        if let Some(movement) = &self.new_movement {
            self.new_behavior_tick(movement, caller);
        } else {
            self.behavior_tick(caller, old_yaw);
        }
        if entity.is_removed() {
            return;
        }

        // `updateFluidInteraction`, then the minecart's own lava handling.
        entity.update_fluid_interaction(caller);
        if entity.touching_lava.load(Ordering::SeqCst) && !entity.is_fire_immune() {
            if let Some(seconds) =
                crate::entity::combust_by_block(entity, 15.0, entity.block_pos.load())
            {
                self.set_on_fire_for_cause(
                    seconds,
                    crate::plugin::api::events::entity::entity_combust::CombustCause::Lava,
                );
            }
            if self.damage(self, 4.0, DamageType::LAVA) && !entity.is_silent() {
                entity.world.load().play_sound_fine(
                    Sound::EntityGenericBurn,
                    SoundCategory::Neutral,
                    &entity.pos.load(),
                    0.4,
                    2.0 + rand::random::<f32>() * 0.4,
                );
            }
            if entity.is_removed() {
                return;
            }
        }
        if entity.touching_lava.load(Ordering::SeqCst) {
            entity
                .fall_distance
                .store(entity.fall_distance.load() * 0.5);
        }
        entity.first_tick.store(false, Ordering::Relaxed);

        match &self.kind {
            MinecartKind::Furnace(minecart) => minecart.tick(entity),
            MinecartKind::Hopper(minecart) => minecart.tick(entity),
            MinecartKind::Spawner(minecart) => minecart.tick(entity),
            MinecartKind::Tnt(minecart) => {
                if minecart.tick(self) {
                    return;
                }
                // `MinecartTNT.tick`: running into a wall fast enough sets it off.
                let speed_squared = entity.velocity.load().horizontal_length_squared();
                if entity.horizontal_collision.load(Ordering::Relaxed)
                    && speed_squared >= f64::from(0.01f32)
                {
                    minecart.explode(self, speed_squared, minecart.ignition_source());
                }
            }
            _ => {}
        }
    }

    fn get_entity(&self) -> &Entity {
        &self.vehicle.entity
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn drop_contents_on_removal(&self) {
        if let Some(container) = self.container() {
            container.drop_contents(&self.vehicle.entity);
        }
    }

    fn has_container_inventory(&self) -> bool {
        self.container().is_some()
    }

    fn get_container_inventory(&self) -> Option<Arc<dyn Inventory>> {
        let container = self.container()?;
        if container.has_loot_table() {
            let world = self.vehicle.entity.world.load();
            container.unpack_loot(&crate::world::loot::LootContextParameters {
                world: Some(&world),
                position: Some(self.vehicle.entity.pos.load()),
                ..Default::default()
            });
        }
        Some(container.clone() as Arc<dyn Inventory>)
    }

    fn is_pushable(&self) -> bool {
        true
    }

    fn collides_with_pushables(&self) -> bool {
        true
    }

    fn ignored_block_collisions(&self) -> [Option<BlockPos>; 2] {
        if self.new_movement.is_some() {
            self.ignored_rail_supports()
        } else {
            [None; 2]
        }
    }

    fn take_minecart_steps(&self) -> Option<Vec<MinecartStep>> {
        self.new_movement.as_ref().map(NewMovement::take_steps)
    }

    #[allow(clippy::too_many_lines)]
    fn push(&self, entity: &dyn EntityBase) {
        let self_entity = self.get_entity();
        let other_entity = entity.get_entity();

        if self_entity.no_physics.load(Ordering::Relaxed)
            || other_entity.no_physics.load(Ordering::Relaxed)
        {
            return;
        }

        {
            let passengers = self_entity
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if passengers
                .iter()
                .any(|p| p.get_entity().entity_id == other_entity.entity_id)
            {
                return;
            }
        }
        {
            let passengers = other_entity
                .passengers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if passengers
                .iter()
                .any(|p| p.get_entity().entity_id == self_entity.entity_id)
            {
                return;
            }
        }

        let mut xa = other_entity.pos.load().x - self_entity.pos.load().x;
        let mut za = other_entity.pos.load().z - self_entity.pos.load().z;
        let mut dd = xa * xa + za * za;
        if dd >= 1.0E-4 {
            dd = dd.sqrt();
            xa /= dd;
            za /= dd;
            let mut pow = 1.0 / dd;
            if pow > 1.0 {
                pow = 1.0;
            }
            xa *= pow;
            za *= pow;
            xa *= 0.1;
            za *= 0.1;
            xa *= 0.5;
            za *= 0.5;

            let is_other_minecart = other_entity.entity_type.id == EntityType::MINECART.id
                || other_entity.entity_type.id == EntityType::CHEST_MINECART.id
                || other_entity.entity_type.id == EntityType::COMMAND_BLOCK_MINECART.id
                || other_entity.entity_type.id == EntityType::FURNACE_MINECART.id
                || other_entity.entity_type.id == EntityType::HOPPER_MINECART.id
                || other_entity.entity_type.id == EntityType::SPAWNER_MINECART.id
                || other_entity.entity_type.id == EntityType::TNT_MINECART.id;

            if is_other_minecart {
                // The old movement only pushes carts in front or behind.
                let offset = other_entity.pos.load() - self_entity.pos.load();
                let dir = Vector3::new(offset.x, 0.0, offset.z).normalize();
                let facing = Vector3::new(
                    f64::from(self_entity.yaw.load().to_radians().cos()),
                    0.0,
                    f64::from(self_entity.yaw.load().to_radians().sin()),
                )
                .normalize();

                let dot = dir.dot(&facing).abs();
                if self.new_movement.is_some() || dot >= f64::from(0.8f32) {
                    let vel = self_entity.velocity.load();
                    let ovel = other_entity.velocity.load();

                    let is_self_furnace =
                        self_entity.entity_type.id == EntityType::FURNACE_MINECART.id;
                    let is_other_furnace =
                        other_entity.entity_type.id == EntityType::FURNACE_MINECART.id;

                    if is_other_furnace && !is_self_furnace {
                        self_entity.velocity.store(vel.multiply(0.2, 1.0, 0.2));
                        let mut new_self_vel = self_entity.velocity.load();
                        new_self_vel.x += ovel.x - xa;
                        new_self_vel.z += ovel.z - za;
                        self_entity.velocity.store(new_self_vel);

                        other_entity.velocity.store(ovel.multiply(0.95, 1.0, 0.95));
                    } else if !is_other_furnace && is_self_furnace {
                        other_entity.velocity.store(ovel.multiply(0.2, 1.0, 0.2));
                        let mut new_other_vel = other_entity.velocity.load();
                        new_other_vel.x += vel.x + xa;
                        new_other_vel.z += vel.z + za;
                        other_entity.velocity.store(new_other_vel);

                        self_entity.velocity.store(vel.multiply(0.95, 1.0, 0.95));
                    } else {
                        #[allow(clippy::manual_midpoint)]
                        let xdd = (ovel.x + vel.x) / 2.0;
                        #[allow(clippy::manual_midpoint)]
                        let zdd = (ovel.z + vel.z) / 2.0;

                        self_entity.velocity.store(vel.multiply(0.2, 1.0, 0.2));
                        let mut new_self_vel = self_entity.velocity.load();
                        new_self_vel.x += xdd - xa;
                        new_self_vel.z += zdd - za;
                        self_entity.velocity.store(new_self_vel);

                        other_entity.velocity.store(ovel.multiply(0.2, 1.0, 0.2));
                        let mut new_other_vel = other_entity.velocity.load();
                        new_other_vel.x += xdd + xa;
                        new_other_vel.z += zdd + za;
                        other_entity.velocity.store(new_other_vel);
                    }
                }
            } else {
                // Vanilla `AbstractMinecart.push`
                self_entity.push_by(Vector3::new(-xa, 0.0, -za));
                other_entity.push_by(Vector3::new(xa / 4.0, 0.0, za / 4.0));
            }
        }
    }

    fn init_data_tracker(&self) {
        self.vehicle.send_wobble_metadata();
        if self.display_state.load().is_some()
            || self.display_offset.load(Ordering::Relaxed) != self.kind.default_display_offset()
        {
            self.send_display_metadata();
        }
        match &self.kind {
            MinecartKind::CommandBlock(minecart) => {
                minecart.init_data_tracker(&self.vehicle.entity);
            }
            MinecartKind::Furnace(minecart) => {
                minecart.init_data_tracker(&self.vehicle.entity);
            }
            _ => {}
        }
    }

    fn can_hit(&self) -> bool {
        self.vehicle.entity.is_alive()
    }

    fn damage_with_context(
        &self,
        caller: &dyn EntityBase,
        amount: f32,
        damage_type: DamageType,
        _position: Option<Vector3<f64>>,
        source: Option<&dyn EntityBase>,
        cause: Option<&dyn EntityBase>,
    ) -> bool {
        let cause = cause.or(source);
        let velocity = self.vehicle.entity.velocity.load();
        let world = self.vehicle.entity.world.load();
        let cause_entity =
            || cause.and_then(|cause| world.get_entity_by_id(cause.get_entity().entity_id));
        // Vanilla `MinecartTNT.damageSourceIgnitesTnt`.
        let ignites = matches!(self.kind, MinecartKind::Tnt(_))
            && match source.map(EntityBase::get_entity) {
                Some(direct) if crate::entity::projectile::is_projectile(direct.entity_type) => {
                    direct.is_on_fire()
                }
                _ => {
                    damage_type.has_tag(&tag::DamageType::MINECRAFT_IS_FIRE)
                        || damage_type.has_tag(&tag::DamageType::MINECRAFT_IS_EXPLOSION)
                }
            };
        if let MinecartKind::Tnt(minecart) = &self.kind
            && let Some(projectile) = source
            && is_abstract_arrow(projectile.get_entity().entity_type)
            && projectile.get_entity().is_on_fire()
        {
            minecart.explode(
                self,
                projectile.get_entity().velocity.load().length_squared(),
                cause_entity(),
            );
        }
        self.vehicle
            .hurt(amount, &damage_type, cause, ignites, &|| {
                if let MinecartKind::Tnt(minecart) = &self.kind
                    && (ignites || velocity.horizontal_length_squared() >= f64::from(0.01f32))
                {
                    if !minecart.is_primed() {
                        minecart.prime(&self.vehicle.entity, cause_entity());
                        minecart.set_fuse(
                            rand::rng().random_range(0..20) + rand::rng().random_range(0..20),
                        );
                    }
                    return;
                }
                self.vehicle.destroy(caller, cause);
                if self.container().is_some() {
                    self.vehicle.anger_piglins(source);
                }
            })
    }

    fn interact(&self, player: &Arc<Player>, item_stack: &mut ItemStack) -> bool {
        match &self.kind {
            MinecartKind::Chest(minecart) => {
                minecart.interact(&self.vehicle.entity, player);
                true
            }
            MinecartKind::CommandBlock(_) => CommandBlockMinecart::interact(player),
            MinecartKind::Furnace(minecart) => {
                minecart.interact(&self.vehicle.entity, player, item_stack)
            }
            MinecartKind::Hopper(minecart) => {
                minecart.interact(&self.vehicle.entity, player);
                true
            }
            MinecartKind::Rideable(_) => RideableMinecart::interact(&self.vehicle.entity, player),
            MinecartKind::Spawner(_) | MinecartKind::Tnt(_) | MinecartKind::Other => false,
        }
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::ai::test_support::world;
    use pumpkin_util::text::TextComponent;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[tokio::test]
    async fn command_block_minecart_nbt_and_activation_cooldown() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let cart = MinecartEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::COMMAND_BLOCK_MINECART,
        ));

        let mut nbt = NbtCompound::new();
        nbt.put_string("Command", "Searge".to_string());
        nbt.put_bool("TrackOutput", true);
        nbt.put_long("LastExecution", 12);
        cart.read_nbt_non_mut(&nbt);

        let Some(cb) = cart.command_block() else {
            return Err("expected CommandBlockMinecart".into());
        };
        assert_eq!(cb.get_command(), "Searge");
        assert_eq!(cb.get_success_count(), 0);

        // Fewer than 4 ticks elapsed since `last_activated` (0): must not activate.
        for _ in 0..3 {
            cb.step_tick();
            cb.activate(&cart.vehicle.entity);
        }
        assert_eq!(cb.get_success_count(), 0);

        // Tick 4 reaches ACTIVATION_DELAY (4) and triggers the command.
        cb.step_tick();
        cb.activate(&cart.vehicle.entity);
        assert_eq!(cb.get_success_count(), 1);
        assert_eq!(
            cb.get_last_output_or_empty(),
            TextComponent::text("#itzlipofutzli")
        );

        let mut saved = NbtCompound::new();
        cart.write_nbt(&mut saved);
        assert_eq!(saved.get_string("Command"), Some("Searge"));
        assert_eq!(saved.get_int("SuccessCount"), Some(1));
        assert_eq!(saved.get_bool("TrackOutput"), Some(true));
        assert!(saved.get("LastOutput").is_some());

        // Setting TrackOutput=false clears LastOutput on load and omits it on save.
        let mut no_track = saved.clone();
        no_track.put_bool("TrackOutput", false);
        cart.read_nbt_non_mut(&no_track);
        let mut saved_no_track = NbtCompound::new();
        cart.write_nbt(&mut saved_no_track);
        assert!(saved_no_track.get("LastOutput").is_none());

        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn spawner_minecart_nbt_roundtrip() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let cart = MinecartEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::SPAWNER_MINECART,
        ));

        let mut spawn_entity = NbtCompound::new();
        spawn_entity.put_string("id", "minecraft:pig".to_string());
        let mut spawn_data = NbtCompound::new();
        spawn_data.put_compound("entity", spawn_entity);

        let mut nbt = NbtCompound::new();
        nbt.put_short("Delay", 45);
        nbt.put_short("MinSpawnDelay", 100);
        nbt.put_short("MaxSpawnDelay", 300);
        nbt.put_short("SpawnCount", 2);
        nbt.put_short("SpawnRange", 3);
        nbt.put_short("MaxNearbyEntities", 5);
        nbt.put_short("RequiredPlayerRange", 12);
        nbt.put_compound("SpawnData", spawn_data);

        cart.read_nbt_non_mut(&nbt);

        let mut saved = NbtCompound::new();
        cart.write_nbt(&mut saved);
        assert_eq!(saved.get_short("Delay"), Some(45));
        assert_eq!(saved.get_short("MinSpawnDelay"), Some(100));
        assert_eq!(saved.get_short("MaxSpawnDelay"), Some(300));
        assert_eq!(saved.get_short("SpawnCount"), Some(2));
        assert_eq!(saved.get_short("SpawnRange"), Some(3));
        assert_eq!(saved.get_short("MaxNearbyEntities"), Some(5));
        assert_eq!(saved.get_short("RequiredPlayerRange"), Some(12));
        assert_eq!(
            saved
                .get_compound("SpawnData")
                .and_then(|d| d.get_compound("entity"))
                .and_then(|e| e.get_string("id")),
            Some("minecraft:pig")
        );

        world.level.shutdown().await;
        Ok(())
    }

    /// A flat east-west track through chunk (0, 0) at y 40, and a cart at its west end.
    fn cart_on_track(world: &Arc<crate::world::World>, experiment: bool) -> MinecartEntity {
        let chunk = pumpkin_world::chunk::ChunkData::empty_sync(0, 0);
        let mut rail = RailLikeProperties::default(&Block::RAIL);
        rail.shape = RailShape::EastWest;
        for x in 0..16 {
            chunk.set_block_absolute_y(x, 39, 8, Block::STONE.default_state.id);
            chunk.set_block_absolute_y(x, 40, 8, rail.to_state_id(&Block::RAIL));
        }
        world
            .level
            .loaded_chunks
            .insert(pumpkin_util::math::vector2::Vector2::new(0, 0), chunk);
        let mut cart = MinecartEntity::new(Entity::new(
            world.clone(),
            Vector3::new(1.5, 40.0625, 8.5),
            &EntityType::CHEST_MINECART,
        ));
        cart.new_movement = experiment.then(NewMovement::default);
        cart.vehicle
            .entity
            .velocity
            .store(Vector3::new(3.0, 0.0, 0.0));
        cart
    }

    fn set_speed_rule(world: &crate::world::World, speed: i64) {
        let mut info = pumpkin_world::world_info::LevelData::clone(&world.level_info.load());
        info.game_rules.max_minecart_speed = speed;
        world.level_info.store(Arc::new(info));
    }

    #[tokio::test]
    async fn the_speed_rule_only_limits_the_new_movement() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        set_speed_rule(&world, 40);
        assert_eq!(cart_on_track(&world, false).max_speed(), 0.4);
        assert_eq!(cart_on_track(&world, true).max_speed(), 2.0);
        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn new_movement_covers_several_rails_in_a_tick() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        for (rule, distance) in [(8, 0.4), (40, 2.0), (100, 2.9)] {
            set_speed_rule(&world, rule);
            let cart = cart_on_track(&world, true);
            cart.adjust_to_placement();
            let movement = cart.new_movement.as_ref().ok_or("no new movement")?;
            assert_eq!(movement.take_steps().len(), 1);
            cart.new_behavior_tick(movement, &cart);

            let pos = cart.vehicle.entity.pos.load();
            let moved = pos.x - 1.5;
            // Above the rule's limit only friction slows the cart.
            if rule == 100 {
                assert!((distance..3.0).contains(&moved), "moved {moved}");
            } else {
                assert!((moved - distance).abs() < 1.0e-3, "moved {moved}");
            }
            assert!((pos.y - 40.1).abs() < 1.0e-9, "at {}", pos.y);
            assert_eq!(pos.z, 8.5);
            // One step for each block it went through.
            let steps = movement.take_steps();
            assert!(steps.len() >= distance as usize, "{} steps", steps.len());
            assert_eq!(steps.last().map(|step| step.position), Some(pos));
        }
        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn new_movement_climbs_slopes_and_turns_corners() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        set_speed_rule(&world, 20);
        let cart = cart_on_track(&world, true);
        {
            let chunk = world
                .level
                .loaded_chunks
                .get(&pumpkin_util::math::vector2::Vector2::new(0, 0))
                .ok_or("no chunk")?;
            let rail = |shape| {
                let mut rail = RailLikeProperties::default(&Block::RAIL);
                rail.shape = shape;
                rail.to_state_id(&Block::RAIL)
            };
            // Up at x 4, then on one block higher and north at x 7.
            chunk.set_block_absolute_y(4, 40, 8, rail(RailShape::AscendingEast));
            for x in 5..16 {
                chunk.set_block_absolute_y(x, 40, 8, Block::STONE.default_state.id);
            }
            chunk.set_block_absolute_y(5, 41, 8, rail(RailShape::EastWest));
            chunk.set_block_absolute_y(6, 41, 8, rail(RailShape::EastWest));
            chunk.set_block_absolute_y(7, 41, 8, rail(RailShape::NorthWest));
            for z in 0..8 {
                chunk.set_block_absolute_y(7, 40, z, Block::STONE.default_state.id);
                chunk.set_block_absolute_y(7, 41, z, rail(RailShape::NorthSouth));
            }
        }
        cart.adjust_to_placement();
        let movement = cart.new_movement.as_ref().ok_or("no new movement")?;
        for _ in 0..9 {
            cart.vehicle.entity.update_last_pos();
            cart.new_behavior_tick(movement, &cart);
            cart.vehicle
                .entity
                .first_tick
                .store(false, Ordering::Relaxed);
        }
        let pos = cart.vehicle.entity.pos.load();
        assert!((pos.x - 7.5).abs() < 1.0e-3, "at {pos:?}");
        assert!((pos.y - 41.1).abs() < 1.0e-3, "at {pos:?}");
        assert!(pos.z < 7.0, "at {pos:?}");
        assert!(cart.vehicle.entity.velocity.load().z < -0.5);
        world.level.shutdown().await;
        Ok(())
    }
}
