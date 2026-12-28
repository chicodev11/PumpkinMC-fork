use crate::entity::boss::ender_dragon::part::EnderDragonPart;
use crate::entity::mob::Mob;
use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::enchantment::EnchantmentHelper;
use crate::entity::combat;
use crate::entity::living::LivingEntity;
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase};
use crate::item::{ItemBehaviour, ItemMetadata};
use crate::server::Server;
use crate::world::World;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::{
    AttackRangeImpl, AttributeModifiersImpl, DamageTypeImpl, EquipmentSlot, KineticWeaponImpl,
    Operation, PiercingWeaponImpl,
};
use pumpkin_data::entity::{EntityStatus, EntityType};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::SoundCategory;
use pumpkin_data::tag;
use pumpkin_data::tag::Taggable;
use pumpkin_protocol::bedrock::server::actor_event::ActorEventID;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::{GameMode, Hand};

pub struct SpearItem;

impl ItemMetadata for SpearItem {
    fn ids() -> Box<[u16]> {
        tag::Item::MINECRAFT_SPEARS.built_in_ids().into()
    }
}

impl ItemBehaviour for SpearItem {
    fn normal_use_with_hand(
        &self,
        _item: &Item,
        player: &Player,
        _yaw: f32,
        _pitch: f32,
        hand: Hand,
    ) {
        if player
            .living_entity
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
        {
            return;
        }

        let inventory = player.inventory();
        let stack = inventory.get_stack_in_hand(hand);
        let sound = stack
            .get_data_component::<KineticWeaponImpl>()
            .and_then(|weapon| weapon.sound.clone());
        player
            .living_entity
            .set_active_hand(hand, stack, Self::USE_DURATION);
        if let Some(sound) = sound {
            player.world().play_sound_event_expect(
                player,
                &sound,
                SoundCategory::Players,
                &player.position(),
            );
        }
    }

    fn on_spear_jab(&self, stack: &ItemStack, player: &Player) {
        let Some(piercing) = stack.get_data_component::<PiercingWeaponImpl>() else {
            return;
        };
        let world = player.world();
        let Some(server) = world.server.upgrade() else {
            return;
        };

        let tps = f64::from(server.basic_config.tps);
        let attack_delay = tps / Self::attack_speed(player, stack);
        let elapsed = f64::from(player.last_attacked_ticks.load(Ordering::Acquire));
        if elapsed + 5.0 < attack_delay {
            return;
        }

        let damage = Self::attack_damage(player, stack) as f32;
        let mut hit_something = false;
        for target in Self::targets_in_range(player, &server, stack) {
            hit_something |= Self::stab_attack(
                player,
                &server,
                Hand::Right,
                stack,
                &target,
                damage,
                StabEffects {
                    damage: true,
                    knockback: piercing.deals_knockback,
                    dismount: piercing.dismounts,
                },
            );
        }
        player.last_attacked_ticks.store(0, Ordering::Relaxed);
        // Vanilla `attacker.onAttack(); attacker.postPiercingAttack()` (Lunge).
        crate::enchantment::EnchantmentHelper::do_post_piercing_attack(player);

        let position = player.position();
        if hit_something && let Some(sound) = piercing.hit_sound.as_ref() {
            world.play_sound_event(sound, SoundCategory::Players, &position);
        }
        if let Some(sound) = piercing.sound.as_ref() {
            world.play_sound_event_expect(player, sound, SoundCategory::Players, &position);
        }
        player.swing_for_attack(Hand::Right);
    }

    fn on_use_tick(&self, stack: &ItemStack, user: &dyn EntityBase, remaining_use_ticks: i32) {
        let Some(living) = user.get_living_entity() else {
            return;
        };
        let active_hand = *living
            .active_hand
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(hand) = active_hand else {
            return;
        };
        let held = user.get_player().map_or_else(
            || {
                living
                    .entity_equipment
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(&Self::slot_of(hand))
            },
            |player| player.inventory().get_stack_in_hand(hand),
        );
        if held.item.id != stack.item.id {
            living.clear_active_hand();
            return;
        }
        Self::kinetic_attack(&held, user, hand, remaining_use_ticks);
    }

