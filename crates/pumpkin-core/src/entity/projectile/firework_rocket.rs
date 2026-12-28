use crate::entity::projectile::owner::ProjectileOwner;
use crate::entity::projectile::{
    ProjectileHit, get_hit_result_on_move_vector, hit_target_or_deflect_self, update_rotation,
};
use crate::{
    entity::{Entity, EntityBase, projectile::ThrownItemEntity},
    server::Server,
    world::World,
};
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::FireworksImpl;
use pumpkin_data::entity::EntityStatus;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::bedrock::server::actor_event::ActorEventID;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_protocol::codec::optional_int::OptionalInt;
use pumpkin_util::{
    math::vector3::Vector3,
    random::{RandomGenerator, RandomImpl, get_seed, xoroshiro128::Xoroshiro},
};
use pumpkin_world::clip::{ClipBlock, ClipContext, ClipFluid};
use std::sync::{
    RwLock,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

const GRAVITY: f64 = 0.0;

pub struct FireworkRocketEntity {
    pub entity: ThrownItemEntity,
    life: AtomicU32,
    life_time: AtomicU32,
    item_stack: RwLock<ItemStack>,
    attached_to_entity: Option<i32>,
    shot_at_angle: AtomicBool,
}

impl FireworkRocketEntity {
    fn compute_lifetime(stack: &ItemStack, random: &mut RandomGenerator) -> u32 {
        let flight_count = 1 + stack
            .get_data_component::<FireworksImpl>()
            .map_or(0, |fw| fw.flight_duration.max(0) as u32);
        10 * flight_count + random.next_bounded_i32(6) as u32 + random.next_bounded_i32(7) as u32
    }

    /// Not launched by anything: it doesn't move, and its time is already up.
    pub fn new(entity: Entity) -> Self {
        let rocket = Self::new_with_stack(entity, ItemStack::new(1, &Item::FIREWORK_ROCKET));
        rocket.get_entity().set_velocity(Vector3::default());
        rocket.life_time.store(0, Ordering::Relaxed);
        rocket
    }

    pub fn new_with_stack(entity: Entity, stack: ItemStack) -> Self {
        let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(get_seed()));
        let life_time = Self::compute_lifetime(&stack, &mut random);

        entity.set_velocity(Vector3::new(
            random.next_triangular(0.0, 0.002_297),
            0.05,
            random.next_triangular(0.0, 0.002_297),
        ));
        Self {
            entity: ThrownItemEntity {
                entity,
                owner: ProjectileOwner::none(),
                gravity: GRAVITY,
            },
            life: 0.into(),
            life_time: life_time.into(),
            item_stack: RwLock::new(stack),
            attached_to_entity: None,
            shot_at_angle: AtomicBool::new(false),
        }
    }

    pub fn new_with_owner(entity: Entity, owner: &Entity, stack: ItemStack) -> Self {
        let mut rocket = Self::new_with_stack(entity, stack);
        rocket.entity.owner = ProjectileOwner::new(Some(owner));
        rocket
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        Self::new_shot_with_stack(entity, shooter, ItemStack::new(1, &Item::FIREWORK_ROCKET))
    }

    pub fn new_shot_with_stack(entity: Entity, shooter: &Entity, stack: ItemStack) -> Self {
        let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(get_seed()));
        let life_time = Self::compute_lifetime(&stack, &mut random);

        let thrown = ThrownItemEntity::owned(entity, shooter, GRAVITY);
        thrown.entity.set_velocity(Vector3::new(
            random.next_triangular(0.0, 0.002_297),
            0.05,
            random.next_triangular(0.0, 0.002_297),
        ));

        Self {
            entity: thrown,
            life: 0.into(),
            life_time: life_time.into(),
            item_stack: RwLock::new(stack),
            attached_to_entity: Some(shooter.entity_id),
            shot_at_angle: AtomicBool::new(false),
        }
    }

    pub fn new_shot_at_angle(entity: Entity, shooter: &Entity, stack: ItemStack) -> Self {
        let mut random = RandomGenerator::Xoroshiro(Xoroshiro::from_seed(get_seed()));
        let life_time = Self::compute_lifetime(&stack, &mut random);

        let thrown = ThrownItemEntity::owned(entity, shooter, GRAVITY);
        Self {
            entity: thrown,
            life: 0.into(),
            life_time: life_time.into(),
            item_stack: RwLock::new(stack),
            attached_to_entity: None,
            shot_at_angle: AtomicBool::new(true),
        }
    }

    pub fn set_shot_at_angle(&self, shot_at_angle: bool) {
        self.shot_at_angle.store(shot_at_angle, Ordering::Relaxed);
    }

    pub fn explode_and_remove(&self, world: &World) {
        let entity = self.get_entity();
        if let Some(server) = world.server.upgrade() {
            let mut event =
                crate::plugin::api::events::entity::firework_explode::FireworkExplodeEvent {
                    entity_id: entity.entity_id,
                    cancelled: false,
                };
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                return;
            }
        }
        world.send_entity_status(
            entity,
            EntityStatus::FireworksExplode,
            ActorEventID::FireworksExplode,
        );
        // Vanilla `explode`: heard with the owner as source
        let owner = self.entity.owner.get(world);
        world.emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::Explode.name(),
            entity.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: owner.as_deref(),
            },
        );
        self.deal_explosion_damage(world);

        entity.remove();
    }

    fn explosion_count(&self) -> usize {
        self.item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_data_component::<FireworksImpl>()
            .map_or(0, |fireworks| fireworks.explosions.len())
    }

    /// Vanilla `isAttachedToEntity`: pulls a gliding `shooter` along and stays in its hand.
    fn follow(&self, shooter: &dyn EntityBase, world: &World) {
        let entity = self.get_entity();
        let base = shooter.get_entity();
        let mut hand = Vector3::default();
        if base.is_fall_flying() {
            if !self.boost_cancelled(world) {
                let look = base.rotation().to_f64();
                // Boost from the client motion, the server doesn't simulate player flight
                let motion = base.known_movement();
                base.set_velocity(motion + (look * 0.1 + (look * 1.5 - motion) * 0.5));
            }
            if let Some(player) = shooter.get_player() {
                hand = Self::hand_offset(player);
            }
        }
        entity.set_pos(base.pos.load() + hand);
        entity.set_velocity(base.velocity.load());
    }

    fn boost_cancelled(&self, world: &World) -> bool {
        let Some(player) = self.entity.owner.get_player(world) else {
            return false;
        };
        let Some(server) = world.server.upgrade() else {
            return false;
        };
        let mut event =
            crate::plugin::api::events::player::player_elytra_boost::PlayerElytraBoostEvent {
                player,
                firework_id: self.get_entity().entity_id,
                cancelled: false,
            };
        server.plugin_manager.fire_blocking(&server, &mut event);
        event.cancelled
    }

    /// Vanilla `getHandHoldingItemAngle(FIREWORK_ROCKET)`
    fn hand_offset(player: &crate::entity::player::Player) -> Vector3<f64> {
        let is_rocket = |stack: &ItemStack| stack.item.id == Item::FIREWORK_ROCKET.id;
        let inventory = player.inventory();
        let only_off_hand =
            is_rocket(&inventory.off_hand_item()) && !is_rocket(&inventory.held_item());
        let right_handed = player.config.load().main_hand == pumpkin_util::Hand::Right;
        let side = if right_handed == only_off_hand {
            -80.0
        } else {
            80.0
        };
        let yaw = -(player.get_entity().yaw.load() + side).to_radians();
        Vector3::new(f64::from(yaw.sin()), 0.0, f64::from(yaw.cos())) * 0.5
    }

    fn deal_explosion_damage(&self, world: &World) {
        let explosion_count = self.explosion_count();
        if explosion_count == 0 {
            return;
        }

        let damage_amount = 5.0 + (explosion_count as f32) * 2.0;
        let entity = self.get_entity();
        let owner = self.entity.owner.get(world);

        if let Some(attached_id) = self.attached_to_entity
            && let Some(attached) = world.get_entity_by_id(attached_id)
        {
            let _ = attached.damage_with_context(
                attached.as_ref(),
                damage_amount,
                DamageType::FIREWORKS,
                Some(entity.pos.load()),
                Some(self),
                owner.as_deref(),
            );
        }

        let rocket_pos = entity.pos.load();
        let search_box = entity.bounding_box.load().expand(5.0, 5.0, 5.0);
        let mut targets = world.get_entities_at_box(&search_box);
        for player in world.get_players_at_box(&search_box) {
            targets.push(player as std::sync::Arc<dyn EntityBase>);
        }

        for target in targets {
            let target_entity = target.get_entity();
            if target_entity.entity_id == entity.entity_id
                || Some(target_entity.entity_id) == self.attached_to_entity
                || target.get_living_entity().is_none()
            {
                continue;
            }
            let target_pos = target_entity.pos.load();
            let dist_sq = rocket_pos.squared_distance_to_vec(&target_pos);
            if dist_sq > 25.0 {
                continue;
            }
            // Vanilla: the feet or the middle in sight, through no collision shape.
            let sees = |height: f64| {
                let to = Vector3::new(target_pos.x, target_entity.get_y(height), target_pos.z);
                !world
                    .clip(&ClipContext::new(
                        rocket_pos,
                        to,
                        ClipBlock::Collider,
                        ClipFluid::None,
                    ))
                    .is_hit()
            };
            if !sees(0.0) && !sees(0.5) {
                continue;
            }
            let dist = dist_sq.sqrt();
            let damage = damage_amount * ((5.0 - dist) / 5.0).max(0.0).sqrt() as f32;
            if damage > 0.0 {
                let _ = target.damage_with_context(
                    target.as_ref(),
                    damage,
                    DamageType::FIREWORKS,
                    Some(rocket_pos),
                    Some(self),
                    owner.as_deref(),
                );
            }
        }
    }
}

