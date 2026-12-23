//! Vanilla 26.4 `core/dispenser`: the data-driven behaviours a dispenser or dropper runs for the
//! item it picked.
//!
//! Each item names a `dispense_behavior` list in its component; the behaviours
//! are tried in order until one succeeds or stops the list.

use std::sync::Arc;

use rand::{Rng, RngExt, rng};
use uuid::Uuid;

use pumpkin_data::block_properties::{
    BeeNestLikeProperties, BlockProperties, EndRodLikeProperties, Facing,
    PoweredRailLikeProperties, RailLikeProperties, RespawnAnchorLikeProperties,
    SkeletonSkullLikeProperties,
};
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{
    DispenseBehaviorImpl, EntityDataImpl, EquippableImpl, IDSet, IdOr, PotionContentsImpl,
    SoundEvent,
};
use pumpkin_data::entity::EntityType;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::particle::Particle;
use pumpkin_data::potion::Potion;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::world::WorldEvent;
use pumpkin_data::{Block, BlockDirection, BlockState, BlockStateId, FacingExt};
use pumpkin_inventory::Inventory;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::math::wrap_degrees;
use pumpkin_world::world::BlockFlags;

use crate::block::blocks::carved_pumpkin::can_spawn_golem;
use crate::block::blocks::fire::FireBlockBase;
use crate::block::blocks::fire::fire::FireBlock;
use crate::block::blocks::tnt::TNTBlock;
use crate::block::blocks::wither_skull::{can_spawn_wither, check_spawn as check_wither_spawn};
use crate::block::entities::beehive::{BeeRelease, BeehiveBlockEntity};
use crate::block::entities::hopper::get_container_at;
use crate::block::registry::{BlockRegistry, can_replace_with_other_block};
use crate::entity::decoration::armor_stand::ArmorStandEntity;
use crate::entity::item::ItemEntity;
use crate::entity::mob::Mob;
use crate::entity::mob::sulfur_cube::{SulfurCubeEntity, is_swallowable_item};
use crate::entity::passive::abstract_horse::try_equip_dispenser_chest;
use crate::entity::passive::armadillo::ArmadilloEntity;
use crate::entity::projectile::ThrownItemEntity;
use crate::entity::projectile::arrow::{ArrowEntity, ArrowPickup};
use crate::entity::projectile::egg::EggEntity;
use crate::entity::projectile::experience_bottle::ExperienceBottleEntity;
use crate::entity::projectile::firework_rocket::FireworkRocketEntity;
use crate::entity::projectile::ice_ball::IceBallEntity;
use crate::entity::projectile::lingering_potion::LingeringPotionEntity;
use crate::entity::projectile::owner::ProjectileOwner;
use crate::entity::projectile::small_fireball::SmallFireballEntity;
use crate::entity::projectile::snowball::SnowballEntity;
use crate::entity::projectile::splash_potion::SplashPotionEntity;
use crate::entity::projectile::trident::TridentEntity;
use crate::entity::projectile::wind_charge::{WIND_CHARGE_GRAVITY, WindChargeEntity};
use crate::entity::tnt::TNTEntity;
use crate::entity::r#type::from_type;
use crate::entity::vehicle::boat::BoatEntity;
use crate::entity::vehicle::minecart::MinecartEntity;
use crate::entity::{Entity, EntityBase};
use crate::item::ItemMetadata;
use crate::item::items::boat::BoatItem;
use crate::item::items::bone_meal::BoneMealItem;
use crate::item::items::bucket::{
    FilledBucketItem, dispense_filled_bucket_at, get_fill_sound, try_pickup_fluid_at,
};
use crate::item::items::honeycomb::try_wax_block;
use crate::item::items::ignite::ignition::can_be_lit;
use crate::item::items::minecart::MinecartItem;
use crate::item::items::spawn_egg::{
    apply_entity_variant, entity_type_from_spawn_egg_stack, prepare_egg_mob, spawn_y_offset,
};
use crate::plugin::api::events::block::block_shear_entity::BlockShearEntityEvent;
use crate::plugin::api::events::entity::creature_spawn::CreatureSpawnReason;
use crate::plugin::api::events::inventory::inventory_move_item::InventoryMoveItemEvent;
use crate::world::World;

/// Vanilla `BlockSource`, plus the slot the item came from.
pub struct DispenseContext<'a> {
    pub world: &'a Arc<World>,
    pub position: &'a BlockPos,
    pub facing: Facing,
    pub inventory: &'a dyn Inventory,
    pub slot: usize,
}

/// Vanilla `DispenseBehavior.DispenseResult`. The stack handed to `execute` holds what remains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispenseResult {
    Success,
    /// The next behaviour gets a try.
    Failure,
    /// Nothing happened, and no later behaviour may try.
    StoppingFailure,
}

impl DispenseResult {
    const fn of(success: bool) -> Self {
        if success {
            Self::Success
        } else {
            Self::Failure
        }
    }
}

/// Vanilla `DispenseBehaviorTypes`.
#[derive(Clone, Debug, PartialEq)]
pub enum DispenseBehavior {
    BrushArmadillo,
    ChargeRespawnAnchor,
    ConvertToMud,
    DropItem,
    EmptyBucket,
    Equip,
    EquipChest,
    EquipSulfurCube,
    FillBottle,
    FillBucket,
    GrowPlant,
    Ignite,
    InsertIntoContainer,
    PlaceArmorStand,
    PlaceBoat,
    PlaceMinecart,
    PlaceBlock,
    Shear,
    ShootProjectile(ShootProjectile),
    SpawnGolemFromCarvedPumpkin,
    SpawnMob,
    SpawnTnt,
    SpawnWitherFromWitherSkeletonSkull,
    /// A `block_transformer` key.
    TransformBlock(String),
}

/// Vanilla `ShootProjectileDispenseBehavior`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShootProjectile {
    pub offset: Vector3<f64>,
    pub scale: f64,
    pub uncertainty: f32,
    pub power: f32,
    pub sound: Option<DispenseSound>,
}

impl ShootProjectile {
    /// `ShootProjectileDispenseBehavior.DEFAULT`.
    pub const DEFAULT: Self = Self {
        offset: Vector3::new(0.0, 0.1, 0.0),
        scale: 0.699_999_988_079_071,
        uncertainty: 6.0,
        power: 1.1,
        sound: None,
    };

    fn parse(tag: &NbtCompound) -> Option<Self> {
        let [x, y, z] = tag.get_list("offset")? else {
            return None;
        };
        Some(Self {
            offset: Vector3::new(as_double(x)?, as_double(y)?, as_double(z)?),
            scale: as_double(tag.get("scale")?)?,
            uncertainty: as_double(tag.get("uncertainty")?)? as f32,
            power: as_double(tag.get("power")?)? as f32,
            sound: match tag.get_compound("sound") {
                Some(sound) => Some(DispenseSound::parse(sound)?),
                None => None,
            },
        })
    }

    fn execute(&self, ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
        let position = ctx
            .position
            .to_centered_f64()
            .add(&(to_normal(ctx.facing) * self.scale))
            .add(&self.offset);
        let shot = shoot_projectile(
            ctx.world,
            position,
            item,
            ctx.facing.to_block_direction(),
            None,
            self.power,
            self.uncertainty,
        );
        if shot.is_none() {
            return DispenseResult::Failure;
        }
        item.decrement(1);
        DispenseResult::Success
    }
}

/// Vanilla `ShootProjectileDispenseBehavior.DispenseSound`.
#[derive(Clone, Debug, PartialEq)]
pub struct DispenseSound {
    pub sound: IdOr<SoundEvent>,
    pub volume: SoundFloat,
    pub pitch: SoundFloat,
}