    fn get_use_duration(&self) -> i32 {
        Self::USE_DURATION
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Clone, Copy)]
struct StabEffects {
    damage: bool,
    knockback: bool,
    dismount: bool,
}

impl SpearItem {
    pub(crate) const USE_DURATION: i32 = 72_000;

    /// Vanilla `Player.stabAttack`.
    fn stab_attack(
        player: &Player,
        server: &Server,
        hand: Hand,
        stack: &ItemStack,
        target: &Arc<dyn EntityBase>,
        base_damage: f32,
        effects: StabEffects,
    ) -> bool {
        if Self::player_cannot_attack(player, target.as_ref()) {
            return false;
        }
        let world = player.world();
        let target_entity = target.get_entity();
        let damage_type = player.attack_damage_type(stack);
        let mut base_damage = base_damage;
        // `getEnchantedDamage(target, damage, source) - damage`.
        let mut magic_bonus = EnchantmentHelper::modify_damage_for_hit(
            stack,
            f64::from(base_damage),
            target.as_ref(),
            damage_type,
            Some(player),
            Some(player),
        ) as f32
            - base_damage;
        if !Self::is_using_hand(player, hand) {
            let tps = f64::from(server.basic_config.tps);
            let charge =
                player.get_attack_cooldown_progress(tps, 0.5, Self::attack_speed(player, stack))
                    as f32;
            magic_bonus *= charge;
            base_damage *= charge * (charge * 0.8) + 0.2;
        }

        if effects.knockback && player.deflect_projectile(target.as_ref()) {
            return true;
        }

        let total_damage = if effects.damage {
            base_damage + magic_bonus
        } else {
            0.0
        };
        let health_before = target
            .get_living_entity()
            .map_or(0.0, |living| living.health.load());
        let old_movement = target_entity.velocity.load();
        // An interaction entity's `hurtServer` does nothing; its attack was recorded by
        // `player_cannot_attack` (`skipAttackInteraction`).
        let was_hurt = effects.damage
            && !Self::is_interaction(target.as_ref())
            && target.damage_with_context(
                target.as_ref(),
                total_damage,
                damage_type,
                None,
                Some(player),
                Some(player),
            );

        if effects.knockback {
            let knockback_enabled = server.advanced_config.pvp.knockback;
            // `causeExtraKnockback(target, 0.4F, ...)`, then `getKnockback`; each syncs a hit
            // player's own velocity and restores the old movement on the server.
            if knockback_enabled {
                player.cause_extra_knockback(target.as_ref(), 0.4, total_damage);
            }
            combat::sync_hit_player_velocity(target.as_ref(), old_movement);
            let knockback = EnchantmentHelper::modify_knockback(
                stack,
                player
                    .living_entity
                    .get_attribute_value(&Attributes::ATTACK_KNOCKBACK) as f32,
                target.as_ref(),
                damage_type,
                Some(player),
                Some(player),
            ) / 2.0;
            if knockback_enabled {
                player.cause_extra_knockback(target.as_ref(), knockback, total_damage);
            }
            combat::sync_hit_player_velocity(target.as_ref(), old_movement);
        }

        let dismounted = effects.dismount && Self::dismount(target_entity);
        if !was_hurt && !effects.knockback && !dismounted {
            return false;
        }

        player.attack_visual_effects(
            &world,
            target_entity,
            false,
            false,
            effects.damage,
            true,
            magic_bonus,
        );
        player
            .living_entity
            .last_attacking_id
            .store(target_entity.entity_id, Ordering::Relaxed);
        player.living_entity.last_attack_time.store(
            player.get_entity().tick_count.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
        player.item_attack_interaction(
            &world,
            target,
            stack,
            Some(Self::slot_of(hand)),
            damage_type,
            false,
            was_hurt,
        );
        player.damage_stats_and_hearts(&world, target.as_ref(), health_before);
        player.add_exhaustion(0.1);
        true
    }

    /// Vanilla `Player.cannotAttack`: `!isAttackable() || skipAttackInteraction(player)`.
    /// Experience orbs are not attackable; an interaction entity records the attack and is
    /// skipped unless it has `response`.
    fn player_cannot_attack(player: &Player, target: &dyn EntityBase) -> bool {
        if target.get_entity().entity_type == &EntityType::EXPERIENCE_ORB
            || player.is_attack_protected(target)
        {
            return true;
        }
        let Some(interaction) = target
            .cast_any()
            .downcast_ref::<crate::entity::interaction::InteractionEntity>()
        else {
            return false;
        };
        // The interaction entity's damage hook is its `skipAttackInteraction`.
        target.damage_with_context(
            target,
            1.0,
            DamageType::PLAYER_ATTACK,
            None,
            Some(player),
            Some(player),
        );
        !interaction.get_response()
    }

    fn is_interaction(target: &dyn EntityBase) -> bool {
        target
            .cast_any()
            .downcast_ref::<crate::entity::interaction::InteractionEntity>()
            .is_some()
    }

    /// The dismount part of `stabAttack`: a passenger not tagged
    /// `cannot_be_dismounted_by_item_usage` stops riding.
    fn dismount(target: &Entity) -> bool {
        if target
            .entity_type
            .has_tag(&tag::EntityType::MINECRAFT_CANNOT_BE_DISMOUNTED_BY_ITEM_USAGE)
        {
            return false;
        }
        let Some(vehicle) = target.get_vehicle() else {
            return false;
        };
        vehicle.get_entity().remove_passenger(target.entity_id);
        true
    }

    const fn slot_of(hand: Hand) -> EquipmentSlot {
        if matches!(hand, Hand::Right) {
            EquipmentSlot::MAIN_HAND
        } else {
            EquipmentSlot::OFF_HAND
        }
    }

    fn kinetic_attack(
        stack: &ItemStack,
        user: &dyn EntityBase,
        hand: Hand,
        remaining_use_ticks: i32,
    ) {
        let Some(weapon) = stack.get_data_component::<KineticWeaponImpl>() else {
            return;
        };
        let Some(living) = user.get_living_entity() else {
            return;
        };
        let ticks_used = Self::USE_DURATION - remaining_use_ticks - weapon.delay_ticks;
        if ticks_used < 0 {
            return;
        }
        let world = user.get_entity().world.load_full();
        let Some(server) = world.server.upgrade() else {
            return;
        };

        let look = Self::look_vector(user);
        let attacker_speed = look.dot(&Self::known_speed(user.get_entity()));
        let action_factor = if user.get_player().is_some() {
            1.0
        } else {
            0.2
        };
        let base_damage = living.get_attribute_base(&Attributes::ATTACK_DAMAGE) as f32;
        let now = user.get_entity().tick_count.load(Ordering::Relaxed);
        let mut affected = false;

        for target in Self::targets_in_range(user, &server, stack) {
            // A part of a dragon stands for the dragon.
            let target = target
                .cast_any()
                .downcast_ref::<EnderDragonPart>()
                .and_then(EnderDragonPart::dragon)
                .unwrap_or(target);
            let target_entity = target.get_entity();
            if living.was_recently_stabbed(
                target_entity.entity_id,
                now,
                weapon.contact_cooldown_ticks,
            ) {
                continue;
            }
            living.remember_stabbed_entity(
                target_entity.entity_id,
                target.get_living_entity().is_some(),
                now,
            );

            let target_speed = look.dot(&Self::known_speed(target_entity));
            let relative_speed = (attacker_speed - target_speed).max(0.0);
            let effects = StabEffects {
                damage: weapon.damage_conditions.as_ref().is_some_and(|condition| {
                    condition.test(ticks_used, attacker_speed, relative_speed, action_factor)
                }),
                knockback: weapon
                    .knockback_conditions
                    .as_ref()
                    .is_some_and(|condition| {
                        condition.test(ticks_used, attacker_speed, relative_speed, action_factor)
                    }),
                dismount: weapon
                    .dismount_conditions
                    .as_ref()
                    .is_some_and(|condition| {
                        condition.test(ticks_used, attacker_speed, relative_speed, action_factor)
                    }),
            };
            if !effects.damage && !effects.knockback && !effects.dismount {
                continue;
            }

            let damage =
                base_damage + (relative_speed * f64::from(weapon.damage_multiplier)).floor() as f32;
            affected |= user.get_player().map_or_else(
                || Self::mob_stab_attack(user, stack, &target, damage, effects),
                |player| Self::stab_attack(player, &server, hand, stack, &target, damage, effects),
            );
        }

        if affected {
            world.send_entity_status(
                user.get_entity(),
                EntityStatus::KineticHit,
                ActorEventID::KineticDamageDealt,
            );
            if let Some(player) = user.get_player() {
                player.trigger_advancement(
                    crate::entity::player::advancement::trigger::AdvancementTrigger::SpearMobs {
                        count: living.stabbed_living_entities(),
                    },
                );
            }
        }
    }

    fn look_vector(user: &dyn EntityBase) -> Vector3<f64> {
        let entity = user.get_entity();
        let yaw = user
            .get_player()
            .map_or_else(|| entity.head_yaw.load(), |player| player.rotation().0);
        Vector3::view_vector(entity.pitch.load(), yaw)
    }

    /// Vanilla `LivingEntity.stabAttack` (mobs): no attack charge, food or stats.
    fn mob_stab_attack(
        user: &dyn EntityBase,
        stack: &ItemStack,
        target: &Arc<dyn EntityBase>,
        base_damage: f32,
        effects: StabEffects,
    ) -> bool {
        let Some(living) = user.get_living_entity() else {
            return false;
        };
        let attacker = user.get_entity();
        let target_entity = target.get_entity();
        // `ItemStack.getDamageSource`: the item's damage type, else a mob attack.
        let damage_type = stack
            .get_data_component::<DamageTypeImpl>()
            .map_or(DamageType::MOB_ATTACK, |component| component.damage_type);
        let damage = EnchantmentHelper::modify_damage_for_hit(
            stack,
            f64::from(base_damage),
            target.as_ref(),
            damage_type,
            Some(user),
            Some(user),
        ) as f32;
        let was_hurt = effects.damage
            && target.damage_with_context(
                target.as_ref(),
                damage,
                damage_type,
                None,
                Some(user),
                Some(user),
            );
        let mut affected = effects.knockback || was_hurt;
        if effects.knockback && target.get_living_entity().is_some() {
            // `LivingEntity.causeExtraKnockback` with 0.4, then `getKnockback`
            // (`handle_knockback` halves its strength and slows the attacker).
            combat::handle_knockback(attacker, target.as_ref(), 0.8, damage);
            let knockback = EnchantmentHelper::modify_knockback(
                stack,
                living.get_attribute_value(&Attributes::ATTACK_KNOCKBACK) as f32,
                target.as_ref(),
                damage_type,
                Some(user),
                Some(user),
            ) / 2.0;
            if knockback > 0.0 {
                combat::handle_knockback(
                    attacker,
                    target.as_ref(),
                    f64::from(knockback) * 2.0,
                    damage,
                );
            }
        }
        if effects.dismount && Self::dismount(target_entity) {
            affected = true;
        }
        if was_hurt {
            EnchantmentHelper::on_post_attack(user, target.as_ref(), stack, damage_type);
        }
        if !affected {
            return false;
        }
        living
            .last_attacking_id
            .store(target_entity.entity_id, Ordering::Relaxed);
        living.last_attack_time.store(
            attacker.tick_count.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
        true
    }

    fn known_speed(entity: &Entity) -> Vector3<f64> {
        let mut movement = entity.movement.load();
        if entity.entity_type != &EntityType::PLAYER {
            let mut vehicle = entity.get_vehicle();
            while let Some(current) = vehicle {
                movement = current.get_entity().movement.load();
                vehicle = current.get_entity().get_vehicle();
            }
        }
        movement * 20.0
    }

    fn is_using_hand(player: &Player, hand: Hand) -> bool {
        let living = &player.living_entity;
        living
            .item_in_use
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
            && *living
                .active_hand
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                == Some(hand)
    }

    fn attack_damage(player: &Player, stack: &ItemStack) -> f64 {
        let damage = Self::attribute_with_item_modifier(
            player,
            stack,
            &Attributes::ATTACK_DAMAGE,
            "minecraft:base_attack_damage",
        );
        // Strength and weakness are ATTACK_DAMAGE modifiers already in the attribute value.
        damage.max(0.0)
    }

    fn attack_speed(player: &Player, stack: &ItemStack) -> f64 {
        Self::attribute_with_item_modifier(
            player,
            stack,
            &Attributes::ATTACK_SPEED,
            "minecraft:base_attack_speed",
        )
        .max(f64::EPSILON)
    }

    fn attribute_with_item_modifier(
        player: &Player,
        stack: &ItemStack,
        attribute: &Attributes,
        modifier_id: &str,
    ) -> f64 {
        let living = &player.living_entity;
        let value = living.get_attribute_value(attribute);
        let already_applied = living
            .attributes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&attribute.id)
            .is_some_and(|instance| {
                instance
                    .modifiers
                    .iter()
                    .any(|modifier| modifier.id == modifier_id)
            });
        if already_applied {
            return value;
        }
        let Some(modifiers) = stack.get_data_component::<AttributeModifiersImpl>() else {
            return value;
        };
        modifiers
            .attribute_modifiers
            .iter()
            .filter(|modifier| {
                modifier.id == modifier_id && modifier.operation == Operation::AddValue
            })
            .fold(value, |value, modifier| value + modifier.amount)
    }

    fn targets_in_range(
        user: &dyn EntityBase,
        server: &Server,
        stack: &ItemStack,
    ) -> Vec<Arc<dyn EntityBase>> {
        let Some(range) = stack.get_data_component::<AttackRangeImpl>() else {
            return Vec::new();
        };
        let entity = user.get_entity();
        let world = entity.world.load_full();
        let look = Self::look_vector(user);
        let (eye, (min_reach, max_reach), known_movement) = user.get_player().map_or_else(
            || {
                (
                    entity.get_eye_pos(),
                    (
                        f64::from(range.min_reach * range.mob_factor),
                        f64::from(range.max_reach * range.mob_factor),
                    ),
                    entity.velocity.load(),
                )
            },
            |player| {
                let reach = if player.gamemode.load() == GameMode::Creative {
                    (range.min_creative_reach, range.max_creative_reach)
                } else {
                    (range.min_reach, range.max_reach)
                };
                (
                    player.eye_position(),
                    (f64::from(reach.0), f64::from(reach.1)),
                    entity.movement.load(),
                )
            },
        );
        let from = eye.add(&(look * min_reach));
        let forward = known_movement.dot(&look).max(0.0);
        let mut to = eye.add(&(look * (max_reach + forward)));
        if let Some(block_hit) = Self::clip_blocks(&world, eye, to) {
            if eye.squared_distance_to_vec(&block_hit) < eye.squared_distance_to_vec(&from) {
                return Vec::new();
            }
            to = block_hit;
        }

        let margin = f64::from(range.hitbox_margin);
        let half_margin = Vector3::new(margin / 2.0, margin / 2.0, margin / 2.0);
        let delta = to.sub(&from);
        let search_box = BoundingBox::new(from.sub(&half_margin), from.add(&half_margin))
            .expand_towards(delta.x, delta.y, delta.z)
            .expand_all(1.0);

        world
            .get_all_at_box(&search_box)
            .into_iter()
            .flat_map(|entity| crate::entity::boss::ender_dragon::projectile_targets(&entity))
            .filter(|target| {
                Self::can_hit(user, server, target.as_ref())
                    && Self::hits_entity(
                        &world,
                        &target.get_entity().bounding_box.load(),
                        from,
                        to,
                        margin,
                    )
            })
            .collect()
    }

    fn hits_entity(
        world: &World,
        bounding_box: &BoundingBox,
        from: Vector3<f64>,
        to: Vector3<f64>,
        margin: f64,
    ) -> bool {
        if bounding_box.contains(from) || bounding_box.clip(from, to).is_some() {
            return true;
        }
        let Some(outside_hit) = bounding_box.expand_all(margin).clip(from, to) else {
            return false;
        };
        let mut towards_target = bounding_box.get_center();
        if let Some(block_hit) = Self::clip_blocks(world, outside_hit, towards_target) {
            towards_target = block_hit;
        }
        bounding_box.clip(outside_hit, towards_target).is_some()
    }

    fn clip_blocks(world: &World, from: Vector3<f64>, to: Vector3<f64>) -> Option<Vector3<f64>> {
        if from == to {
            return None;
        }
        let start = from.lerp(&to, -1.0e-7);
        let end = to.lerp(&from, -1.0e-7);
        let mut block = BlockPos::floored(start.x, start.y, start.z);
        if let Some(hit) = Self::clip_block(world, &block, from, to) {
            return Some(hit);
        }

        let difference = end.sub(&start);
        let step = difference.sign();
        let delta = Vector3::new(
            if step.x == 0 {
                f64::MAX
            } else {
                f64::from(step.x) / difference.x
            },
            if step.y == 0 {
                f64::MAX
            } else {
                f64::from(step.y) / difference.y
            },
            if step.z == 0 {
                f64::MAX
            } else {
                f64::from(step.z) / difference.z
            },
        );
        let mut next = Vector3::new(
            delta.x
                * (if step.x > 0 {
                    1.0 - (start.x - start.x.floor())
                } else {
                    start.x - start.x.floor()
                }),
            delta.y
                * (if step.y > 0 {
                    1.0 - (start.y - start.y.floor())
                } else {
                    start.y - start.y.floor()
                }),
            delta.z
                * (if step.z > 0 {
                    1.0 - (start.z - start.z.floor())
                } else {
                    start.z - start.z.floor()
                }),
        );

        while next.x <= 1.0 || next.y <= 1.0 || next.z <= 1.0 {
            if next.x < next.y && next.x < next.z {
                block.0.x += step.x;
                next.x += delta.x;
            } else if next.y < next.z {
                block.0.y += step.y;
                next.y += delta.y;
            } else {
                block.0.z += step.z;
                next.z += delta.z;
            }
            if let Some(hit) = Self::clip_block(world, &block, from, to) {
                return Some(hit);
            }
        }
        None
    }

    fn clip_block(
        world: &World,
        pos: &BlockPos,
        from: Vector3<f64>,
        to: Vector3<f64>,
    ) -> Option<Vector3<f64>> {
        world
            .get_block_state(pos)
            .get_block_collision_shapes_at(pos)
            .filter_map(|shape| shape.shift(pos.0.to_f64()).clip(from, to))
            .min_by(|a, b| {
                from.squared_distance_to_vec(a)
                    .total_cmp(&from.squared_distance_to_vec(b))
            })
    }

    /// Vanilla `PiercingWeapon.canHitEntity` (also the kinetic weapon's predicate).
    fn can_hit(user: &dyn EntityBase, server: &Server, target: &dyn EntityBase) -> bool {
        let entity = target.get_entity();
        if entity.entity_id == user.get_entity().entity_id {
            return false;
        }
        let invulnerable = target.get_mob().map_or_else(
            || entity.is_invulnerable(),
            Mob::is_invulnerable_to_piercing_weapon,
        );
        let alive = target
            .get_living_entity()
            .map_or_else(|| entity.is_alive(), LivingEntity::is_alive);
        if invulnerable || !alive {
            return false;
        }
        if Self::is_interaction(target) {
            return true;
        }
        if !target.can_be_hit_by_projectile() {
            return false;
        }
        if let Some(player) = user.get_player()
            && let Some(other) = target.get_player()
        {
            let config = &server.advanced_config.pvp;
            if !config.enabled
                || (config.protect_creative && other.gamemode.load() == GameMode::Creative)
                || !player.can_harm_player(other)
            {
                return false;
            }
        }
        !user.is_part_of_same_entity_graph(target)
    }
}
