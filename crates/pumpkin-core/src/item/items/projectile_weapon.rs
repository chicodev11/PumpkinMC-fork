use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::enchantment::EnchantmentHelper;
use crate::entity::projectile::arrow::{ArrowEntity, ArrowPickup};
use crate::entity::{Entity, EntityBase};
use crate::world::World;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_util::math::vector3::Vector3;

/// Abstraction for projectile-firing weapons (Bow, Crossbow), matching vanilla `ProjectileWeaponItem`.
pub struct ProjectileWeaponItem;

impl ProjectileWeaponItem {
    pub const ARROW_SPEED_MULTIPLIER: f32 = 3.0;

    #[must_use]
    pub const fn is_arrow(item: &Item) -> bool {
        item.id == Item::ARROW.id
            || item.id == Item::TIPPED_ARROW.id
            || item.id == Item::SPECTRAL_ARROW.id
    }

    #[must_use]
    pub const fn is_arrow_or_firework(item: &Item) -> bool {
        Self::is_arrow(item) || item.id == Item::FIREWORK_ROCKET.id
    }

    /// Creates a projectile matching vanilla `ProjectileWeaponItem::createProjectile`.
    pub fn create_projectile(
        world: Arc<World>,
        shooter: &Entity,
        weapon: &ItemStack,
        projectile: &ItemStack,
        is_crit: bool,
        is_creative: bool,
    ) -> ArrowEntity {
        let arrow_entity = Entity::new(
            world,
            shooter.pos.load(),
            ArrowEntity::entity_type_for_item(projectile.item),
        );
        let is_intangible = projectile
            .get_data_component::<pumpkin_data::data_component_impl::IntangibleProjectileImpl>()
            .is_some();
        let pickup = if is_creative || is_intangible {
            ArrowPickup::CreativeOnly
        } else {
            ArrowPickup::Allowed
        };
        let arrow =
            ArrowEntity::new_shot_with_weapon(arrow_entity, shooter, projectile, weapon, pickup);

        // Vanilla `ProjectileWeaponItem.createProjectile`: piercing from the weapon tested
        // against the ammo. Power and Punch apply when the arrow hits (`onHitEntity`).
        arrow.set_pierce_level(EnchantmentHelper::process_projectile_piercing(
            &arrow.get_entity().world.load(),
            weapon,
            projectile,
        ));

        // Data-driven PROJECTILE_SPAWNED effects (e.g. Flame enchantment -> Ignite effect)
        arrow.apply_on_projectile_spawned(projectile);

        if is_crit {
            arrow.set_critical(true);
        }

        arrow
    }

    /// Draws ammo for projectile weapon matching vanilla `ProjectileWeaponItem::draw`.
    #[must_use]
    pub fn draw(
        shooter: &dyn EntityBase,
        weapon: &ItemStack,
        projectile: &ItemStack,
        is_creative: bool,
    ) -> Vec<ItemStack> {
        if projectile.item_count == 0 {
            return Vec::new();
        }

        let num_projectiles = EnchantmentHelper::process_projectile_count(weapon, shooter, 1);
        let world = shooter.get_entity().world.load();
        let mut drawn = Vec::with_capacity(num_projectiles);
        let projectile_copy = projectile.copy_with_count(1);

        for i in 0..num_projectiles {
            let drawn_stack = Self::use_ammo(
                Some(&world),
                weapon,
                if i == 0 { projectile } else { &projectile_copy },
                is_creative,
                i > 0,
            );
            if drawn_stack.item_count > 0 {
                drawn.push(drawn_stack);
            }
        }

        drawn
    }

    /// Handles ammo usage logic matching vanilla `ProjectileWeaponItem::useAmmo`.
    #[must_use]
    pub fn use_ammo(
        world: Option<&World>,
        weapon: &ItemStack,
        projectile: &ItemStack,
        is_creative: bool,
        force_infinite: bool,
    ) -> ItemStack {
        let ammo_to_use = if force_infinite || is_creative {
            0
        } else {
            EnchantmentHelper::process_ammo_use(world, weapon, projectile, 1)
        };

        if ammo_to_use > projectile.item_count as i32 {
            return ItemStack::EMPTY.clone();
        }

        let mut copy = projectile.copy_with_count(1);
        if ammo_to_use == 0 {
            copy.set_data_component(pumpkin_data::data_component_impl::IntangibleProjectileImpl);
        }

        copy
    }