impl EntityBase for FireworkRocketEntity {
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

    fn get_projectile_owner(&self) -> Option<&ProjectileOwner> {
        Some(&self.entity.owner)
    }

    fn init_data_tracker(&self) {
        let entity = self.get_entity();
        let stack = self
            .item_stack
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        entity.set_synced_data(
            pumpkin_data::tracked_data::firework_rocket::ID_FIREWORKS_ITEM,
            ItemStackSerializer::from(stack),
        );
        if let Some(attached_id) = self.attached_to_entity {
            entity.set_synced_data(
                pumpkin_data::tracked_data::firework_rocket::ATTACHED_TO_TARGET,
                OptionalInt(Some(attached_id)),
            );
        }
        if self.shot_at_angle.load(Ordering::Relaxed) {
            entity.set_synced_data(
                pumpkin_data::tracked_data::firework_rocket::SHOT_AT_ANGLE,
                true,
            );
        }
    }

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        let entity = self.get_entity();
        self.entity.owner.tick(entity);
        entity.tick(caller, server);
        if entity.is_removed() {
            return;
        }
        let world = entity.world.load();
        let find_hit = || {
            get_hit_result_on_move_vector(
                caller,
                |other| self.entity.can_hit_entity(&world, other),
                ClipBlock::Collider,
            )
        };
        let hit = if self.attached_to_entity.is_some() {
            if let Some(shooter) = self
                .attached_to_entity
                .and_then(|shooter| world.get_entity_by_id(shooter))
            {
                self.follow(shooter.as_ref(), &world);
            }
            find_hit()
        } else {
            let mut movement = entity.velocity.load();
            if !self.shot_at_angle.load(Ordering::Relaxed) {
                let acceleration = if entity.horizontal_collision.load(Ordering::Relaxed) {
                    1.0
                } else {
                    1.15
                };
                movement = movement
                    .multiply(acceleration, 1.0, acceleration)
                    .add_raw(0.0, 0.04, 0.0);
                entity.set_velocity(movement);
            }
            let hit = find_hit();
            entity.move_entity(caller, movement);
            entity.tick_block_collisions(caller);
            entity.set_velocity(movement);
            hit
        };
        if let Some(hit) = hit
            && !entity.no_physics.load(Ordering::Relaxed)
            && entity.is_alive()
        {
            hit_target_or_deflect_self(caller, hit, server);
            entity.velocity_dirty.store(true, Ordering::Relaxed);
        }
        update_rotation(entity, false);
        let life = self.life.fetch_add(1, Ordering::Relaxed);
        if life == 0 && !entity.silent.load(Ordering::Relaxed) {
            world.play_sound_fine(
                Sound::EntityFireworkRocketLaunch,
                SoundCategory::Ambient,
                &entity.pos.load(),
                3.0,
                1.0,
            );
        }
        if life + 1 > self.life_time.load(Ordering::Relaxed) && !entity.is_removed() {
            self.explode_and_remove(&world);
        }
    }

    fn get_entity(&self) -> &crate::entity::Entity {
        &self.entity.entity
    }

    fn get_living_entity(&self) -> Option<&crate::entity::living::LivingEntity> {
        None
    }

    fn cast_any(&self) -> &dyn std::any::Any {
        self
    }

    fn on_hit(&self, hit: crate::entity::projectile::ProjectileHit) {
        let world = self.get_entity().world.load_full();
        if let ProjectileHit::Block { pos, .. } = &hit {
            let (block, state) = world.get_block_and_state(pos);
            if let Some(server) = world.server.upgrade() {
                world.block_registry.on_entity_collision(
                    block,
                    &world,
                    self,
                    pos,
                    state,
                    &server,
                    // Vanilla `InsideBlockEffectApplier.NOOP`
                    &crate::entity::inside_effects::InsideBlockEffects::default(),
                );
            }
            // A plain rocket just stays until its time is up.
            if self.explosion_count() == 0 {
                return;
            }
        }
        self.explode_and_remove(&world);
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        nbt.put_int("Life", self.life.load(Ordering::Relaxed) as i32);
        nbt.put_int("LifeTime", self.life_time.load(Ordering::Relaxed) as i32);
        if let Some(item) = self.projectile_item().and_then(|item| item.to_nbt()) {
            nbt.put_compound("FireworksItem", item);
        }
        nbt.put_bool("ShotAtAngle", self.shot_at_angle.load(Ordering::Relaxed));
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        let ticks = |key: &str| nbt.get_int(key).unwrap_or(0).max(0) as u32;
        self.life.store(ticks("Life"), Ordering::Relaxed);
        self.life_time.store(ticks("LifeTime"), Ordering::Relaxed);
        *self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = nbt
            .get_compound("FireworksItem")
            .and_then(ItemStack::read_item_stack)
            .unwrap_or_else(|| ItemStack::new(1, &Item::FIREWORK_ROCKET));
        self.set_shot_at_angle(nbt.get_bool("ShotAtAngle").unwrap_or(false));
    }
}
