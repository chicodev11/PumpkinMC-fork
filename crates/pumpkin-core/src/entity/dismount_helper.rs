use pumpkin_data::block_properties::{CampfireLikeProperties, TrapdoorProperties};
use pumpkin_data::entity::{EntityPose, EntityType};
use pumpkin_data::tag::{Block as BlockTag, Taggable};
use pumpkin_data::{Block, BlockState};
use pumpkin_util::math::boundingbox::{BoundingBox, EntityDimensions};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::{Entity, EntityBase};
use crate::world::World;

pub fn find_safe_dismount_location(
    entity_type: &'static EntityType,
    world: &World,
    pos: &BlockPos,
    check_dangerous: bool,
) -> Option<Vector3<f64>> {
    if check_dangerous && is_block_dangerous(entity_type, world.get_block_state(pos)) {
        return None;
    }

    let floor_height = block_floor_height(world, pos);
    if !is_block_floor_valid(floor_height) {
        return None;
    }

    if check_dangerous
        && floor_height <= 0.0
        && is_block_dangerous(entity_type, world.get_block_state(&pos.down()))
    {
        return None;
    }

    let position = Vector3::new(
        f64::from(pos.0.x) + 0.5,
        f64::from(pos.0.y) + floor_height,
        f64::from(pos.0.z) + 0.5,
    );
    let dimensions = EntityDimensions::new(
        entity_type.dimension[0],
        entity_type.dimension[1],
        entity_type.eye_height,
    );
    let aabb = BoundingBox::new_from_pos(position.x, position.y, position.z, &dimensions);
    if !can_dismount_to(world, &aabb) {
        return None;
    }

    if entity_type == &EntityType::PLAYER {
        let invalid = |pos: &BlockPos| {
            Block::from_state_id(world.get_block_state(pos).id)
                .has_tag(&BlockTag::MINECRAFT_INVALID_SPAWN_INSIDE)
        };
        if invalid(pos) || invalid(&pos.up()) {
            return None;
        }
    }

    Some(position)
}

pub(crate) fn is_block_floor_valid(block_floor_height: f64) -> bool {
    block_floor_height.is_finite() && block_floor_height < 1.0
}

pub(crate) fn can_dismount_to(world: &World, bounding_box: &BoundingBox) -> bool {
    if !world.is_space_empty(*bounding_box) {
        return false;
    }

    let border = world
        .worldborder
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    border.contains(bounding_box.min.x, bounding_box.min.z)
        && border.contains(bounding_box.max.x - 1.0E-5, bounding_box.max.z - 1.0E-5)
}

/// Vanilla `BlockGetter.getBlockFloorHeight`.
pub(crate) fn block_floor_height(world: &World, pos: &BlockPos) -> f64 {
    if let Some(shape_max) = non_climbable_shape_max_y(world, pos) {
        return shape_max;
    }

    match non_climbable_shape_max_y(world, &pos.down()) {
        Some(below_max) if below_max >= 1.0 => below_max - 1.0,
        _ => f64::NEG_INFINITY,
    }
}

fn non_climbable_shape_max_y(world: &World, pos: &BlockPos) -> Option<f64> {
    let state = world.get_block_state(pos);
    let block = Block::from_state_id(state.id);
    if block.has_tag(&BlockTag::MINECRAFT_CLIMBABLE) {
        return None;
    }
    if block.has_tag(&BlockTag::MINECRAFT_TRAPDOORS)
        && TrapdoorProperties::from_state_id(state.id).open
    {
        return None;
    }

    state
        .get_block_collision_shapes_at(pos)
        .map(|shape| shape.max.y)
        .reduce(f64::max)
}

pub(crate) fn is_block_dangerous(entity_type: &'static EntityType, state: &BlockState) -> bool {
    let block = Block::from_state_id(state.id);
    if block.has_tag(entity_type.immune_to) {
        return false;
    }
    if !entity_type.fire_immune && is_burning_block(block, state) {
        return true;
    }

    block == &Block::WITHER_ROSE
        || block == &Block::SWEET_BERRY_BUSH
        || block == &Block::CACTUS
        || block == &Block::POWDER_SNOW
}

fn is_burning_block(block: &Block, state: &BlockState) -> bool {
    block.has_tag(&BlockTag::MINECRAFT_FIRE)
        || block == &Block::LAVA
        || block == &Block::MAGMA_BLOCK
        || (block.has_tag(&BlockTag::MINECRAFT_CAMPFIRES)
            && CampfireLikeProperties::from_state_id(state.id).lit)
        || block == &Block::LAVA_CAULDRON
}

