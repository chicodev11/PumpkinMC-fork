use crate::entity::projectile::owner::ProjectileOwner;
use pumpkin_data::damage::DamageType;
use std::sync::RwLock;

use crate::plugin::player::egg_throw::PlayerEggThrowEvent;
use crate::{
    entity::{Entity, EntityBase, projectile::ThrownItemEntity, r#type::from_type},
    server::Server,
};
use pumpkin_data::entity::{EntityStatus, EntityType};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_protocol::bedrock::server::actor_event::ActorEventID;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_util::math::boundingbox::EntityDimensions;
use uuid::Uuid;

const MAX_EGG_HATCH_EVENT_SPAWNS: usize = 16;
const GRAVITY: f64 = 0.03;
/// Vanilla `ThrownEgg.ZERO_SIZED_DIMENSIONS`.
const ZERO_SIZED_DIMENSIONS: EntityDimensions = EntityDimensions {
    width: 0.0,
    height: 0.0,
    eye_height: 0.0,
};

pub struct EggEntity {
    pub thrown: ThrownItemEntity,
    pub item_stack: RwLock<ItemStack>,
}

impl EggEntity {
    pub fn new(entity: Entity) -> Self {
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };

        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &Item::EGG)),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let thrown = ThrownItemEntity::new(entity, shooter, GRAVITY);

        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &Item::EGG)),
        }
    }

    /// Set the item stack shown by this thrown egg
    pub fn set_item_stack(&self, item_stack: ItemStack) {
        let mut write = self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *write = item_stack;
    }
}

impl EntityBase for EggEntity {
    fn projectile_item(&self) -> Option<ItemStack> {
        Some(
            self.item_stack
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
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

        // Sync the item stack so the client renders the correct color/variant
        entity.set_synced_data(
            pumpkin_data::tracked_data::egg::ITEM_STACK,
            ItemStackSerializer::from(stack.clone()),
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
    fn on_hit(&self, hit: crate::entity::projectile::ProjectileHit) {
        let world = self.get_entity().world.load();
        let hit_pos = hit.hit_pos();

        if let crate::entity::projectile::ProjectileHit::Entity { ref entity, .. } = hit {
            let owner = self.thrown.owner.get(&world);
            entity.damage_with_context(
                entity.as_ref(),
                0.0,
                DamageType::THROWN,
                Some(hit_pos),
                Some(self),
                owner.as_deref(),
            );
        }

        // Decide spawn count per probabilities:
        // r == 0 -> spawn 4 (1/256)
        // r in 1..31 -> spawn 1 (31/256)
        // else -> 0
        let r: u8 = rand::random(); // 0..=255
        let mut to_spawn = if r == 0 { 4usize } else { usize::from(r < 32) };
        let mut hatching = to_spawn > 0;
        let mut hatching_type: &'static EntityType = &EntityType::CHICKEN;

        let entity_uuid = self.get_entity().entity_uuid;
        let variant_name = {
            let stack = self
                .item_stack
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            stack
                .get_data_component::<pumpkin_data::data_component_impl::ChickenVariantImpl>()
                .map(|comp| comp.value.clone())
        };

        if let Some(player) = self.thrown.owner.get_player(&world)
            && let Some(server) = world.server.upgrade()
        {
            let mut event = PlayerEggThrowEvent::new(
                player,
                entity_uuid,
                hatching,
                to_spawn as u8,
                hatching_type,
            );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                hatching = false;
            } else {
                hatching = event.hatching;
                to_spawn = (event.num_hatches as usize).min(MAX_EGG_HATCH_EVENT_SPAWNS);
                hatching_type = event.hatching_type;
            }
        }

        // Paper `ThrownEggHatchEvent`, for every egg
        if let Some(event) = world
            .get_entity_by_id(self.get_entity().entity_id)
            .and_then(|egg| {
                world.plugin_event(|| {
                    crate::plugin::api::events::entity::thrown_egg_hatch::ThrownEggHatchEvent {
                        egg,
                        hatching,
                        num_hatches: i32::try_from(to_spawn).unwrap_or(i32::MAX),
                        hatching_type: format!("minecraft:{}", hatching_type.resource_name),
                    }
                })
            })
        {
            hatching = event.hatching;
            to_spawn = usize::try_from(event.num_hatches)
                .unwrap_or(0)
                .min(MAX_EGG_HATCH_EVENT_SPAWNS);
        }

        if hatching && to_spawn > 0 {
            let egg = self.get_entity();
            for _ in 0..to_spawn {
                let mob = from_type(hatching_type, egg.pos.load(), &world, Uuid::new_v4());
                let new_entity = mob.get_entity();
                new_entity.set_rotation(egg.yaw.load(), 0.0);
                if let Some(mob) = mob.get_mob() {
                    mob.spawn_as_baby();
                }
                if let Some(name) = &variant_name {
                    mob.set_variant_name(name);
                }
                // No room for it: the rest don't hatch either.
                if !new_entity
                    .fudge_position_after_size_change_of(mob.as_ref(), ZERO_SIZED_DIMENSIONS)
                {
                    break;
                }

                world.spawn_entity(mob);
            }
        }
        // The client shows the egg breaking.
        world.send_entity_status(self.get_entity(), EntityStatus::Death, ActorEventID::Death);
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }
}
