use crate::entity::projectile::owner::ProjectileOwner;
use std::sync::RwLock;

use crate::entity::area_effect_cloud::{AreaEffectCloudEntity, CloudSettings};
use crate::entity::projectile::splash_potion::{
    affect_entities_around, extinguish_fire_if_water_potion, potion_splash_events,
    rehydrate_axolotls_around,
};
use crate::item::potion::PotionContents;
use crate::{
    entity::{Entity, EntityBase, projectile::ThrownItemEntity},
    server::Server,
};
use pumpkin_data::data_component_impl::{PotionContentsImpl, PotionDurationScaleImpl};
use pumpkin_data::entity::EntityType;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

const GRAVITY: f64 = 0.05;

pub struct LingeringPotionEntity {
    pub thrown: ThrownItemEntity,
    pub item_stack: RwLock<ItemStack>,
}

impl LingeringPotionEntity {
    pub fn new(entity: Entity) -> Self {
        entity.set_velocity(Vector3::new(0.0, 0.1, 0.0));
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };

        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(
                1,
                &pumpkin_data::item::Item::LINGERING_POTION,
            )),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let thrown = ThrownItemEntity::new(entity, shooter, GRAVITY);
        thrown.entity.set_velocity(Vector3::new(0.0, 0.1, 0.0));
        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(
                1,
                &pumpkin_data::item::Item::LINGERING_POTION,
            )),
        }
    }

    pub fn set_item_stack(&self, item_stack: ItemStack) {
        let mut write = self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *write = item_stack;
    }
}

impl EntityBase for LingeringPotionEntity {
    fn projectile_item(&self) -> Option<ItemStack> {
        Some(
            self.item_stack
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }

    fn hurt_knockback_direction(&self, hurt: &Entity) -> Option<(f64, f64)> {
        super::knockback_away_from(self.get_entity(), hurt)
    }

    /// Vanilla `ThrowableItemProjectile.addAdditionalSaveData`.
    fn write_custom_nbt(&self, nbt: &mut pumpkin_nbt::compound::NbtCompound) {
        if let Some(item) = self.projectile_item().and_then(|stack| stack.to_nbt()) {
            nbt.put_compound("Item", item);
        }
    }

    fn read_custom_nbt(&self, nbt: &pumpkin_nbt::compound::NbtCompound) {
        if let Some(stack) = nbt
            .get_compound("Item")
            .and_then(ItemStack::read_item_stack)
        {
            self.set_item_stack(stack);
        }
    }

    fn get_projectile_owner(&self) -> Option<&ProjectileOwner> {
        Some(&self.thrown.owner)
    }

    fn init_data_tracker(&self) {
        let entity = self.get_entity();
        let stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        // Sync the item stack so the client renders the correct potion type
        entity.set_synced_data(
            pumpkin_data::tracked_data::lingering_potion::ITEM_STACK,
            pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer::from(stack.clone()),
        );
    }

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        self.thrown.process_tick(caller, server);
    }

    fn get_entity(&self) -> &Entity {
        self.thrown.get_entity()
    }

    fn get_living_entity(&self) -> Option<&crate::entity::living::LivingEntity> {
        None
    }
    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }

    fn on_hit(&self, hit: crate::entity::projectile::ProjectileHit) {
        let world = self.get_entity().world.load();
        let hit_pos = hit.hit_pos();

        // Read stored item stack and compute potion effects
        let stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();

        let owner = self.thrown.owner.get(&world);
        extinguish_fire_if_water_potion(&world, &hit, &stack, owner.as_deref());
        if !affect_entities_around(&world, self, &stack, owner.as_deref()) {
            return;
        }
        let entity = self.get_entity();
        rehydrate_axolotls_around(&world, &entity.bounding_box.load(), &stack, &[]);
        potion_splash_events(&world, entity, &stack);

        // Vanilla `ThrownLingeringPotion.onHitAsPotion`, only for potions with effects.
        if PotionContents::read_potion_effects(&stack).is_empty() {
            return;
        }
        if let Some(server) = world.server.upgrade() {
            let mut event = crate::plugin::api::events::entity::lingering_potion_splash::LingeringPotionSplashEvent::new(
                entity.entity_id,
                BlockPos::floored_v(hit_pos),
                stack.item.registry_key.to_string(),
            );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }

        let pos = match &hit {
            crate::entity::projectile::ProjectileHit::Entity { entity, .. } => {
                entity.get_entity().pos.load()
            }
            crate::entity::projectile::ProjectileHit::Block { .. } => entity.pos.load(),
        };
        let living_owner = owner
            .as_deref()
            .filter(|owner| owner.get_living_entity().is_some())
            .map(EntityBase::get_entity);
        let cloud = AreaEffectCloudEntity::with_settings(
            Entity::new(world.clone(), pos, &EntityType::AREA_EFFECT_CLOUD),
            living_owner,
            CloudSettings {
                potion_contents: stack
                    .get_data_component::<PotionContentsImpl>()
                    .cloned()
                    .unwrap_or_else(CloudSettings::no_potion),
                potion_duration_scale: stack
                    .get_data_component::<PotionDurationScaleImpl>()
                    .map_or(1.0, |component| component.scale),
                radius: 3.0,
                radius_on_use: -0.5,
                duration: 600,
                wait_time: 10,
                radius_per_tick: -3.0 / 600.0,
                ..CloudSettings::default()
            },
        );
        world.spawn_entity(cloud);
    }
}