/// The `FloatProvider`s a dispense sound can use for its volume and pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundFloat {
    Constant(f32),
    /// `UniformFloat`: `[min, max)`.
    Uniform(f32, f32),
    /// `TrapezoidFloat`.
    Trapezoid {
        min: f32,
        max: f32,
        plateau: f32,
    },
    /// `ClampedNormalFloat`.
    ClampedNormal {
        mean: f32,
        deviation: f32,
        min: f32,
        max: f32,
    },
}

impl SoundFloat {
    fn parse(tag: &NbtTag) -> Option<Self> {
        if let Some(value) = as_double(tag) {
            return Some(Self::Constant(value as f32));
        }
        let tag = tag.extract_compound()?;
        let float = |key: &str| as_double(tag.get(key)?).map(|value| value as f32);
        let kind = tag.get_string("type")?;
        Some(match kind.strip_prefix("minecraft:").unwrap_or(kind) {
            "constant" => Self::Constant(float("value")?),
            "uniform" => Self::Uniform(float("min_inclusive")?, float("max_exclusive")?),
            "trapezoid" => Self::Trapezoid {
                min: float("min")?,
                max: float("max")?,
                plateau: float("plateau")?,
            },
            "clamped_normal" => Self::ClampedNormal {
                mean: float("mean")?,
                deviation: float("deviation")?,
                min: float("min")?,
                max: float("max")?,
            },
            _ => return None,
        })
    }

    fn sample(self) -> f32 {
        let mut rng = rng();
        match self {
            Self::Constant(value) => value,
            Self::Uniform(min, max) => rng.random::<f32>().mul_add(max - min, min),
            Self::Trapezoid { min, max, plateau } => {
                let range = max - min;
                let plateau_start = (range - plateau) / 2.0;
                let plateau_end = range - plateau_start;
                min + rng.random::<f32>() * plateau_end + rng.random::<f32>() * plateau_start
            }
            Self::ClampedNormal {
                mean,
                deviation,
                min,
                max,
            } => {
                // Box-Muller, the same distribution as `RandomSource.nextGaussian`.
                let radius = (-2.0 * (1.0 - rng.random::<f64>()).ln()).sqrt();
                let gaussian = radius * (std::f64::consts::TAU * rng.random::<f64>()).cos();
                (gaussian as f32).mul_add(deviation, mean).clamp(min, max)
            }
        }
    }
}

impl DispenseSound {
    /// `DEFAULT_SOUND`.
    const DEFAULT: Self = Self::new(Sound::BlockDispenserLaunch, 1.0, SoundFloat::Constant(1.2));

    const fn new(sound: Sound, volume: f32, pitch: SoundFloat) -> Self {
        Self {
            sound: IdOr::Id(sound),
            volume: SoundFloat::Constant(volume),
            pitch,
        }
    }

    fn parse(tag: &NbtCompound) -> Option<Self> {
        let sound = match tag.get("sound")? {
            NbtTag::String(name) => {
                let key = name.strip_prefix("minecraft:").unwrap_or(name);
                Sound::from_name(key).map_or_else(
                    || {
                        IdOr::Value(SoundEvent {
                            sound_name: name.to_string(),
                            range: None,
                        })
                    },
                    IdOr::Id,
                )
            }
            NbtTag::Compound(sound) => IdOr::Value(SoundEvent {
                sound_name: sound.get_string("sound_id")?.to_string(),
                range: sound.get("range").and_then(as_double).map(|r| r as f32),
            }),
            _ => return None,
        };
        Some(Self {
            sound,
            volume: SoundFloat::parse(tag.get("volume")?)?,
            pitch: SoundFloat::parse(tag.get("pitch")?)?,
        })
    }

    pub fn play(&self, world: &World, pos: &Vector3<f64>, category: SoundCategory) {
        world.play_sound_event_fine(
            &self.sound,
            category,
            pos,
            self.volume.sample(),
            self.pitch.sample(),
        );
    }
}

/// Any numeric tag as a double.
const fn as_double(tag: &NbtTag) -> Option<f64> {
    Some(match tag {
        NbtTag::Byte(v) => *v as f64,
        NbtTag::Short(v) => *v as f64,
        NbtTag::Int(v) => *v as f64,
        NbtTag::Long(v) => *v as f64,
        NbtTag::Float(v) => *v as f64,
        NbtTag::Double(v) => *v,
        _ => return None,
    })
}

/// Vanilla `AbstractBoat`/`Direction.toYRot`; up and down count as east.
const fn to_yaw(facing: Facing) -> f32 {
    match facing {
        Facing::South => 0.0,
        Facing::West => 90.0,
        Facing::North => 180.0,
        Facing::East | Facing::Up | Facing::Down => 270.0,
    }
}

const fn to_normal(facing: Facing) -> Vector3<f64> {
    match facing {
        Facing::North => Vector3::new(0., 0., -1.),
        Facing::East => Vector3::new(1., 0., 0.),
        Facing::South => Vector3::new(0., 0., 1.),
        Facing::West => Vector3::new(-1., 0., 0.),
        Facing::Up => Vector3::new(0., 1., 0.),
        Facing::Down => Vector3::new(0., -1., 0.),
    }
}

/// `Direction.get3DDataValue`.
const fn to_data3d(facing: Facing) -> i32 {
    match facing {
        Facing::Down => 0,
        Facing::Up => 1,
        Facing::North => 2,
        Facing::South => 3,
        Facing::West => 4,
        Facing::East => 5,
    }
}

/// `RotationSegment.convertToSegment(Direction)`.
const fn to_rotation16(facing: Facing) -> u8 {
    match facing {
        Facing::South | Facing::Up | Facing::Down => 0,
        Facing::West => 4,
        Facing::North => 8,
        Facing::East => 12,
    }
}

fn triangle<R: Rng>(rng: &mut R, min: f64, max: f64) -> f64 {
    (rng.random::<f64>() - rng.random::<f64>()).mul_add(max, min)
}

/// Vanilla `DropItemDispenseBehavior.spawnItem`: an item thrown out of `position` towards
/// `direction`, spread by `accuracy`. The item can be picked up right away (`pickupDelay` 0).
pub fn spawn_dispensed_item(
    world: &Arc<World>,
    stack: ItemStack,
    accuracy: i32,
    direction: BlockDirection,
    mut position: Vector3<f64>,
) {
    let vertical = matches!(direction, BlockDirection::Up | BlockDirection::Down);
    position.y -= if vertical { 0.125 } else { 0.156_25 };
    let entity = Entity::new(world.clone(), position, &EntityType::ITEM);
    let mut rng = rng();
    let speed = rng.random::<f64>().mul_add(0.1, 0.2);
    let step = direction.to_offset();
    let spread = 0.017_227_5 * f64::from(accuracy);
    let velocity = Vector3::new(
        triangle(&mut rng, f64::from(step.x) * speed, spread),
        triangle(&mut rng, 0.2, spread),
        triangle(&mut rng, f64::from(step.z) * speed, spread),
    );
    world.spawn_entity(Arc::new(ItemEntity::new_with_velocity(
        entity, stack, velocity, 0,
    )));
}

