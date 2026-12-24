use core::f32;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase, living::LivingEntity};
use pumpkin_data::BlockDirection;
use pumpkin_data::damage::DamageType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::painting_variant::PaintingVariant;
use pumpkin_data::sound::Sound;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::client::play::Metadata;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::version::JavaMinecraftVersion;

/// The world stores a painting facing as a horizontal value: 0 south, 1 west,
/// 2 north, 3 east (`Direction.get2DDataValue`). The entity data, and the spawn
/// packet built from it, use the 3D index instead: north 2, south 3, west 4,
/// east 5. Sending the raw horizontal value makes the client read 0 as down,
/// fail the horizontal check in `HangingEntity.setDirection` and disconnect.
const fn facing_from_horizontal(value: u8) -> BlockDirection {
    match value & 3 {
        1 => BlockDirection::West,
        2 => BlockDirection::North,
        3 => BlockDirection::East,
        _ => BlockDirection::South,
    }
}

/// Vanilla reads the field with `getByte`, which yields 0 (south) when it is
/// absent, so a partial entity file keeps a horizontal default.
fn facing_from_nbt(nbt: &NbtCompound) -> BlockDirection {
    facing_from_horizontal(nbt.get_byte("facing").unwrap_or(0) as u8)
}

const fn facing_to_horizontal(direction: BlockDirection) -> u8 {
    match direction {
        BlockDirection::West => 1,
        BlockDirection::North => 2,
        BlockDirection::East => 3,
        _ => 0,
    }
}

pub struct PaintingEntity {
    pub entity: Entity,
    variant_id: AtomicU32,
    /// Vanilla `BlockAttachedEntity.ticksSinceLastCheck`.
    ticks_since_last_check: AtomicU32,
}

impl PaintingEntity {
    #[must_use]
    pub fn new(entity: Entity) -> Self {
        // `HangingEntity.DEFAULT_DIRECTION`
        Self::facing(entity, BlockDirection::South)
    }

    #[must_use]
    pub fn facing(entity: Entity, facing: BlockDirection) -> Self {
        let painting = Self {
            entity,
            variant_id: AtomicU32::new(PaintingVariant::Alban.id()),
            ticks_since_last_check: AtomicU32::new(0),
        };
        painting.set_facing(facing);
        painting
    }

    fn set_facing(&self, facing: BlockDirection) {
        let (width, height) = self.variant_size(self.variant_id.load(Ordering::Relaxed));
        super::hang(&self.entity, facing, f64::from(width), f64::from(height));
    }

    /// Width and height in blocks of a variant, from the datapacks if one of them defines it.
    fn variant_size(&self, id: u32) -> (u32, u32) {
        let from_pack = || {
            let server = self.entity.world.load().server.upgrade()?;
            let manager = &server.datapack_manager;
            let name = manager.get_dynamic_registry_entry_id("minecraft:painting_variant", id)?;
            let data =
                manager.get_dynamic_registry_entry_data("minecraft:painting_variant", &name)?;
            let mut cursor = std::io::Cursor::new(&data[..]);
            let mut reader = pumpkin_nbt::deserializer::NbtReadHelperJava::new(
                pumpkin_nbt::deserializer::NbtStreamReader(&mut cursor),
            );
            let nbt = pumpkin_nbt::Nbt::read_unnamed(&mut reader).ok()?.root_tag;
            Some((
                u32::try_from(nbt.get_int("width")?).ok()?,
                u32::try_from(nbt.get_int("height")?).ok()?,
            ))
        };
        from_pack().unwrap_or_else(|| {
            let variant = PaintingVariant::all()
                .get(id as usize)
                .copied()
                .unwrap_or(PaintingVariant::Alban);
            (variant.width(), variant.height())
        })
    }

    /// The ids in `#minecraft:placeable`, datapack variants included.
    fn placeable_variants(&self) -> Vec<u32> {
        pumpkin_data::tag::get_tag(
            pumpkin_data::tag::RegistryKey::PaintingVariant,
            "minecraft:placeable",
        )
        .map(|tag| {
            tag.values()
                .iter()
                .filter_map(|name| {
                    self.entity
                        .resolve_dynamic_raw_id("minecraft:painting_variant", name, |name| {
                            PaintingVariant::from_name(name).map(|variant| variant.id())
                        })
                })
                .collect()
        })
        .unwrap_or_default()
    }

    #[must_use]
    fn variant_name(&self) -> String {
        let id = self.variant_id.load(Ordering::Relaxed);
        self.entity
            .resolve_dynamic_entry_id("minecraft:painting_variant", id, |_id| {
                self.variant().asset_id().to_string()
            })
    }

