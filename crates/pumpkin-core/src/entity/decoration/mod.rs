use std::sync::atomic::Ordering;

use pumpkin_data::BlockDirection;
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_util::math::{boundingbox::BoundingBox, position::BlockPos, vector3::Vector3};

use crate::entity::Entity;
use crate::entity::ai::brain::memory::codec::{block_pos_from_tag, block_pos_to_tag};

pub mod armor_stand;
pub mod cushion;
pub mod display;
pub mod end_crystal;
pub mod item_frame;
pub mod leash_knot;
pub mod mannequin;
pub mod painting;
pub mod transformation;

/// Vanilla `BlockAttachedEntity`: `survives` is checked every 100 ticks.
pub const SURVIVAL_CHECK_INTERVAL: u32 = 100;

/// Where a hanging entity is attached and how large it is (vanilla `BlockAttachedEntity.pos` and
/// `HangingEntity.calculateBoundingBox`). The way it faces is in the entity's data field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HangingShape {
    /// The block it hangs in, in front of the wall.
    pub pos: BlockPos,
    pub width: f64,
    pub height: f64,
}

impl HangingShape {
    const DEPTH: f64 = 0.0625;

    /// How far the middle is from the middle of `pos`: sizes of whole pairs of blocks reach
    /// half a block to the left and up.
    fn offset(self, facing: BlockDirection) -> Vector3<f64> {
        let half = |size: f64| if size % 2.0 == 0.0 { 0.5 } else { 0.0 };
        let left = if facing.is_horizontal() {
            facing.rotate_counter_clockwise().to_offset().to_f64()
        } else {
            Vector3::default()
        };
        let along = half(self.width);
        Vector3::new(left.x * along, half(self.height), left.z * along)
    }

    #[must_use]
    pub fn bounds(self, facing: BlockDirection) -> BoundingBox {
        let step = facing.to_offset();
        let center = self.pos.to_centered_f64() + self.offset(facing)
            - step.to_f64().multiply(0.46875, 0.46875, 0.46875);
        let size = |step: i32, size: f64| if step == 0 { size } else { Self::DEPTH };
        BoundingBox::of_size(
            center,
            size(step.x, self.width),
            size(step.y, self.height),
            size(step.z, self.width),
        )
    }

    /// The block something with its middle at `center` hangs in.
    fn block_at(self, facing: BlockDirection, center: Vector3<f64>) -> BlockPos {
        BlockPos::floored_v(center - self.offset(facing).multiply(0.5, 0.5, 0.5))
    }
}

pub(crate) fn hanging_facing(entity: &Entity) -> BlockDirection {
    BlockDirection::from_index(entity.data.load(Ordering::Relaxed) as u8)
        .unwrap_or(BlockDirection::South)
}

/// Vanilla `HangingEntity.setDirection` with the size of what hangs there.
fn hang(entity: &Entity, facing: BlockDirection, width: f64, height: f64) {
    let index = i32::from(facing.to_index());
    entity.data.store(index, Ordering::Relaxed);
    entity.set_synced_data(
        pumpkin_data::tracked_data::hanging_entity::DATA_DIRECTION,
        VarInt(index),
    );
    // `Direction.get2DDataValue() * 90`; an item frame on a floor or ceiling is pitched
    let (yaw, pitch) = match facing {
        BlockDirection::South => (0.0, 0.0),
        BlockDirection::West => (90.0, 0.0),
        BlockDirection::North => (180.0, 0.0),
        BlockDirection::East => (270.0, 0.0),
        BlockDirection::Up => (0.0, -90.0),
        BlockDirection::Down => (0.0, 90.0),
    };
    entity.set_rotation(yaw, pitch);
    let pos = entity.attached_pos();
    entity.set_hanging_shape(HangingShape { pos, width, height });
}

fn write_attached_pos(entity: &Entity, nbt: &mut NbtCompound) {
    nbt.put("block_pos", block_pos_to_tag(entity.attached_pos()));
}

/// Vanilla `BlockAttachedEntity.readAdditionalSaveData`, once the entity has its shape. Older
/// Pumpkin saves only have the middle, which the block follows from.
fn read_attached_pos(entity: &Entity, nbt: &NbtCompound) {
    let Some(shape) = entity.hanging_shape() else {
        return;
    };
    let pos = nbt.get("block_pos").map_or_else(
        || {
            let mut pos = nbt.get_list("Pos")?.iter().map(NbtTag::extract_double);
            let center = Vector3::new(pos.next()??, pos.next()??, pos.next()??);
            Some(shape.block_at(hanging_facing(entity), center))
        },
        |tag| {
            block_pos_from_tag(tag).filter(|pos| {
                let distance = pos.0.to_f64() - entity.block_pos.load().0.to_f64();
                distance.length_squared() < 256.0
            })
        },
    );
    if let Some(pos) = pos {
        entity.set_hanging_shape(HangingShape { pos, ..shape });
    } else {
        tracing::error!("Block-attached entity at invalid position");
    }
}