/// Vanilla `LivingEntity.getDismountPoses`: players also try to fit crouching and crawling.
#[must_use]
pub fn dismount_poses(passenger: &dyn EntityBase) -> &'static [EntityPose] {
    if passenger.get_player().is_some() {
        &[
            EntityPose::Standing,
            EntityPose::Crouching,
            EntityPose::Swimming,
        ]
    } else {
        &[EntityPose::Standing]
    }
}

/// Vanilla `Entity.getCollisionHorizontalEscapeVector`: far enough towards `degrees` for the two
/// boxes not to touch.
#[must_use]
pub fn horizontal_escape_vector(
    collider_width: f64,
    colliding_width: f64,
    degrees: f32,
) -> (f64, f64) {
    let distance = (collider_width + colliding_width + f64::from(1.0E-5f32)) / 2.0;
    let radians = degrees * (std::f32::consts::PI / 180.0);
    let x = -pumpkin_util::math::sin(radians);
    let z = pumpkin_util::math::cos(radians);
    let scale = f64::from(x.abs().max(z.abs()));
    (
        f64::from(x) * distance / scale,
        f64::from(z) * distance / scale,
    )
}

/// Vanilla `DismountHelper.offsetsForDirection`: beside, behind, ahead diagonally, then straight.
const fn offsets_for_direction((fx, fz): (i32, i32)) -> [(i32, i32); 8] {
    let (rx, rz) = (-fz, fx);
    [
        (rx, rz),
        (-rx, -rz),
        (rx - fx, rz - fz),
        (-rx - fx, -rz - fz),
        (fx + rx, fz + rz),
        (fx - rx, fz - rz),
        (-fx, -fz),
        (fx, fz),
    ]
}

/// The step of vanilla `Direction.fromYRot`.
fn horizontal_step(yaw: f32) -> (i32, i32) {
    match ((f64::from(yaw) / 90.0 + 0.5).floor() as i64) & 3 {
        0 => (0, 1),
        1 => (-1, 0),
        2 => (0, -1),
        _ => (1, 0),
    }
}

/// Vanilla `Entity.getDismountLocationForPassenger`: on top.
#[must_use]
pub fn on_top_of(vehicle: &Entity) -> Vector3<f64> {
    let pos = vehicle.pos.load();
    Vector3::new(pos.x, vehicle.bounding_box.load().max.y, pos.z)
}

/// The middle of `block`, `floor` above its bottom.
fn on_floor(block: &BlockPos, floor: f64) -> Vector3<f64> {
    Vector3::new(
        f64::from(block.0.x) + 0.5,
        f64::from(block.0.y) + floor,
        f64::from(block.0.z) + 0.5,
    )
}

fn fits_at(
    world: &World,
    passenger: &dyn EntityBase,
    pose: EntityPose,
    location: Vector3<f64>,
) -> bool {
    can_dismount_to(
        world,
        &BoundingBox::new_from_pos(
            location.x,
            location.y,
            location.z,
            &passenger.get_entity().get_dimensions(pose),
        ),
    )
}

/// Vanilla `Animal.getDismountLocationForPassenger`: a floor next to the animal, else on top.
#[must_use]
pub fn animal_dismount_location(vehicle: &Entity, passenger: &dyn EntityBase) -> Vector3<f64> {
    let world = vehicle.world.load();
    let origin = vehicle.block_pos.load();
    for &pose in dismount_poses(passenger) {
        for (dx, dz) in offsets_for_direction(horizontal_step(vehicle.yaw.load())) {
            let block = BlockPos::new(origin.0.x + dx, origin.0.y, origin.0.z + dz);
            let floor = world.get_dismount_height(&block);
            if !is_block_floor_valid(floor) {
                continue;
            }
            let location = on_floor(&block, floor);
            if fits_at(&world, passenger, pose, location) {
                passenger.get_entity().set_pose(pose);
                return location;
            }
        }
    }
    on_top_of(vehicle)
}