    pub fn variant(&self) -> PaintingVariant {
        let id = self.variant_id.load(Ordering::Relaxed);
        PaintingVariant::all()
            .get(id as usize)
            .copied()
            .unwrap_or(PaintingVariant::Alban)
    }

    pub fn set_variant(&self, variant: PaintingVariant) {
        self.variant_id.store(variant.id(), Ordering::Relaxed);
        self.sync_variant();
    }

    pub fn sync_variant(&self) {
        self.set_facing(super::hanging_facing(&self.entity));
        self.entity.set_synced_data(
            pumpkin_data::tracked_data::painting::DATA_PAINTING_VARIANT_ID,
            // `PaintingVariant.STREAM_CODEC` is `ByteBufCodecs.holder`: 0 is an inline variant,
            // a registry entry is sent as its id + 1.
            VarInt(self.variant_id.load(Ordering::Relaxed) as i32 + 1),
        );
    }

    /// Vanilla `Painting.create`: gives the painting one of the largest placeable variants that
    /// fit. Returns whether there was one.
    pub fn choose_variant(&self) -> bool {
        use rand::seq::IndexedRandom;

        let set = |variant: u32| {
            self.variant_id.store(variant, Ordering::Relaxed);
            self.sync_variant();
        };
        let area = |variant: &u32| {
            let (width, height) = self.variant_size(*variant);
            width * height
        };
        let mut fitting = self.placeable_variants();
        fitting.retain(|variant| {
            set(*variant);
            self.can_be_placed()
        });
        let largest = fitting.iter().map(area).max();
        fitting.retain(|variant| Some(area(variant)) == largest);
        let Some(variant) = fitting.choose(&mut rand::rng()) else {
            return false;
        };
        set(*variant);
        true
    }

    /// Vanilla `HangingEntity.canBePlaced`.
    pub fn can_be_placed(&self) -> bool {
        self.entity
            .world
            .load()
            .no_border_collision(self, self.entity.bounding_box.load())
            && self.survives()
    }

    /// Vanilla `HangingEntity.survives`.
    fn survives(&self) -> bool {
        let entity = &self.entity;
        let facing = super::hanging_facing(entity);
        let pop_box = entity.bounding_box.load();
        // `calculateSupportBox`: half a block into the wall, deflated by 1e-7.
        let support_box = pop_box
            .shift(facing.to_offset().to_f64().multiply(-0.5, -0.5, -0.5))
            .expand(-1.0e-7, -1.0e-7, -1.0e-7);
        super::hanging_survives(
            entity,
            pop_box,
            facing,
            BlockPos::iterate(support_box.min_block_pos(), support_box.max_block_pos()),
            // `isSupportingBlock`
            |block, state| state.is_solid() || crate::block::blocks::redstone::is_diode(block),
            false,
        )
    }

    /// `killed` is this painting when damage breaks it, and `None` when it merely pops off.
    fn drop_and_remove(&self, killed: Option<&dyn EntityBase>, caused_by: Option<&dyn EntityBase>) {
        let entity = &self.entity;
        if super::fire_hanging_break(entity, caused_by) {
            return;
        }
        let world = entity.world.load();
        let entity_drops = world.level_info.load().game_rules.entity_drops;
        if entity_drops {
            entity.play_sound(Sound::EntityPaintingBreak);
        }

        let is_creative = caused_by.is_some_and(|c| {
            c.cast_any()
                .downcast_ref::<Player>()
                .is_some_and(Player::is_creative)
        });

        if entity_drops && !is_creative {
            let mut stack = ItemStack::new(1, &Item::PAINTING);
            if let Some(name) = entity.custom_name.load().as_ref().clone() {
                stack
                    .set_data_component(pumpkin_data::data_component_impl::CustomNameImpl { name });
            }
            entity.spawn_at_location(stack);
        }

        if let Some(this) = killed {
            entity.kill_by(this, caused_by);
        } else {
            entity.remove();
        }
    }
}

impl EntityBase for PaintingEntity {
    fn get_component(
        &self,
        component: pumpkin_data::data_component::DataComponent,
    ) -> Option<Box<dyn pumpkin_data::data_component_impl::DataComponentImpl>> {
        use pumpkin_data::{
            data_component::DataComponent, data_component_impl::PaintingVariantImpl,
        };
        (component == DataComponent::PaintingVariant).then(|| {
            Box::new(PaintingVariantImpl {
                value: self.variant_name().into(),
            }) as Box<_>
        })
    }

    /// Vanilla `BlockAttachedEntity.tick`: no base tick; below-world check, and every 100
    /// ticks the painting pops off when its wall is gone.
    fn tick(&self, caller: &dyn EntityBase, _server: &crate::server::Server) {
        let entity = &self.entity;
        entity.update_last_pos();
        entity.check_out_of_world(caller);
        let ticks = self.ticks_since_last_check.fetch_add(1, Ordering::Relaxed);
        if ticks >= super::SURVIVAL_CHECK_INTERVAL {
            self.ticks_since_last_check.store(0, Ordering::Relaxed);
            if !entity.is_removed() && !self.survives() {
                self.drop_and_remove(None, None);
            }
        }
    }

