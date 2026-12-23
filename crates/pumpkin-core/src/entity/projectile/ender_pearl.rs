use crate::block::blocks::bubble_column;
use crate::entity::projectile::owner::ProjectileOwner;
use pumpkin_util::math::position::BlockPos;
use std::sync::atomic::Ordering;

use crate::entity::projectile::ProjectileHit;
use crate::{
    entity::{
        Entity, EntityBase, EntityType, mob::endermite::EndermiteEntity,
        projectile::ThrownItemEntity,
    },
    server::Server,
};
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::{EntityPose, EntityStatus};
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_protocol::bedrock::server::actor_event::ActorEventID;
use pumpkin_util::math::vector3::Vector3;

const GRAVITY: f64 = 0.03;
const ENDERMITE_SPAWN_CHANCE: f32 = 0.05;

pub struct EnderPearlEntity {
    pub thrown: ThrownItemEntity,
    /// The stack it was thrown as, which clients draw.
    pub item_stack: std::sync::RwLock<ItemStack>,
    /// Vanilla `ticketTimer`: ticks until the chunk ticket is renewed.
    ticket_timer: std::sync::atomic::AtomicI32,
}

/// Vanilla `TicketType.ENDER_PEARL`: its timeout and radius.
const TICKET_TICKS: i32 = 40;
const TICKET_RADIUS: i8 = 2;

impl EnderPearlEntity {
    fn default_stack() -> std::sync::RwLock<ItemStack> {
        std::sync::RwLock::new(ItemStack::new(1, &pumpkin_data::item::Item::ENDER_PEARL))
    }

    /// Sets the stack it was thrown as.
    pub fn set_item_stack(&self, item_stack: ItemStack) {
        *self
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = item_stack;
    }

    /// Whether the player who threw it is on the server, which saves it with that player.
    #[must_use]
    pub fn has_online_owner(&self) -> bool {
        self.get_owner_entity()
            .is_some_and(|owner| owner.get_player().is_some())
    }

    /// Vanilla `ServerPlayer.placeEnderPearlTicket`.
    pub fn place_ticket(&self) {
        let entity = self.get_entity();
        let chunk = BlockPos::floored_v(entity.pos.load()).chunk_position();
        entity
            .world
            .load()
            .add_timed_chunk_ticket(chunk, TICKET_RADIUS, TICKET_TICKS);
    }

    pub fn new(entity: Entity) -> Self {
        entity.set_velocity(Vector3::new(0.0, 0.1, 0.0));

        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };

        Self {
            thrown,
            item_stack: Self::default_stack(),
            ticket_timer: std::sync::atomic::AtomicI32::new(0),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let thrown = ThrownItemEntity::new(entity, shooter, GRAVITY);
        thrown.entity.set_velocity(Vector3::new(0.0, 0.1, 0.0));
        Self {
            thrown,
            item_stack: Self::default_stack(),
            ticket_timer: std::sync::atomic::AtomicI32::new(0),
        }
    }
}

