use crate::entity::projectile::ProjectileHit;
use crate::entity::projectile::owner::ProjectileOwner;
use crate::{
    entity::{Entity, EntityBase, projectile::ThrownItemEntity},
    server::Server,
};
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityStatus;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_protocol::bedrock::server::actor_event::ActorEventID;
use rand::RngExt;

const GRAVITY: f64 = 0.03;
/// Vanilla `IceBall.BASE_DAMAGE`.
const BASE_DAMAGE: f32 = 1.3;

/// Vanilla 26.4 `IceBall` (a `ThrowableBallProjectile`): damage grows with its speed.
pub struct IceBallEntity {
    pub thrown: ThrownItemEntity,
    /// The stack it was thrown as, which clients draw.
    pub item_stack: std::sync::RwLock<ItemStack>,
}

impl IceBallEntity {
    fn default_stack() -> std::sync::RwLock<ItemStack> {
        std::sync::RwLock::new(ItemStack::new(1, &pumpkin_data::item::Item::ICE_BALL))
    }

    /// Sets the stack it was thrown as.
    pub fn set_item_stack(&self, item_stack: ItemStack) {
        *self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = item_stack;
    }

    pub fn new(entity: Entity) -> Self {
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };
        Self {
            thrown,
            item_stack: Self::default_stack(),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        Self {
            thrown: ThrownItemEntity::new(entity, shooter, GRAVITY),
            item_stack: Self::default_stack(),
        }
    }

    /// Vanilla `IceBall.getDamage`: `ceil(clamp(speed * 1.3, 0, MAX_INT))`.
    fn damage(&self) -> f32 {
        #[expect(clippy::cast_possible_truncation, reason = "vanilla casts to float")]
        let speed = self.get_entity().velocity.load().length() as f32;
        (speed * BASE_DAMAGE).clamp(0.0, 2.147_483_6E9).ceil()
    }
}

impl EntityBase for IceBallEntity {
    fn projectile_item(&self) -> Option<ItemStack> {
        Some(
            self.item_stack
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone(),
        )
    }

    fn init_data_tracker(&self) {
        if let Some(stack) = self.projectile_item() {
            self.get_entity().set_synced_data(
                pumpkin_data::tracked_data::ice_ball::ITEM_STACK,
                pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer::from(stack),
            );
        }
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

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        self.thrown.process_tick(caller, server);
    }

    fn get_entity(&self) -> &Entity {
        self.thrown.get_entity()
    }

    fn get_living_entity(&self) -> Option<&crate::entity::living::LivingEntity> {
        None
    }

    /// Vanilla `ThrowableBallProjectile.getWeaponItem`.
    fn weapon_item(&self) -> Option<ItemStack> {
        self.projectile_item()
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Vanilla `ThrowableBallProjectile.onHitEntity` / `onHit`.
    fn on_hit(&self, hit: ProjectileHit) {
        let world = self.get_entity().world.load();
        let hit_location = match &hit {
            ProjectileHit::Block { hit_pos, .. } | ProjectileHit::Entity { hit_pos, .. } => {
                *hit_pos
            }
        };
        if let ProjectileHit::Entity {
            ref entity,
            hit_pos,
            ..
        } = hit
        {
            let owner = self.thrown.owner.get(&world);
            let damage = self.damage();
            let hurt = entity.damage_with_context(
                entity.as_ref(),
                damage,
                DamageType::THROWN,
                Some(hit_pos),
                Some(self),
                owner.as_deref(),
            );
            if hurt
                && damage > 0.0
                && entity.get_living_entity().is_some()
                && let Some(weapon) = self.weapon_item()
            {
                crate::enchantment::EnchantmentHelper::on_projectile_post_attack(
                    &world,
                    self.get_entity(),
                    owner.as_deref(),
                    entity.as_ref(),
                    &weapon,
                    DamageType::THROWN,
                );
            }
        }
        world.send_entity_status(self.get_entity(), EntityStatus::Death, ActorEventID::Death);
        if !self.get_entity().is_silent() {
            let pitch = 0.4 / rand::rng().random::<f32>().mul_add(0.4, 0.8);
            world.play_sound_fine(
                Sound::EntityIceBallBreak,
                SoundCategory::Neutral,
                &hit_location,
                0.5,
                pitch,
            );
        }
    }
}