/// Vanilla `ProjectileItem.asProjectile` followed by `Projectile.spawnProjectileUsingShoot`.
///
/// Makes one projectile made from `item`, shot from `pos` towards `direction`. `None` when the item
/// is not a `ProjectileItem`. `item` itself is left alone.
pub fn shoot_projectile(
    world: &Arc<World>,
    pos: Vector3<f64>,
    item: &ItemStack,
    direction: BlockDirection,
    owner: Option<&Entity>,
    power: f32,
    uncertainty: f32,
) -> Option<Arc<dyn EntityBase>> {
    let step = direction.to_offset();
    let (x, y, z) = (f64::from(step.x), f64::from(step.y), f64::from(step.z));
    let (power, uncertainty) = (f64::from(power), f64::from(uncertainty));
    let one = item.copy_with_count(1);
    let entity = |entity_type| Entity::new(world.clone(), pos, entity_type);

    macro_rules! thrown {
        ($projectile:ty, $entity_type:ident) => {{
            let mut projectile = <$projectile>::new(entity(&EntityType::$entity_type));
            projectile.thrown.owner = ProjectileOwner::new(owner);
            projectile.thrown.set_velocity(x, y, z, power, uncertainty);
            projectile
        }};
    }

    let id = item.item.id;
    let projectile: Arc<dyn EntityBase> =
        if id == Item::ARROW.id || id == Item::TIPPED_ARROW.id || id == Item::SPECTRAL_ARROW.id {
            let arrow = ArrowEntity::new_with_item(
                entity(ArrowEntity::entity_type_for_item(item.item)),
                owner,
                &one,
                ArrowPickup::Allowed,
            );
            arrow.set_velocity(x, y, z, power, uncertainty);
            arrow.apply_on_projectile_spawned(item);
            Arc::new(arrow)
        } else if id == Item::TRIDENT.id {
            let trident = TridentEntity::new_with_item(
                entity(&EntityType::TRIDENT),
                owner,
                one,
                ArrowPickup::Allowed,
            );
            trident.set_velocity(x, y, z, power, uncertainty);
            trident.apply_on_projectile_spawned(item);
            Arc::new(trident)
        } else if id == Item::SNOWBALL.id {
            let snowball = thrown!(SnowballEntity, SNOWBALL);
            snowball.set_item_stack(one);
            Arc::new(snowball)
        } else if id == Item::ICE_BALL.id {
            let ice_ball = thrown!(IceBallEntity, ICE_BALL);
            ice_ball.set_item_stack(one);
            Arc::new(ice_ball)
        } else if id == Item::EGG.id || id == Item::BLUE_EGG.id || id == Item::BROWN_EGG.id {
            let egg = thrown!(EggEntity, EGG);
            egg.set_item_stack(one);
            Arc::new(egg)
        } else if id == Item::SPLASH_POTION.id {
            let potion = thrown!(SplashPotionEntity, SPLASH_POTION);
            potion.set_item_stack(one);
            Arc::new(potion)
        } else if id == Item::LINGERING_POTION.id {
            let potion = thrown!(LingeringPotionEntity, LINGERING_POTION);
            potion.set_item_stack(one);
            Arc::new(potion)
        } else if id == Item::EXPERIENCE_BOTTLE.id {
            let bottle = thrown!(ExperienceBottleEntity, EXPERIENCE_BOTTLE);
            bottle.set_item_stack(one);
            Arc::new(bottle)
        } else if id == Item::FIRE_CHARGE.id {
            let mut fireball = SmallFireballEntity::new(entity(&EntityType::SMALL_FIREBALL));
            fireball.thrown.projectile.owner = ProjectileOwner::new(owner);
            fireball.thrown.set_velocity(x, y, z, power, uncertainty);
            fireball.set_item(one);
            Arc::new(fireball)
        } else if id == Item::WIND_CHARGE.id {
            let thrown = ThrownItemEntity {
                entity: entity(&EntityType::WIND_CHARGE),
                owner: ProjectileOwner::new(owner),
                gravity: WIND_CHARGE_GRAVITY,
            };
            thrown.set_velocity(x, y, z, power, uncertainty);
            Arc::new(WindChargeEntity::new_normal(thrown))
        } else if id == Item::FIREWORK_ROCKET.id {
            let rocket = entity(&EntityType::FIREWORK_ROCKET);
            let rocket = match owner {
                Some(owner) => FireworkRocketEntity::new_with_owner(rocket, owner, one),
                None => FireworkRocketEntity::new_with_stack(rocket, one),
            };
            rocket.set_shot_at_angle(true);
            rocket.entity.set_velocity(x, y, z, power, uncertainty);
            Arc::new(rocket)
        } else {
            return None;
        };
    world.spawn_entity(projectile.clone());
    Some(projectile)
}

fn is_allowed_entity(
    allowed: Option<&IDSet<EntityType>>,
    entity_type: &'static EntityType,
) -> bool {
    match allowed {
        None => true,
        Some(IDSet::Tag(tag)) => entity_type.is_tagged_with(tag).unwrap_or(false),
        Some(IDSet::IDs(types)) => types.contains(&entity_type),
    }
}

fn water_bottle() -> ItemStack {
    ItemStack::new_with_component(
        1,
        &Item::POTION,
        vec![(
            DataComponent::PotionContents,
            Some(Box::new(PotionContentsImpl {
                potion_id: Some(i32::from(Potion::WATER.id)),
                custom_color: None,
                custom_effects: Vec::new(),
                custom_name: None,
            }) as Box<_>),
        )],
    )
}

/// Vanilla `Entity.isAlive`; living entities also need health left.
fn is_alive(entity: &dyn EntityBase) -> bool {
    entity.get_entity().is_alive()
        && entity
            .get_living_entity()
            .is_none_or(|living| living.health.load() > 0.0)
}

impl DispenseContext<'_> {
    fn target(&self) -> BlockPos {
        self.position
            .offset(self.facing.to_block_direction().to_offset())
    }

    /// The container in front, a block or an entity.
    fn container(&self) -> Option<Arc<dyn Inventory>> {
        let target = self.target();
        get_container_at(self.world, &target, target.to_centered_f64())
    }

    #[must_use]
    pub fn faces_container(&self) -> bool {
        self.container().is_some()
    }

    fn target_box(&self) -> BoundingBox {
        BoundingBox::from_block(&self.target())
    }

    fn game_event(&self, event: GameEvent, pos: &BlockPos) {
        self.world
            .emit_game_event(event.name(), pos.to_centered_f64());
    }

    /// `DispenseBehavior.playDefaultAnimation`.
    fn play_default_animation(&self) {
        self.world.sync_world_event(
            WorldEvent::ParticlesShootSmoke,
            *self.position,
            to_data3d(self.facing),
        );
    }

    fn play_default_success_sound(&self) {
        self.world
            .sync_world_event(WorldEvent::SoundDispenserDispense, *self.position, 0);
    }

    pub fn play_default_failure_sound(&self) {
        self.world
            .sync_world_event(WorldEvent::SoundDispenserFail, *self.position, 0);
    }

    /// The middle of the face items come out of.
    fn face_center(&self) -> Vector3<f64> {
        self.position
            .to_centered_f64()
            .add(&(to_normal(self.facing) * 0.5))
    }

    /// `DropItemDispenseBehavior.spawnItem(BlockSource, ItemStack)`.
    fn spawn_item(&self, stack: ItemStack) {
        let position = self
            .position
            .to_centered_f64()
            .add(&(to_normal(self.facing) * 0.7));
        spawn_dispensed_item(
            self.world,
            stack,
            6,
            self.facing.to_block_direction(),
            position,
        );
    }

    /// `DispenseBehavior.consumeWithRemainder`.
    fn consume_with_remainder(&self, item: &mut ItemStack, remainder: ItemStack) -> DispenseResult {
        item.decrement(1);
        if item.is_empty() {
            *item = remainder;
            return DispenseResult::Success;
        }
        // The slot holds the shrunk stack while the remainder looks for room.
        self.inventory.set_stack(self.slot, item.clone());
        let rest = self.insert_item(remainder);
        *item = self.inventory.get_stack(self.slot);
        if !rest.is_empty() {
            self.spawn_item(rest);
            self.play_default_success_sound();
            self.play_default_animation();
        }
        DispenseResult::Success
    }

    /// `DispenserBlockEntity.insertItem`.
    fn insert_item(&self, mut stack: ItemStack) -> ItemStack {
        let max = stack.get_max_stack_size();
        for slot in 0..self.inventory.size() {
            let mut target = self.inventory.get_stack(slot);
            if !target.is_empty() && !target.are_items_and_components_equal(&stack) {
                continue;
            }
            let held = if target.is_empty() {
                0
            } else {
                target.item_count
            };
            let moved = stack.item_count.min(max.saturating_sub(held));
            if moved > 0 {
                if target.is_empty() {
                    target = stack.split(moved);
                } else {
                    stack.decrement(moved);
                    target.item_count += moved;
                }
                self.inventory.set_stack(slot, target);
            }
            if stack.is_empty() {
                break;
            }
        }
        stack
    }
}