impl EntityBase for EnderPearlEntity {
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
                pumpkin_data::tracked_data::ender_pearl::ITEM_STACK,
                pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer::from(stack),
            );
        }
    }

    /// Pearls take the regular entity push, not the projectile one.
    fn on_above_bubble_column(&self, drag_down: bool, pos: &BlockPos) {
        let entity = self.get_entity();
        bubble_column::push_entity(entity, drag_down, true);
        bubble_column::send_bubble_column_particles(&entity.world.load(), pos);
    }

    fn on_inside_bubble_column(&self, drag_down: bool) {
        bubble_column::push_entity(self.get_entity(), drag_down, false);
    }

    fn get_projectile_owner(&self) -> Option<&ProjectileOwner> {
        Some(&self.thrown.owner)
    }

    /// Vanilla `ThrownEnderpearl.canTeleport`: out of the End only once the owner saw the
    /// credits.
    fn can_teleport(&self, from: &crate::world::World, to: &crate::world::World) -> bool {
        let end_to_overworld = from.dimension == pumpkin_data::dimension::Dimension::THE_END
            && to.dimension == pumpkin_data::dimension::Dimension::OVERWORLD;
        if end_to_overworld
            && let Some(owner) = self.get_owner_entity()
            && let Some(player) = owner.get_player()
            && !player
                .seen_credits
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            return false;
        }
        true
    }

    fn tick(&self, caller: &dyn EntityBase, server: &Server) {
        let entity = self.get_entity();
        let chunk_before = BlockPos::floored_v(entity.pos.load()).chunk_position();
        // `ThrownEnderpearl.tick`: a dead player's pearls vanish with `ender_pearls_vanish_on_death`,
        // unless they won the game.
        if let Some(owner) = self.get_owner_entity()
            && let Some(player) = owner.get_player()
            && !player.living_entity.is_alive()
            && !player.won_game.load(Ordering::Relaxed)
            && player
                .world()
                .level_info
                .load()
                .game_rules
                .ender_pearls_vanish_on_death
        {
            self.get_entity().remove();
            return;
        }
        self.thrown.process_tick(caller, server);

        if entity.is_removed() {
            return;
        }
        // The pearl keeps its chunk loaded while its thrower is on the server, whose data it is
        // saved in.
        let chunk = BlockPos::floored_v(entity.pos.load()).chunk_position();
        let timer = self.ticket_timer.fetch_sub(1, Ordering::Relaxed) - 1;
        if (timer <= 0 || chunk != chunk_before)
            && let Some(owner) = self.get_owner_entity()
            && let Some(player) = owner.get_player()
            && let Some(pearl) = entity.world.load().get_entity_by_id(entity.entity_id)
        {
            player.register_ender_pearl(pearl);
            self.place_ticket();
            self.ticket_timer.store(TICKET_TICKS - 1, Ordering::Relaxed);
        }
    }

    fn write_custom_nbt(&self, nbt: &mut NbtCompound) {
        if let Some(item) = self.projectile_item().and_then(|stack| stack.to_nbt()) {
            nbt.put("Item", NbtTag::Compound(item));
        }
    }

    fn read_custom_nbt(&self, nbt: &NbtCompound) {
        if let Some(stack) = nbt
            .get_compound("Item")
            .and_then(ItemStack::read_item_stack)
        {
            self.set_item_stack(stack);
        }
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

    fn on_hit(&self, hit: ProjectileHit) {
        let entity = self.get_entity();
        let world = entity.world.load();

        let attacker = self.get_owner_entity();

        let teleport_pos = entity.last_pos.load();

        // Like vanilla, a zero hit from the pearl, credited to its thrower if any.
        if let ProjectileHit::Entity {
            entity: hit_entity,
            hit_pos,
            ..
        } = &hit
        {
            hit_entity.damage_with_context(
                &**hit_entity,
                0.0,
                DamageType::THROWN,
                Some(*hit_pos),
                Some(self),
                attacker.as_deref(),
            );
        }

        if let Some(owner) = attacker
            && owner.get_entity().is_alive()
            && owner.get_living_entity().is_none_or(|living| {
                living.health.load() > 0.0 && owner.get_entity().pose.load() != EntityPose::Sleeping
            })
        {
            let is_player = owner.get_player().is_some();
            if is_player {
                let should_spawn_endermite = rand::random::<f32>() < ENDERMITE_SPAWN_CHANCE;
                if world.should_spawn_monsters() && should_spawn_endermite {
                    let entity = Entity::new(
                        world.clone(),
                        owner.get_entity().pos.load(),
                        &EntityType::ENDERMITE,
                    );
                    entity.set_rotation(
                        owner.get_entity().yaw.load(),
                        owner.get_entity().pitch.load(),
                    );
                    let endermite = EndermiteEntity::new(entity);
                    world.spawn_entity(endermite);
                }
            }

            if entity.portal_cooldown.load(Ordering::Relaxed) > 0 {
                let owner = owner.get_entity();
                owner
                    .portal_cooldown
                    .store(owner.default_portal_cooldown(), Ordering::Relaxed);
            }
            // In vanilla, teleport handles everything including sound
            owner.teleport(
                teleport_pos,
                Some(owner.get_entity().yaw.load()),
                Some(owner.get_entity().pitch.load()),
                world.clone(),
            );

            // Play teleport sound at new position
            world.play_sound(
                Sound::EntityPlayerTeleport,
                SoundCategory::Players,
                &teleport_pos,
            );

            if let Some(living) = owner.get_living_entity() {
                living.fall_distance.store(0.0);
                living.reset_current_impulse_context();
            }
            if is_player {
                owner.damage(
                    owner.as_ref(),
                    5.0,
                    pumpkin_data::damage::DamageType::ENDER_PEARL,
                );
            }
        }

        world.send_entity_status(entity, EntityStatus::Death, ActorEventID::Death);
    }
}