    /// Shoots projectiles matching vanilla `ProjectileWeaponItem::shoot`.
    #[allow(clippy::too_many_arguments)]
    pub fn shoot_projectiles(
        world: &Arc<World>,
        shooter: &Entity,
        weapon: &ItemStack,
        projectiles: &[ItemStack],
        power: f32,
        uncertainty: f32,
        is_crit: bool,
        is_creative: bool,
        crossbow: bool,
    ) {
        if projectiles.is_empty() {
            return;
        }

        let max_angle = EnchantmentHelper::process_projectile_spread(weapon, shooter, 0.0);
        let angle_step = if projectiles.len() == 1 {
            0.0
        } else {
            2.0 * max_angle / (projectiles.len() as f32 - 1.0)
        };
        let angle_offset = ((projectiles.len() - 1) % 2) as f32 * angle_step / 2.0;
        let mut direction = 1.0f32;

        let (yaw, pitch) = (shooter.yaw.load(), shooter.pitch.load());

        for (i, projectile) in projectiles.iter().enumerate() {
            if projectile.item_count == 0 {
                continue;
            }

            let angle = angle_offset + direction * (i.div_ceil(2) as f32) * angle_step;
            direction = -direction;
            // Vanilla `CrossbowItem.shootProjectile`: the view vector turned about the shooter's
            // own up vector, no shooter motion added, and a shot sound per projectile.
            let crossbow_dir = crossbow.then(|| Self::crossbow_shot_vector(pitch, yaw, angle));

            if projectile.item.id == Item::FIREWORK_ROCKET.id {
                let shooter_pos = shooter.pos.load();
                let eye_y = shooter.get_eye_y();
                let entity = Entity::new(
                    world.clone(),
                    pumpkin_util::math::vector3::Vector3::new(
                        shooter_pos.x,
                        eye_y - 0.15,
                        shooter_pos.z,
                    ),
                    &pumpkin_data::entity::EntityType::FIREWORK_ROCKET,
                );
                let rocket =
                    crate::entity::projectile::firework_rocket::FireworkRocketEntity::new_shot_at_angle(
                        entity,
                        shooter,
                        projectile.copy_with_count(1),
                    );
                if let Some(dir) = crossbow_dir {
                    rocket.entity.set_velocity(
                        dir.x,
                        dir.y,
                        dir.z,
                        f64::from(power),
                        f64::from(uncertainty),
                    );
                } else {
                    rocket
                        .entity
                        .set_velocity_from(pitch, yaw + angle, 0.0, power, uncertainty);
                }
                let rocket_arc: Arc<dyn EntityBase> = Arc::new(rocket);
                world.spawn_entity(rocket_arc);
            } else {
                let arrow = Self::create_projectile(
                    world.clone(),
                    shooter,
                    weapon,
                    projectile,
                    is_crit,
                    is_creative,
                );
                if let Some(dir) = crossbow_dir {
                    arrow.set_velocity(
                        dir.x,
                        dir.y,
                        dir.z,
                        f64::from(power),
                        f64::from(uncertainty),
                    );
                    arrow
                        .hit_sound
                        .store(pumpkin_data::sound::Sound::ItemCrossbowHit);
                } else {
                    // Vanilla `shootFromRotation`: plus the shooter's own motion.
                    arrow.set_velocity_from_rotation(pitch, yaw + angle, 0.0, power, uncertainty);
                    let motion = shooter.known_movement();
                    let on_ground = shooter.on_ground.load(Ordering::Relaxed);
                    arrow
                        .get_entity()
                        .velocity
                        .store(arrow.get_entity().velocity.load().add_raw(
                            motion.x,
                            if on_ground { 0.0 } else { motion.y },
                            motion.z,
                        ));
                }
                let arrow_arc: Arc<dyn EntityBase> = Arc::new(arrow);
                world.spawn_entity(arrow_arc);
            }
            if crossbow {
                world.play_sound_fine(
                    pumpkin_data::sound::Sound::ItemCrossbowShoot,
                    pumpkin_data::sound::SoundCategory::Players,
                    &shooter.pos.load(),
                    1.0,
                    Self::crossbow_shot_pitch(i),
                );
            }
        }
    }

    /// Vanilla `getShotPitch`: 1 for the first bolt, then alternating higher and lower.
    fn crossbow_shot_pitch(index: usize) -> f32 {
        if index == 0 {
            return 1.0;
        }
        let base = if index & 1 == 1 { 0.63 } else { 0.43 };
        1.0 / rand::random::<f32>().mul_add(0.5, 1.8) + base
    }

    /// The view vector rotated by `angle` degrees about the up vector (`getUpVector`).
    fn crossbow_shot_vector(pitch: f32, yaw: f32, angle: f32) -> Vector3<f64> {
        let view = |pitch: f32, yaw: f32| {
            let (p, y) = (pitch.to_radians(), -yaw.to_radians());
            Vector3::new(
                f64::from(y.sin() * p.cos()),
                f64::from(-p.sin()),
                f64::from(y.cos() * p.cos()),
            )
        };
        let v = view(pitch, yaw);
        let k = view(pitch - 90.0, yaw);
        let theta = f64::from(angle.to_radians());
        let (sin, cos) = theta.sin_cos();
        let cross = Vector3::new(
            k.y * v.z - k.z * v.y,
            k.z * v.x - k.x * v.z,
            k.x * v.y - k.y * v.x,
        );
        let dot = k.x * v.x + k.y * v.y + k.z * v.z;
        Vector3::new(
            v.x * cos + cross.x * sin + k.x * dot * (1.0 - cos),
            v.y * cos + cross.y * sin + k.y * dot * (1.0 - cos),
            v.z * cos + cross.z * sin + k.z * dot * (1.0 - cos),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ProjectileWeaponItem;

    #[test]
    fn crossbow_multishot_turns_about_the_shooters_up_vector() {
        // Level view: plain yaw turn, `+angle` to the shooter's left (+x at yaw 0).
        let straight = ProjectileWeaponItem::crossbow_shot_vector(0.0, 0.0, 0.0);
        assert!((straight.z - 1.0).abs() < 1e-6 && straight.x.abs() < 1e-6);
        let side = ProjectileWeaponItem::crossbow_shot_vector(0.0, 0.0, 10.0);
        assert!((side.x - 10f64.to_radians().sin()).abs() < 1e-6);
        // Looking up 60 degrees, the bolts stay 10 degrees off the view and keep its pitch
        // component symmetric, unlike a yaw offset.
        let view = ProjectileWeaponItem::crossbow_shot_vector(-60.0, 30.0, 0.0);
        for angle in [10.0, -10.0] {
            let shot = ProjectileWeaponItem::crossbow_shot_vector(-60.0, 30.0, angle);
            let len = (shot.x * shot.x + shot.y * shot.y + shot.z * shot.z).sqrt();
            assert!((len - 1.0).abs() < 1e-6);
            let cos = view.x * shot.x + view.y * shot.y + view.z * shot.z;
            assert!((cos - 10f64.to_radians().cos()).abs() < 1e-6);
        }
    }
}