impl DispenseBehavior {
    /// The behaviours of `item`: its component's inline list or registry entry, or none when
    /// the component was removed.
    #[must_use]
    pub fn for_item(world: &World, item: &ItemStack) -> Vec<Self> {
        match item.get_data_component::<DispenseBehaviorImpl>() {
            Some(DispenseBehaviorImpl::Reference(key)) => Self::from_registry(world, key),
            Some(DispenseBehaviorImpl::Direct(list)) => Self::parse_list(list).unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// A `dispense_behavior` registry entry; a datapack's definition replaces the built-in one.
    #[must_use]
    pub fn from_registry(world: &World, key: &str) -> Vec<Self> {
        let key = if key.contains(':') {
            key.to_string()
        } else {
            format!("minecraft:{key}")
        };
        world
            .server
            .upgrade()
            .and_then(|server| {
                server
                    .datapack_manager
                    .get_custom_registry_entry("minecraft:dispense_behavior", &key)
            })
            .and_then(|entry| {
                let data = entry.data?;
                let mut reader = pumpkin_nbt::deserializer::NbtReadHelperJava::new(
                    std::io::Cursor::new(data.as_ref()),
                );
                Self::parse_list(&NbtTag::deserialize(&mut reader).ok()?)
            })
            .or_else(|| Self::builtin(key.strip_prefix("minecraft:")?))
            .unwrap_or_default()
    }

    fn parse_list(tag: &NbtTag) -> Option<Vec<Self>> {
        tag.extract_list()?.iter().map(Self::parse).collect()
    }

    fn parse(tag: &NbtTag) -> Option<Self> {
        let tag = tag.extract_compound()?;
        let kind = tag.get_string("type")?;
        Some(match kind.strip_prefix("minecraft:").unwrap_or(kind) {
            "brush_armadillo" => Self::BrushArmadillo,
            "charge_respawn_anchor" => Self::ChargeRespawnAnchor,
            "convert_to_mud" => Self::ConvertToMud,
            "drop_item" => Self::DropItem,
            "empty_bucket" => Self::EmptyBucket,
            "equip" => Self::Equip,
            "equip_chest" => Self::EquipChest,
            "equip_sulfur_cube" => Self::EquipSulfurCube,
            "fill_bottle" => Self::FillBottle,
            "fill_bucket" => Self::FillBucket,
            "grow_plant" => Self::GrowPlant,
            "ignite" => Self::Ignite,
            "insert_into_container" => Self::InsertIntoContainer,
            "place_armor_stand" => Self::PlaceArmorStand,
            "place_boat" => Self::PlaceBoat,
            "place_minecart" => Self::PlaceMinecart,
            "place_block" => Self::PlaceBlock,
            "shear" => Self::Shear,
            "shoot_projectile" => Self::ShootProjectile(ShootProjectile::parse(tag)?),
            "spawn_golem_from_carved_pumpkin" => Self::SpawnGolemFromCarvedPumpkin,
            "spawn_mob" => Self::SpawnMob,
            "spawn_tnt" => Self::SpawnTnt,
            "spawn_wither_from_wither_skeleton_skull" => Self::SpawnWitherFromWitherSkeletonSkull,
            "transform_block" => Self::TransformBlock(tag.get_string("transformer")?.to_string()),
            _ => return None,
        })
    }

    /// The vanilla datapack's `dispense_behavior` files.
    fn builtin(key: &str) -> Option<Vec<Self>> {
        let charge = |sound| {
            Self::ShootProjectile(ShootProjectile {
                offset: Vector3::new(0.0, 0.0, 0.0),
                scale: 1.0,
                uncertainty: 6.666_666_5,
                power: 1.0,
                sound: Some(sound),
            })
        };
        Some(match key {
            "armor_stand" => vec![Self::PlaceArmorStand],
            "boat" => vec![Self::PlaceBoat, Self::DropItem],
            "bone_meal" => vec![Self::GrowPlant],
            "brush" => vec![Self::BrushArmadillo],
            "carved_pumpkin" => vec![
                Self::SpawnGolemFromCarvedPumpkin,
                Self::EquipSulfurCube,
                Self::Equip,
            ],
            "chest" => vec![Self::EquipChest, Self::DropItem],
            "default" => vec![Self::EquipSulfurCube, Self::DropItem],
            "default_projectile" => vec![Self::ShootProjectile(ShootProjectile::DEFAULT)],
            "dropper" => vec![Self::InsertIntoContainer, Self::DropItem],
            "empty_bucket" => vec![Self::FillBucket, Self::DropItem],
            "equipment" => vec![Self::Equip, Self::DropItem],
            "filled_bucket" => vec![Self::EmptyBucket, Self::DropItem],
            "fire_charge" => vec![charge(DispenseSound::new(
                Sound::EntityBlazeShoot,
                2.0,
                SoundFloat::Trapezoid {
                    min: 0.8,
                    max: 1.2,
                    plateau: 0.0,
                },
            ))],
            "firework_rocket" => vec![Self::ShootProjectile(ShootProjectile {
                offset: Vector3::new(0.0, 0.0, 0.0),
                scale: 0.500_009_999_999_747_4,
                uncertainty: 1.0,
                power: 0.5,
                sound: Some(DispenseSound::new(
                    Sound::EntityFireworkRocketShoot,
                    1.0,
                    SoundFloat::Constant(1.2),
                )),
            })],
            "flint_and_steel" => vec![Self::Ignite],
            "glass_bottle" => vec![Self::FillBottle, Self::DropItem],
            "glowstone" => vec![
                Self::ChargeRespawnAnchor,
                Self::EquipSulfurCube,
                Self::DropItem,
            ],
            "honeycomb" => vec![
                Self::TransformBlock("minecraft:honeycomb".to_string()),
                Self::DropItem,
            ],
            "minecart" => vec![Self::PlaceMinecart, Self::DropItem],
            "potion" => vec![Self::ConvertToMud, Self::DropItem],
            "shears" => vec![Self::Shear],
            "shulker_box" => vec![Self::PlaceBlock],
            "spawn_egg" => vec![Self::SpawnMob],
            "thrown_potion" => vec![Self::ShootProjectile(ShootProjectile {
                uncertainty: 3.0,
                power: 1.375,
                ..ShootProjectile::DEFAULT
            })],
            "tnt" => vec![Self::EquipSulfurCube, Self::SpawnTnt],
            "wind_charge" => vec![charge(DispenseSound::new(
                Sound::EntityWindChargeThrow,
                0.5,
                SoundFloat::Uniform(0.333_333_34, 0.5),
            ))],
            "wither_skeleton_skull" => {
                vec![Self::SpawnWitherFromWitherSkeletonSkull, Self::Equip]
            }
            _ => return None,
        })
    }

    /// Vanilla `DispenseBehavior.dispense`: runs `behaviors` until one of them takes the item.
    /// `item` is left holding what goes back into the slot.
    pub fn dispense(behaviors: &[Self], ctx: &DispenseContext<'_>, item: &mut ItemStack) {
        for behavior in behaviors {
            let result = behavior.execute(ctx, item);
            if result == DispenseResult::Failure {
                continue;
            }
            // `InsertIntoContainerDispenseBehavior` has no smoke and no sounds.
            if *behavior == Self::InsertIntoContainer {
                return;
            }
            ctx.play_default_animation();
            if result == DispenseResult::Success {
                behavior.play_success_sound(ctx);
            } else {
                ctx.play_default_failure_sound();
            }
            return;
        }
        ctx.play_default_failure_sound();
        ctx.play_default_animation();
    }

    fn play_success_sound(&self, ctx: &DispenseContext<'_>) {
        match self {
            Self::ShootProjectile(shot) => shot
                .sound
                .as_ref()
                .unwrap_or(&DispenseSound::DEFAULT)
                .play(ctx.world, &ctx.face_center(), SoundCategory::Blocks),
            Self::FillBottle => ctx.world.play_sound(
                Sound::ItemBottleFill,
                SoundCategory::Blocks,
                &ctx.face_center(),
            ),
            // FlintAndSteelItem.playSound
            Self::Ignite => ctx.world.play_sound_fine(
                Sound::ItemFlintandsteelUse,
                SoundCategory::Blocks,
                &ctx.target().to_centered_f64(),
                1.0,
                rng().random::<f32>().mul_add(0.4, 0.8),
            ),
            _ => ctx.play_default_success_sound(),
        }
    }

    fn execute(&self, ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
        match self {
            Self::BrushArmadillo => brush_armadillo(ctx, item),
            Self::ChargeRespawnAnchor => charge_respawn_anchor(ctx, item),
            Self::ConvertToMud => convert_to_mud(ctx, item),
            Self::DropItem => {
                let one = item.split(1);
                ctx.spawn_item(one);
                DispenseResult::Success
            }
            Self::EmptyBucket => empty_bucket(ctx, item),
            Self::Equip => DispenseResult::of(equip(ctx, item)),
            Self::EquipChest => equip_chest(ctx, item),
            Self::EquipSulfurCube => equip_sulfur_cube(ctx, item),
            Self::FillBottle => fill_bottle(ctx, item),
            Self::FillBucket => fill_bucket(ctx, item),
            Self::GrowPlant => grow_plant(ctx, item),
            Self::Ignite => ignite(ctx, item),
            Self::InsertIntoContainer => insert_into_container(ctx, item),
            Self::PlaceArmorStand => place_armor_stand(ctx, item),
            Self::PlaceBoat => place_boat(ctx, item),
            Self::PlaceMinecart => place_minecart(ctx, item),
            Self::PlaceBlock => DispenseResult::of(place_block(ctx, item)),
            Self::Shear => shear(ctx, item),
            Self::ShootProjectile(shot) => shot.execute(ctx, item),
            Self::SpawnGolemFromCarvedPumpkin => spawn_golem_from_carved_pumpkin(ctx, item),
            Self::SpawnMob => spawn_mob(ctx, item),
            Self::SpawnTnt => spawn_tnt(ctx, item),
            Self::SpawnWitherFromWitherSkeletonSkull => {
                spawn_wither_from_wither_skeleton_skull(ctx, item)
            }
            Self::TransformBlock(transformer) => transform_block(ctx, item, transformer),
        }
    }
}

fn brush_armadillo(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    for entity in ctx.world.get_entities_at_box(&ctx.target_box()) {
        let Some(armadillo) = entity.cast_any().downcast_ref::<ArmadilloEntity>() else {
            continue;
        };
        if is_alive(entity.as_ref()) && armadillo.brush_off_scute(None, item) {
            let _ = item.damage_item(16);
            return DispenseResult::Success;
        }
    }
    DispenseResult::Failure
}

fn charge_respawn_anchor(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    const MAX_CHARGES: u8 = 4;

    let target = ctx.target();
    let (block, state_id) = ctx.world.get_block_and_state_id(&target);
    if block != &Block::RESPAWN_ANCHOR {
        return DispenseResult::Failure;
    }
    let mut props = RespawnAnchorLikeProperties::from_state_id(state_id);
    if props.charges >= MAX_CHARGES {
        return DispenseResult::StoppingFailure;
    }
    // RespawnAnchorBlock.charge
    props.charges += 1;
    ctx.world
        .set_block_state(&target, props.to_state_id(block), BlockFlags::NOTIFY_ALL);
    ctx.game_event(GameEvent::BlockChange, &target);
    ctx.world.play_block_sound(
        Sound::BlockRespawnAnchorCharge,
        SoundCategory::Blocks,
        target,
    );
    item.decrement(1);
    DispenseResult::Success
}

fn convert_to_mud(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let is_water = item
        .get_data_component::<PotionContentsImpl>()
        .and_then(|contents| contents.potion_id)
        == Some(i32::from(Potion::WATER.id));
    let target = ctx.target();
    if !is_water
        || !ctx
            .world
            .get_block(&target)
            .has_tag(&tag::Block::MINECRAFT_CONVERTIBLE_TO_MUD)
    {
        return DispenseResult::Failure;
    }
    let pos = ctx.position.to_f64();
    for _ in 0..5 {
        let (dx, dz) = (rng().random::<f64>(), rng().random::<f64>());
        ctx.world.spawn_particle(
            pos.add_raw(dx, 1.0, dz),
            Vector3::new(0.0, 0.0, 0.0),
            1.0,
            1,
            Particle::Splash,
        );
    }
    ctx.world
        .play_block_sound(Sound::ItemBottleEmpty, SoundCategory::Blocks, *ctx.position);
    ctx.game_event(GameEvent::FluidPlace, ctx.position);
    ctx.world
        .set_block_state(&target, Block::MUD.default_state.id, BlockFlags::NOTIFY_ALL);
    ctx.consume_with_remainder(item, ItemStack::new(1, &Item::GLASS_BOTTLE))
}

fn empty_bucket(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    if !FilledBucketItem::ids().contains(&item.item.id) {
        return DispenseResult::Failure;
    }
    // SolidBucketItem.emptyContents only fills air.
    if item.item.id == Item::POWDER_SNOW_BUCKET.id
        && !ctx.world.get_block_state(&ctx.target()).is_air()
    {
        return DispenseResult::Failure;
    }
    if !dispense_filled_bucket_at(
        ctx.world,
        *ctx.position,
        ctx.facing.to_block_direction(),
        item,
    ) {
        return DispenseResult::Failure;
    }
    ctx.consume_with_remainder(item, ItemStack::new(1, &Item::BUCKET))
}

fn fill_bucket(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let target = ctx.target();
    let Some(filled) = try_pickup_fluid_at(ctx.world, target) else {
        return DispenseResult::Failure;
    };
    ctx.world
        .play_block_sound(get_fill_sound(filled), SoundCategory::Blocks, target);
    ctx.game_event(GameEvent::FluidPickup, &target);
    ctx.consume_with_remainder(item, ItemStack::new(1, filled))
}

/// `BeehiveBlock.releaseBeesAndResetHoneyLevel` with `BEE_RELEASED` and no player, for a hive
/// with a full honey level.
fn release_bees_and_reset_honey_level(ctx: &DispenseContext<'_>, state_id: BlockStateId) {
    let target = ctx.target();
    let mut props = BeeNestLikeProperties::from_state_id(state_id);
    props.honey_level = 0;
    ctx.world.set_block_state(
        &target,
        props.to_state_id(Block::from_state_id(state_id)),
        BlockFlags::NOTIFY_ALL,
    );
    if let Some(entity) = ctx.world.get_block_entity(&target)
        && let Some(hive) = entity.as_any().downcast_ref::<BeehiveBlockEntity>()
    {
        hive.release_occupants(ctx.world, state_id, BeeRelease::All, None);
    }
}

/// The state of a beehive full of honey in front of the dispenser.
fn full_beehive(ctx: &DispenseContext<'_>) -> Option<BlockStateId> {
    const FULL_HONEY_LEVEL: u8 = 5;

    let (block, state_id) = ctx.world.get_block_and_state_id(&ctx.target());
    (block.has_tag(&tag::Block::MINECRAFT_BEEHIVES)
        && BeeNestLikeProperties::from_state_id(state_id).honey_level >= FULL_HONEY_LEVEL)
        .then_some(state_id)
}

fn fill_bottle(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let filled = if let Some(state_id) = full_beehive(ctx) {
        release_bees_and_reset_honey_level(ctx, state_id);
        ItemStack::new(1, &Item::HONEY_BOTTLE)
    } else if ctx
        .world
        .get_fluid(&ctx.target())
        .matches_type(&Fluid::WATER)
    {
        water_bottle()
    } else {
        return DispenseResult::Failure;
    };
    ctx.game_event(GameEvent::FluidPickup, ctx.position);
    ctx.consume_with_remainder(item, filled)
}

fn equip_chest(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    for entity in ctx.world.get_entities_at_box(&ctx.target_box()) {
        if item.item.id == Item::CHEST.id
            && is_alive(entity.as_ref())
            && let Some(sound) = try_equip_dispenser_chest(entity.as_ref())
        {
            let mut rng = rng();
            ctx.world.play_sound_fine(
                sound,
                SoundCategory::Blocks,
                &ctx.target().to_centered_f64(),
                1.0,
                (rng.random::<f32>() - rng.random::<f32>()).mul_add(0.2, 1.0),
            );
            item.decrement(1);
            return DispenseResult::Success;
        }
    }
    DispenseResult::Failure
}

fn equip_sulfur_cube(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    if !is_swallowable_item(item) {
        return DispenseResult::Failure;
    }
    for entity in ctx.world.get_entities_at_box(&ctx.target_box()) {
        if let Some(cube) = entity.cast_any().downcast_ref::<SulfurCubeEntity>()
            && cube.equip_item(item)
        {
            item.decrement(1);
            return DispenseResult::Success;
        }
    }
    DispenseResult::Failure
}

fn grow_plant(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let target = ctx.target();
    if !BoneMealItem::grow_crop(item, ctx.world, &target)
        && !BoneMealItem::grow_water_plant(item, ctx.world, &target, None)
    {
        return DispenseResult::Failure;
    }
    ctx.world
        .sync_world_event(WorldEvent::ParticlesAndSoundPlantGrowth, target, 15);
    DispenseResult::Success
}

fn ignite(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    if !try_ignite(ctx) {
        return DispenseResult::Failure;
    }
    // `damage_item` already consumes the tool from the stack when it breaks.
    let _ = item.damage_item(1);
    DispenseResult::Success
}

fn try_ignite(ctx: &DispenseContext<'_>) -> bool {
    let target = ctx.target();
    // Only the first cube that can explode is asked.
    if let Some(primed) = ctx
        .world
        .get_entities_at_box(&ctx.target_box())
        .iter()
        .filter_map(|entity| entity.cast_any().downcast_ref::<SulfurCubeEntity>())
        .find(|cube| cube.can_explode())
        .map(|cube| cube.prime_time(false))
        && primed
    {
        return true;
    }
    if FireBlockBase::can_place_at(ctx.world, &target) {
        let fire = FireBlockBase::get_fire_type(ctx.world, &target);
        let state_id = FireBlock.get_state_for_position(ctx.world, &fire, &target);
        ctx.world
            .set_block_state(&target, state_id, BlockFlags::NOTIFY_ALL);
        ctx.game_event(GameEvent::BlockPlace, &target);
        return true;
    }
    let (block, state_id) = ctx.world.get_block_and_state_id(&target);
    if let Some(lit) = can_be_lit(block, state_id) {
        ctx.world
            .set_block_state(&target, lit, BlockFlags::NOTIFY_ALL);
        ctx.game_event(GameEvent::BlockChange, &target);
        return true;
    }
    block == &Block::TNT && TNTBlock::prime(ctx.world, &target, None)
}

fn insert_into_container(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let Some(container) = ctx.container() else {
        return DispenseResult::Failure;
    };
    let mut event = InventoryMoveItemEvent::new(
        *ctx.position,
        ctx.target(),
        item.item.registry_key.to_string(),
        1,
    );
    if let Some(server) = ctx.world.server.upgrade() {
        server.plugin_manager.fire_blocking(&server, &mut event);
    }
    if event.cancelled {
        return DispenseResult::StoppingFailure;
    }
    let remaining = crate::block::entities::hopper::add_item(
        Some(ctx.inventory),
        container.as_ref(),
        item.copy_with_count(1),
        Some(ctx.facing.to_block_direction().opposite()),
    );
    if !remaining.is_empty() {
        return DispenseResult::StoppingFailure;
    }
    item.decrement(1);
    DispenseResult::Success
}

fn place_armor_stand(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let position = ctx.target().to_f64();
    let entity = Entity::new(ctx.world.clone(), position, &EntityType::ARMOR_STAND);
    entity.set_rotation(to_yaw(ctx.facing), 0.0);
    let armor_stand = Arc::new(ArmorStandEntity::new(entity));
    apply_entity_variant(item, armor_stand.as_ref(), None);
    let position = armor_stand.get_entity().pos.load();
    ctx.world.spawn_entity(armor_stand);
    // ArmorStandItem.playSound
    ctx.world.play_sound_fine(
        Sound::EntityArmorStandPlace,
        SoundCategory::Blocks,
        &position,
        0.75,
        0.8,
    );
    item.decrement(1);
    DispenseResult::Success
}

/// `TypedEntityData.getType`: the entity the stack's `entity_data` names.
fn typed_entity(item: &ItemStack) -> Option<&'static EntityType> {
    item.get_data_component::<EntityDataImpl>()
        .and_then(EntityDataImpl::get_entity_type)
}

fn place_boat(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let entity_type = typed_entity(item).or_else(|| {
        BoatItem::ids()
            .contains(&item.item.id)
            .then(|| BoatItem::item_to_entity(item.item))
    });
    let Some(entity_type) = entity_type.filter(|entity_type| {
        entity_type.resource_name.ends_with("_boat") || entity_type.resource_name.ends_with("_raft")
    }) else {
        return DispenseResult::Failure;
    };

    let target = ctx.target();
    let is_water = |pos: &BlockPos| ctx.world.get_fluid(pos).matches_type(&Fluid::WATER);
    let y_offset = if is_water(&target) {
        1.0
    } else if ctx.world.get_block_state(&target).is_air() && is_water(&target.down()) {
        0.0
    } else {
        return DispenseResult::Failure;
    };

    let normal = to_normal(ctx.facing);
    let just_outside = 0.5625 + f64::from(entity_type.dimension[0]) / 2.0;
    let position = ctx.position.to_centered_f64().add_raw(
        normal.x * just_outside,
        normal.y.mul_add(1.125, y_offset),
        normal.z * just_outside,
    );
    let boat = Arc::new(BoatEntity::new(Entity::new(
        ctx.world.clone(),
        position,
        entity_type,
    )));
    apply_entity_variant(item, boat.as_ref(), None);
    boat.get_entity().set_rotation(to_yaw(ctx.facing), 0.0);
    ctx.world.spawn_entity(boat);
    item.decrement(1);
    DispenseResult::Success
}

/// Whether the rail at `pos` goes uphill; `None` when there is no rail.
fn rail_is_ascending(world: &World, pos: &BlockPos) -> Option<bool> {
    let (block, state_id) = world.get_block_and_state_id(pos);
    if !block.has_tag(&tag::Block::MINECRAFT_RAILS) {
        return None;
    }
    Some(if PoweredRailLikeProperties::handles_block_id(block.id) {
        PoweredRailLikeProperties::from_state_id(state_id)
            .shape
            .is_ascending()
    } else {
        RailLikeProperties::from_state_id(state_id)
            .shape
            .is_ascending()
    })
}

fn place_minecart(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let target = ctx.target();
    let y_offset = if let Some(ascending) = rail_is_ascending(ctx.world, &target) {
        if ascending { 0.6 } else { 0.1 }
    } else if ctx.world.get_block_state(&target).is_air()
        && let Some(ascending) = rail_is_ascending(ctx.world, &target.down())
    {
        if ascending && ctx.facing != Facing::Down {
            -0.4
        } else {
            -0.9
        }
    } else {
        return DispenseResult::Failure;
    };

    let entity_type = typed_entity(item).or_else(|| {
        MinecartItem::ids()
            .contains(&item.item.id)
            .then(|| MinecartItem::item_to_entity(item.item))
    });
    let Some(entity_type) =
        entity_type.filter(|entity_type| entity_type.resource_name.ends_with("minecart"))
    else {
        return DispenseResult::Failure;
    };

    let normal = to_normal(ctx.facing);
    let center = ctx.position.to_centered_f64();
    let position = Vector3::new(
        normal.x.mul_add(1.125, center.x),
        f64::from(ctx.position.0.y) + normal.y + y_offset,
        normal.z.mul_add(1.125, center.z),
    );
    let minecart = Arc::new(MinecartEntity::new(Entity::new(
        ctx.world.clone(),
        position,
        entity_type,
    )));
    apply_entity_variant(item, minecart.as_ref(), None);
    minecart.adjust_to_placement();
    ctx.world.spawn_entity(minecart);
    item.decrement(1);
    DispenseResult::Success
}

/// Vanilla `PlaceBlockDispenseBehavior` with `BlockItem.place` and `DirectionalPlaceContext`.
/// Shulker boxes face the placement direction; other blocks (only reachable through a changed
/// `dispense_behavior`) are placed in their default state.
fn place_block(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> bool {
    let Some(block) = Block::from_item_id(item.item.id) else {
        return false;
    };
    let target = ctx.target();
    let (old_block, old_state) = ctx.world.get_block_and_state(&target);
    if !can_replace_with_other_block(old_block, old_state) {
        return false;
    }
    // Vanilla: the clicked face is the dispenser's unless there is a floor to stand on.
    let clicked_face = if ctx.world.get_block_state(&target.down()).is_air() {
        ctx.facing
    } else {
        Facing::Up
    };
    let state_id = if block.has_tag(&tag::Block::MINECRAFT_SHULKER_BOXES) {
        let mut props = EndRodLikeProperties::default(block);
        props.facing = clicked_face;
        props.to_state_id(block)
    } else {
        block.default_state.id
    };
    let state = BlockState::from_id(state_id);
    let server = ctx.world.server.upgrade();
    if !ctx.world.block_registry.can_place_at(
        server.as_deref(),
        Some(ctx.world),
        ctx.world.as_ref(),
        None,
        block,
        state,
        &target,
        Some(clicked_face.to_block_direction().opposite()),
        None,
    ) || state
        .get_block_collision_shapes_at(&target)
        .any(|shape| BlockRegistry::has_blocking_entity_in_box(ctx.world, &shape.at_pos(target)))
    {
        return false;
    }

    ctx.world
        .set_block_state(&target, state_id, BlockFlags::NOTIFY_ALL);
    if let Some(block_entity) = ctx.world.get_block_entity(&target) {
        ctx.world.apply_item_components(block_entity.as_ref(), item);
    }
    let sounds = state.get_sound_type();
    if let Some(place_sound) = sounds.place_sound {
        ctx.world.play_sound_fine(
            place_sound,
            SoundCategory::Blocks,
            &target.to_centered_f64(),
            f32::midpoint(sounds.volume, 1.0),
            sounds.pitch * 0.8,
        );
    }
    ctx.game_event(GameEvent::BlockPlace, &target);
    item.decrement(1);
    true
}

fn shear(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    if !shear_beehive(ctx, item) && !shear_entity(ctx, item) {
        return DispenseResult::Failure;
    }
    // `damage_item` already consumes the tool from the stack when it breaks.
    let _ = item.damage_item(1);
    DispenseResult::Success
}

fn shear_beehive(ctx: &DispenseContext<'_>, tool: &ItemStack) -> bool {
    let Some(state_id) = full_beehive(ctx) else {
        return false;
    };
    let target = ctx.target();
    ctx.world
        .play_block_sound(Sound::BlockBeehiveShear, SoundCategory::Blocks, target);
    if let Some(table) = ctx.world.get_loot_table("minecraft:harvest/beehive") {
        let params = crate::world::loot::LootContextParameters {
            world: Some(ctx.world),
            position: Some(target.to_f64()),
            block_state: Some(BlockState::from_id(state_id)),
            tool: Some(tool.clone()),
            ..Default::default()
        };
        for stack in crate::world::loot::generate_loot_from_handle(&table, 0, &params) {
            ctx.world.drop_stack(&target, stack);
        }
    }
    release_bees_and_reset_honey_level(ctx, state_id);
    ctx.game_event(GameEvent::Shear, &target);
    true
}

fn shear_entity(ctx: &DispenseContext<'_>, tool: &ItemStack) -> bool {
    let target = ctx.target();
    for entity in ctx.world.get_entities_at_box(&ctx.target_box()) {
        if entity.is_spectator() {
            continue;
        }
        match entity
            .get_entity()
            .shear_off_all_leash_connections(entity.as_ref(), None)
        {
            Some(true) => return true,
            Some(false) => continue,
            None => {}
        }
        if !is_alive(entity.as_ref()) {
            continue;
        }
        let Some(shearable) = entity.get_mob().and_then(Mob::as_shearable) else {
            continue;
        };
        if !shearable.ready_for_shearing() {
            continue;
        }

        if let Some(server) = ctx.world.server.upgrade() {
            let mut event = BlockShearEntityEvent::new(
                *ctx.position,
                ctx.world.clone(),
                entity.clone(),
                tool.clone(),
            );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                continue;
            }
        }

        if !shearable.shear(SoundCategory::Blocks, tool) {
            continue;
        }
        ctx.game_event(GameEvent::Shear, &target);
        return true;
    }
    false
}

fn spawn_golem_from_carved_pumpkin(
    ctx: &DispenseContext<'_>,
    item: &mut ItemStack,
) -> DispenseResult {
    let target = ctx.target();
    if !ctx.world.get_block_state(&target).is_air() || !can_spawn_golem(ctx.world, &target) {
        return DispenseResult::Failure;
    }
    ctx.world.set_block_state(
        &target,
        Block::CARVED_PUMPKIN.default_state.id,
        BlockFlags::NOTIFY_ALL,
    );
    ctx.game_event(GameEvent::BlockPlace, &target);
    item.decrement(1);
    DispenseResult::Success
}

fn spawn_wither_from_wither_skeleton_skull(
    ctx: &DispenseContext<'_>,
    item: &mut ItemStack,
) -> DispenseResult {
    let target = ctx.target();
    if !ctx.world.get_block_state(&target).is_air() || !can_spawn_wither(ctx.world, &target) {
        return DispenseResult::Failure;
    }
    let mut props = SkeletonSkullLikeProperties::default(&Block::WITHER_SKELETON_SKULL);
    props.rotation = to_rotation16(ctx.facing);
    // Placing the skull checks for the wither pattern.
    ctx.world.set_block_state(
        &target,
        props.to_state_id(&Block::WITHER_SKELETON_SKULL),
        BlockFlags::NOTIFY_ALL,
    );
    ctx.game_event(GameEvent::BlockPlace, &target);
    // Vanilla `WitherSkullBlock.checkSpawn` after placing it.
    check_wither_spawn(ctx.world, &target);
    item.decrement(1);
    DispenseResult::Success
}

fn spawn_mob(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    let Some(entity_type) = entity_type_from_spawn_egg_stack(item) else {
        return DispenseResult::Failure;
    };
    // EntityType.spawn with `tryMoveDown` unless the dispenser points up.
    let target = ctx.target();
    let y_offset = if ctx.facing == Facing::Up {
        0.0
    } else {
        spawn_y_offset(ctx.world, &target, entity_type, false)
    };
    let position = target.to_f64().add_raw(0.0, y_offset, 0.0);
    let mob = from_type(entity_type, position, ctx.world, Uuid::new_v4());
    let yaw = wrap_degrees(rng().random::<f32>() * 360.0);
    mob.get_entity().set_rotation(yaw, 0.0);
    // A dispenser has no acting player, matching vanilla's null `user` for this source.
    prepare_egg_mob(
        item,
        &mob,
        ctx.world,
        crate::entity::mob::spawn::EntitySpawnReason::Dispenser,
        None,
    );
    if !ctx
        .world
        .spawn_creature(mob.clone(), CreatureSpawnReason::DispenseEgg, None)
    {
        return DispenseResult::Failure;
    }
    if let Some(mob) = mob.get_mob() {
        mob.play_ambient_sound();
    }
    item.decrement(1);
    ctx.game_event(GameEvent::EntityPlace, ctx.position);
    DispenseResult::Success
}

fn spawn_tnt(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> DispenseResult {
    if !ctx.world.level_info.load().game_rules.tnt_explodes {
        return DispenseResult::Failure;
    }
    let target = ctx.target();
    let tnt = TNTEntity::primed(ctx.world, &target, TNTEntity::DEFAULT_FUSE, None);
    let position = tnt.get_entity().pos.load();
    ctx.world.spawn_entity(tnt);
    ctx.world
        .play_sound(Sound::EntityTntPrimed, SoundCategory::Blocks, &position);
    ctx.game_event(GameEvent::EntityPlace, &target);
    item.decrement(1);
    DispenseResult::Success
}

/// Vanilla `TransformBlockDispenseBehavior` with `BlockTransformer.transformBlock`.
fn transform_block(
    ctx: &DispenseContext<'_>,
    item: &mut ItemStack,
    transformer: &str,
) -> DispenseResult {
    let target = ctx.target();
    let (block, state_id) = ctx.world.get_block_and_state_id(&target);
    if transformer
        .strip_prefix("minecraft:")
        .unwrap_or(transformer)
        == "honeycomb"
    {
        if !try_wax_block(ctx.world, target, block) {
            return DispenseResult::Failure;
        }
        item.decrement(1);
        return DispenseResult::Success;
    }

    let Some(transformer) = pumpkin_data::block_transformer::get_block_transformer(transformer)
    else {
        return DispenseResult::Failure;
    };
    let face = ctx.facing.to_block_direction().opposite();
    let get_block = |dx: i8, dy: i8, dz: i8| {
        ctx.world.get_block(&target.offset(Vector3::new(
            i32::from(dx),
            i32::from(dy),
            i32::from(dz),
        )))
    };
    let Some(result) = transformer.transform(block, state_id, face, &get_block) else {
        return DispenseResult::Failure;
    };
    if let Some(table) = result
        .entry
        .loot
        .and_then(|loot| ctx.world.get_loot_table(loot))
    {
        let params = crate::world::loot::LootContextParameters {
            world: Some(ctx.world),
            position: Some(target.to_f64()),
            block_state: Some(BlockState::from_id(state_id)),
            tool: Some(item.clone()),
            ..Default::default()
        };
        for stack in crate::world::loot::generate_loot_from_handle(&table, 0, &params) {
            ctx.world.drop_stack(&target, stack);
        }
    }
    if item.get_max_stack_size() > 1 {
        item.decrement(1);
    } else {
        let _ = item.damage_item(i32::from(result.entry.item_damage_per_use));
    }
    ctx.world
        .set_block_state(&target, result.new_state_id, BlockFlags::NOTIFY_ALL);
    if let Some(sound) = result.entry.sound {
        ctx.world
            .play_block_sound(sound, SoundCategory::Blocks, target);
    }
    if let Some(particle) = result.entry.particle {
        ctx.world.sync_world_event(particle, target, 0);
    }
    ctx.game_event(GameEvent::BlockChange, &target);
    DispenseResult::Success
}

/// Vanilla `EquipDispenseBehavior`: the first living entity that can wear the item gets it.
fn equip(ctx: &DispenseContext<'_>, item: &mut ItemStack) -> bool {
    let (slot, allowed_entities, equip_sound) = {
        let Some(equippable) = item.get_data_component::<EquippableImpl>() else {
            return false;
        };
        if !equippable.dispensable {
            return false;
        }
        (
            equippable.slot,
            equippable.allowed_entities.clone(),
            equippable.equip_sound.clone(),
        )
    };

    let target_box = ctx.target_box();
    let players = ctx
        .world
        .get_players_at_box(&target_box)
        .into_iter()
        .map(|player| player as Arc<dyn EntityBase>);

    for entity in ctx
        .world
        .get_entities_at_box(&target_box)
        .into_iter()
        .chain(players)
    {
        let Some(living) = entity.get_living_entity() else {
            continue;
        };
        if !living.is_alive()
            || entity.is_spectator()
            || !is_allowed_entity(allowed_entities.as_ref(), entity.get_entity().entity_type)
            || entity.get_mob().is_some_and(|mob| {
                !mob.can_use_slot(slot) || !mob.can_dispenser_equip_into_slot(slot)
            })
        {
            continue;
        }

        let occupied = !living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(slot)
            .is_empty();
        if occupied {
            continue;
        }
        // Bukkit `BlockDispenseArmorEvent`.
        let mut event =
            crate::plugin::api::events::block::block_dispense_armor::BlockDispenseArmorEvent {
                block_pos: *ctx.position,
                world: ctx.world.clone(),
                target: entity.clone(),
                item: item.copy_with_count(1),
                cancelled: false,
            };
        if ctx.world.fire_plugin_event(&mut event) {
            return false;
        }

        let mut equipment = living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let stack = item.split(1);
        equipment.put(slot, stack.clone());
        drop(equipment);

        living.send_equipment_changes(&[(slot.clone(), stack)]);
        let pos = entity.get_entity().pos.load();
        ctx.world.emit_game_event(GameEvent::Equip.name(), pos);
        if let Some(mob) = entity.get_mob() {
            let mob_entity = mob.get_mob_entity();
            mob_entity.set_guaranteed_drop(slot);
            mob_entity
                .persistence_required
                .store(true, std::sync::atomic::Ordering::Relaxed);
            match (mob.get_equip_sound(slot), &equip_sound) {
                (_, None) => {}
                (Some(sound), _) => ctx.world.play_sound(sound, SoundCategory::Neutral, &pos),
                (None, Some(sound)) => {
                    ctx.world
                        .play_sound_event(sound, SoundCategory::Blocks, &pos);
                }
            }
        } else if let Some(sound) = &equip_sound {
            ctx.world
                .play_sound_event(sound, SoundCategory::Blocks, &pos);
        }

        return true;
    }

    false
}
