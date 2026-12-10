use std::sync::{
    Arc, Mutex,
    atomic::{AtomicI64, Ordering},
};

use pumpkin_data::{
    BlockDirection,
    damage::DamageType,
    entity::EntityType,
    game_event::GameEvent,
    item_stack::ItemStack,
    sound::{Sound, SoundCategory},
    tracked_data,
    world::WorldEvent,
};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_util::math::vector3::Vector3;

use crate::block::blocks::redstone::dispense_behavior::{
    DispenseBehavior, ShootProjectile, shoot_projectile,
};
use rand::RngExt;

use crate::{
    entity::{Entity, EntityBase, item::ItemEntity, living::LivingEntity},
    server::Server,
    world::{World, game_event::GameEventContext},
};

const SPAWN_ITEM_DELAY_MIN: i64 = 60;
const SPAWN_ITEM_DELAY_MAX: i64 = 120;
const TAG_SPAWN_ITEM_AFTER_TICKS: &str = "spawn_item_after_ticks";
const TAG_ITEM: &str = "item";
pub const TICKS_BEFORE_ABOUT_TO_SPAWN_SOUND: i64 = 36;

pub struct OminousItemSpawnerEntity {
    pub entity: Entity,
    item_stack: Mutex<ItemStack>,
    spawn_item_after_ticks: AtomicI64,
}

impl OminousItemSpawnerEntity {
    #[must_use]
    pub fn new(entity: Entity) -> Arc<Self> {
        entity.no_physics.store(true, Ordering::Relaxed);
        Arc::new(Self {
            entity,
            item_stack: Mutex::new(ItemStack::EMPTY.clone()),
            spawn_item_after_ticks: AtomicI64::new(0),
        })
    }

    #[must_use]
    pub fn create(world: Arc<World>, pos: Vector3<f64>, item: ItemStack) -> Arc<Self> {
        let entity = Entity::new(world, pos, &EntityType::OMINOUS_ITEM_SPAWNER);
        let spawner = Self::new(entity);
        let delay = rand::rng().random_range(SPAWN_ITEM_DELAY_MIN..=SPAWN_ITEM_DELAY_MAX);
        spawner
            .spawn_item_after_ticks
            .store(delay, Ordering::Relaxed);
        spawner.set_item(item);
        spawner
    }

    #[must_use]
    pub fn get_item(&self) -> ItemStack {
        self.item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn set_item(&self, item: ItemStack) {
        self.entity.set_synced_data(
            tracked_data::ominous_item_spawner::DATA_ITEM,
            ItemStackSerializer::from(item.clone()),
        );
        *self
            .item_stack
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = item;
    }

    fn spawn_item(&self) {
        let item = self.get_item();
        if item.is_empty() {
            return;
        }

        let world = self.entity.world.load();
        let pos = self.entity.pos.load();
        let spawned_entity = self
            .spawn_projectile(&world, pos, &item)
            .unwrap_or_else(|| {
                let item_entity = Arc::new(ItemEntity::new(
                    Entity::new(world.clone(), pos, &EntityType::ITEM),
                    item,
                ));
                world.spawn_entity(item_entity.clone());
                item_entity as Arc<dyn EntityBase>
            });

        world.sync_world_event(
            WorldEvent::ParticlesTrialSpawnerSpawnItem,
            self.entity.block_pos.load(),
            1,
        );
        world.emit_game_event_with_context(
            GameEvent::EntityPlace.name(),
            pos,
            &GameEventContext {
                source_entity: Some(spawned_entity.as_ref()),
            },
        );
        self.set_item(ItemStack::EMPTY.clone());
    }

    /// Vanilla `OminousItemSpawner.spawnProjectile`: shoots down with the item's first
    /// `shoot_projectile` behaviour (or the default one) and `this` as owner.
    fn spawn_projectile(
        &self,
        world: &Arc<World>,
        pos: Vector3<f64>,
        item: &ItemStack,
    ) -> Option<Arc<dyn EntityBase>> {
        let shot = DispenseBehavior::for_item(world, item)
            .into_iter()
            .find_map(|behavior| match behavior {
                DispenseBehavior::ShootProjectile(shot) => Some(shot),
                _ => None,
            })
            .unwrap_or(ShootProjectile::DEFAULT);
        let projectile = shoot_projectile(
            world,
            pos,
            item,
            BlockDirection::Down,
            Some(&self.entity),
            shot.power,
            shot.uncertainty,
        )?;
        if let Some(sound) = &shot.sound {
            sound.play(world, &pos, SoundCategory::Neutral);
        }
        Some(projectile)
    }
}

impl EntityBase for OminousItemSpawnerEntity {
    fn init_data_tracker(&self) {
        let item = self.get_item();
        if !item.is_empty() {
            self.entity.set_synced_data(
                tracked_data::ominous_item_spawner::DATA_ITEM,
                ItemStackSerializer::from(item),
            );
        }
    }

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        self.entity.tick(caller, server);
        if self.entity.is_removed() {
            return;
        }

        let tick_count = i64::from(self.entity.tick_count.load(Ordering::Relaxed));
        let spawn_after = self.spawn_item_after_ticks.load(Ordering::Relaxed);
        if tick_count == spawn_after - TICKS_BEFORE_ABOUT_TO_SPAWN_SOUND {
            let world = self.entity.world.load();
            world.play_sound(
                Sound::BlockTrialSpawnerAboutToSpawnItem,
                SoundCategory::Neutral,
                &self.entity.block_pos.load().to_centered_f64(),
            );
        }

        if tick_count >= spawn_after {
            self.spawn_item();
            self.entity.remove();
        }
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        if let Some(item_nbt) = self.get_item().to_nbt() {
            nbt.put_compound(TAG_ITEM, item_nbt);
        }
        nbt.put_long(
            TAG_SPAWN_ITEM_AFTER_TICKS,
            self.spawn_item_after_ticks.load(Ordering::Relaxed),
        );
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        let item = nbt
            .get_compound(TAG_ITEM)
            .and_then(ItemStack::read_item_stack)
            .unwrap_or_else(|| ItemStack::EMPTY.clone());
        self.set_item(item);

        let ticks = nbt
            .get_long(TAG_SPAWN_ITEM_AFTER_TICKS)
            .or_else(|| nbt.get_int(TAG_SPAWN_ITEM_AFTER_TICKS).map(i64::from))
            .unwrap_or(0);
        self.spawn_item_after_ticks.store(ticks, Ordering::Relaxed);
    }

    fn is_ignoring_block_triggers(&self) -> bool {
        true
    }

    fn is_pushed_by_fluids(&self) -> bool {
        false
    }

    fn is_immune_to_explosion(&self) -> bool {
        true
    }

    fn damage_with_context(
        &self,
        _caller: &dyn EntityBase,
        _amount: f32,
        _damage_type: DamageType,
        _position: Option<Vector3<f64>>,
        _source: Option<&dyn EntityBase>,
        _cause: Option<&dyn EntityBase>,
    ) -> bool {
        false
    }

    fn get_entity(&self) -> &Entity {
        &self.entity
    }

    fn get_living_entity(&self) -> Option<&LivingEntity> {
        None
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}