    fn break_when_moved(&self) -> bool {
        if !self.entity.is_removed() {
            self.drop_and_remove(Some(self), None);
        }
        true
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        super::write_attached_pos(&self.entity, nbt);
        let direction = super::hanging_facing(&self.entity);
        nbt.put_byte("facing", facing_to_horizontal(direction) as i8);
        nbt.put_string("variant", self.variant_name());
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        self.set_facing(facing_from_nbt(nbt));
        if let Some(variant_str) = nbt
            .get_string("variant")
            .or_else(|| nbt.get_string("Motive"))
            && let Some(raw_id) =
                self.entity
                    .resolve_dynamic_raw_id("minecraft:painting_variant", variant_str, |n| {
                        PaintingVariant::from_name(n).map(|v| v.id())
                    })
        {
            self.variant_id.store(raw_id, Ordering::Relaxed);
            self.sync_variant();
        }
        super::read_attached_pos(&self.entity, nbt);
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn init_data_tracker(&self) {
        self.sync_variant();
    }

    fn java_spawn_metadata(&self, version: JavaMinecraftVersion) -> Option<Box<[u8]>> {
        let mut metadata = Vec::new();
        Metadata::new(
            pumpkin_data::tracked_data::painting::DATA_PAINTING_VARIANT_ID,
            // `PaintingVariant.STREAM_CODEC` is `ByteBufCodecs.holder`: 0 is an inline variant,
            // a registry entry is sent as its id + 1.
            VarInt(self.variant_id.load(Ordering::Relaxed) as i32 + 1),
        )
        .write(&mut metadata, &version)
        .ok()?;
        metadata.push(255);
        Some(metadata.into_boxed_slice())
    }

    fn set_variant_name(&self, name: &str) {
        if let Some(variant) = PaintingVariant::from_name(name) {
            self.set_variant(variant);
        } else if let Some(server) = self.entity.world.load().server.upgrade()
            && let Some(raw_id) = server
                .datapack_manager
                .get_dynamic_registry_raw_id("minecraft:painting_variant", name)
        {
            self.variant_id.store(raw_id, Ordering::Relaxed);
            self.sync_variant();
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
        // Vanilla `BlockAttachedEntity.hurtServer`
        let attacker = cause.or(source);
        if self.entity.is_invulnerable_to(&damage_type, attacker)
            || super::is_mob_griefing_denied(&self.entity, attacker)
        {
            return false;
        }
        // Vanilla `Painting.dropItem`: no drop only when a creative player broke it.
        self.drop_and_remove(Some(self), attacker);
        true
    }

    fn can_hit(&self) -> bool {
        self.entity.is_alive()
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_and_3d_facings_round_trip() {
        for horizontal in 0u8..4 {
            let direction = facing_from_horizontal(horizontal);
            assert!(direction.is_horizontal(), "{direction:?} is vertical");
            assert_eq!(facing_to_horizontal(direction), horizontal);
        }
    }

    #[test]
    fn south_two_is_not_down_zero() {
        // The old bug: south (0 in the world file) was sent as index 0, which the
        // client reads as down and rejects.
        assert_eq!(facing_from_horizontal(0), BlockDirection::South);
        assert_eq!(facing_from_horizontal(0).to_index(), 3);
    }

    #[test]
    fn missing_facing_defaults_to_south() {
        let nbt = NbtCompound::new();
        assert_eq!(facing_from_nbt(&nbt), BlockDirection::South);
        assert_eq!(facing_from_nbt(&nbt).to_index(), 3);

        let mut with_facing = NbtCompound::new();
        with_facing.put_byte("facing", 1);
        assert_eq!(facing_from_nbt(&with_facing), BlockDirection::West);
    }

    #[test]
    fn out_of_range_values_wrap_into_horizontal_directions() {
        assert!(facing_from_horizontal(4).is_horizontal());
        assert!(facing_from_horizontal(255).is_horizontal());
    }

    #[test]
    fn variant_resolution() {
        assert_eq!(
            PaintingVariant::from_name("minecraft:kebab"),
            Some(PaintingVariant::Kebab)
        );
        assert_eq!(
            PaintingVariant::from_name("kebab"),
            Some(PaintingVariant::Kebab)
        );
        assert_eq!(PaintingVariant::from_name("invalid"), None);
        assert_eq!(PaintingVariant::Kebab.asset_id(), "minecraft:kebab");
    }
}