/// Vanilla `HangingEntity.survives` / `ItemFrame.survives` once the entity's boxes are known.
///
/// The pop box is clear of block collisions, every support block passes `supports`, and no
/// other hanging entity is in the way (`canCoexist`).
pub fn hanging_survives(
    entity: &crate::entity::Entity,
    pop_box: pumpkin_util::math::boundingbox::BoundingBox,
    facing: pumpkin_data::BlockDirection,
    support_positions: impl IntoIterator<Item = pumpkin_util::math::position::BlockPos>,
    supports: impl Fn(&pumpkin_data::Block, &pumpkin_data::BlockState) -> bool,
    allow_intersecting_same_type: bool,
) -> bool {
    use pumpkin_data::entity::EntityType;

    let world = entity.world.load();
    // `hasLevelCollision`
    if !world.is_space_empty(pop_box) {
        return false;
    }
    if !support_positions.into_iter().all(|pos| {
        let (block, state) = world.get_block_and_state(&pos);
        supports(block, state)
    }) {
        return false;
    }
    // `canCoexist`: another hanging entity of the same type (unless allowed) or facing the
    // same way blocks this one.
    let is_hanging = |entity_type: &EntityType| {
        entity_type.id == EntityType::PAINTING.id
            || entity_type.id == EntityType::ITEM_FRAME.id
            || entity_type.id == EntityType::GLOW_ITEM_FRAME.id
    };
    let own_direction = i32::from(facing.to_index());
    !world.get_entities_at_box(&pop_box).iter().any(|other| {
        let other = other.get_entity();
        other.entity_id != entity.entity_id
            && !other.is_removed()
            && is_hanging(other.entity_type)
            && ((!allow_intersecting_same_type && other.entity_type.id == entity.entity_type.id)
                || other.data.load(std::sync::atomic::Ordering::Relaxed) == own_direction)
    })
}

/// Vanilla `BlockAttachedEntity.hurtServer`: mobs can't break it without `mobGriefing`.
pub fn is_mob_griefing_denied(
    entity: &crate::entity::Entity,
    attacker: Option<&dyn crate::entity::EntityBase>,
) -> bool {
    attacker.is_some_and(|attacker| attacker.get_mob().is_some())
        && !entity
            .world
            .load()
            .level_info
            .load()
            .game_rules
            .mob_griefing
}

/// Bukkit `HangingBreakByEntityEvent` (when something broke it) and `HangingBreakEvent`.
/// Returns `true` when a plugin cancelled the break, so the entity stays.
pub fn fire_hanging_break(
    entity: &crate::entity::Entity,
    remover: Option<&dyn crate::entity::EntityBase>,
) -> bool {
    use crate::plugin::api::events::hanging::{
        hanging_break::HangingBreakEvent, hanging_break_by_entity::HangingBreakByEntityEvent,
    };
    let world = entity.world.load_full();
    let Some(server) = world.server.upgrade() else {
        return false;
    };
    let plugins = &server.plugin_manager;
    if !plugins.has_handlers::<HangingBreakEvent>()
        && !plugins.has_handlers::<HangingBreakByEntityEvent>()
    {
        return false;
    }
    let Some(this) = world.get_entity_by_id(entity.entity_id) else {
        return false;
    };
    let remover = remover.and_then(|r| world.get_entity_by_id(r.get_entity().entity_id));
    if let Some(remover) = &remover {
        let mut event = HangingBreakByEntityEvent {
            entity: this.clone(),
            remover: remover.clone(),
            cancelled: false,
        };
        if world.fire_plugin_event(&mut event) {
            return true;
        }
    }
    let mut event = HangingBreakEvent {
        entity: this,
        remover,
        cancelled: false,
    };
    world.fire_plugin_event(&mut event)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_data::HorizontalFacingExt;

    /// Large paintings reach half a block to the left and up; the block is found again from
    /// the middle.
    #[test]
    fn hanging_entities_are_placed_around_their_block() {
        let shape = |width, height| HangingShape {
            pos: BlockPos::new(10, 64, 21),
            width,
            height,
        };
        let center = |shape: HangingShape, facing| {
            let bounds = shape.bounds(facing);
            (bounds.min + bounds.max).multiply(0.5, 0.5, 0.5)
        };
        assert_eq!(
            center(shape(1.0, 1.0), BlockDirection::South),
            Vector3::new(10.5, 64.5, 21.031_25)
        );
        assert_eq!(
            center(shape(4.0, 2.0), BlockDirection::North),
            Vector3::new(10.0, 65.0, 21.968_75)
        );
        assert_eq!(
            center(shape(0.75, 0.75), BlockDirection::Down),
            Vector3::new(10.5, 64.968_75, 21.5)
        );
        for facing in BlockDirection::horizontal().map(|facing| facing.to_block_direction()) {
            for size in [1.0, 2.0, 3.0, 4.0] {
                let shape = shape(size, size);
                assert_eq!(shape.block_at(facing, center(shape, facing)), shape.pos);
            }
        }
    }
}