/// Vanilla `AbstractMinecart.getDismountLocationForPassenger`: beside the rail, one block up or
/// down too, else on top in the first pose that fits under the ceiling.
#[must_use]
pub fn minecart_dismount_location(
    vehicle: &Entity,
    flipped: bool,
    passenger: &dyn EntityBase,
) -> Vector3<f64> {
    let world = vehicle.world.load();
    let origin = vehicle.block_pos.load();
    // `OldMinecartBehavior.getMotionDirection`: a quarter turn from where the cart faces.
    let (x, z) = horizontal_step(vehicle.yaw.load());
    let forward = if flipped { (z, -x) } else { (-z, x) };
    let passenger_entity = passenger.get_entity();
    for &pose in dismount_poses(passenger) {
        let dimensions = passenger_entity.get_dimensions(pose);
        let reach = dimensions.width.min(1.0);
        let heights: &[i32] = if pose == EntityPose::Swimming {
            &[0, 1]
        } else {
            &[0, 1, -1]
        };
        for dy in heights {
            for (dx, dz) in offsets_for_direction(forward) {
                let block = BlockPos::new(origin.0.x + dx, origin.0.y + dy, origin.0.z + dz);
                let floor = block_floor_height(&world, &block);
                if !is_block_floor_valid(floor) {
                    continue;
                }
                let location = on_floor(&block, floor);
                let half = f64::from(reach / 2.0);
                let room = BoundingBox::new(
                    Vector3::new(location.x - half, location.y, location.z - half),
                    Vector3::new(
                        location.x + half,
                        location.y + f64::from(dimensions.height),
                        location.z + half,
                    ),
                );
                if can_dismount_to(&world, &room) {
                    passenger_entity.set_pose(pose);
                    return location;
                }
            }
        }
    }

    let top = on_top_of(vehicle);
    let above = BlockPos::new(origin.0.x, top.y.floor() as i32, origin.0.z);
    for &pose in dismount_poses(passenger) {
        let height = f64::from(passenger_entity.get_dimensions(pose).height);
        let blocks = (top.y - f64::from(above.0.y) + height).ceil() as i32;
        if top.y + height <= find_ceiling_from(&world, &above, blocks) {
            passenger_entity.set_pose(pose);
            break;
        }
    }
    top
}

/// Vanilla `DismountHelper.findCeilingFrom`.
fn find_ceiling_from(world: &World, pos: &BlockPos, blocks: i32) -> f64 {
    for y in 0..blocks {
        let cursor = BlockPos::new(pos.0.x, pos.0.y + y, pos.0.z);
        let bottom = world
            .get_block_state(&cursor)
            .get_block_collision_shapes_at(&cursor)
            .map(|shape| shape.min.y)
            .reduce(f64::min);
        if let Some(bottom) = bottom {
            return f64::from(cursor.0.y) + bottom;
        }
    }
    f64::INFINITY
}

/// Vanilla `AbstractBoat.getDismountLocationForPassenger`: off the side the rider looks at unless
/// that is water, else on top.
#[must_use]
pub fn boat_dismount_location(vehicle: &Entity, passenger: &dyn EntityBase) -> Vector3<f64> {
    let world = vehicle.world.load();
    let passenger_entity = passenger.get_entity();
    let (dx, dz) = horizontal_escape_vector(
        f64::from(vehicle.width() * std::f32::consts::SQRT_2),
        f64::from(passenger_entity.width()),
        passenger_entity.yaw.load(),
    );
    let top = on_top_of(vehicle);
    let (x, z) = (top.x + dx, top.z + dz);
    let block = BlockPos::floored_v(Vector3::new(x, top.y, z));
    let below = block.down();
    if !world.fluid_state_has_tag(&below, &pumpkin_data::tag::Fluid::MINECRAFT_WATER) {
        let targets: Vec<Vector3<f64>> = [block, below]
            .iter()
            .filter_map(|block| {
                let floor = world.get_dismount_height(block);
                is_block_floor_valid(floor)
                    .then(|| Vector3::new(x, f64::from(block.0.y) + floor, z))
            })
            .collect();
        for &pose in dismount_poses(passenger) {
            for &target in &targets {
                if fits_at(&world, passenger, pose, target) {
                    passenger_entity.set_pose(pose);
                    return target;
                }
            }
        }
    }
    top
}

/// Vanilla `LivingEntity.dismountVehicle`: where `passenger` ends up after leaving `vehicle`.
#[must_use]
pub fn dismount_location(
    vehicle: &Entity,
    vehicle_base: Option<&dyn EntityBase>,
    passenger: &dyn EntityBase,
) -> Vector3<f64> {
    let passenger_entity = passenger.get_entity();
    let pos = passenger_entity.pos.load();
    if passenger_entity.is_removed() {
        return pos;
    }
    let world = vehicle.world.load();
    if !vehicle.is_removed()
        && !world
            .get_block(&vehicle.block_pos.load())
            .has_tag(&BlockTag::MINECRAFT_PORTALS)
    {
        return vehicle_base
            .and_then(|vehicle| vehicle.custom_dismount_location(passenger))
            .unwrap_or_else(|| on_top_of(vehicle));
    }

    let target = Vector3::new(pos.x, pos.y.max(vehicle.pos.load().y), pos.z);
    let (width, height) = (passenger_entity.width(), passenger_entity.height());
    if width > 4.0 || height > 4.0 {
        return target;
    }
    let (width, height) = (f64::from(width), f64::from(height));
    let center = target.add_raw(0.0, height / 2.0, 0.0);
    world
        .find_free_position(
            passenger,
            &BoundingBox::of_size(center, width, height, width),
            center,
            Vector3::new(width, height, width),
        )
        .map_or(target, |free| free.add_raw(0.0, -height / 2.0, 0.0))
}
