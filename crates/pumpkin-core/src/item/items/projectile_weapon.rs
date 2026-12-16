use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::enchantment::EnchantmentHelper;
use crate::entity::living::LivingEntity;
use crate::entity::projectile::arrow::{ArrowEntity, ArrowPickup};
use crate::entity::{Entity, EntityBase};
use crate::world::World;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::{Sound, SoundCategory};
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
        } else if *shooter.entity_type == EntityType::PLAYER {
            ArrowPickup::Allowed
        } else {
            // Vanilla `AbstractArrow.setOwner`: only a player's arrows can be picked up.
            ArrowPickup::Disallowed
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

    /// The angle of the `index`th of `count` projectiles in vanilla `ProjectileWeaponItem.shoot`.
    #[must_use]
    pub fn shot_angle(max_angle: f32, count: usize, index: usize) -> f32 {
        if count <= 1 {
            return 0.0;
        }
        let step = 2.0 * max_angle / (count as f32 - 1.0);
        let offset = ((count - 1) % 2) as f32 * step / 2.0;
        let direction = if index.is_multiple_of(2) { 1.0 } else { -1.0 };
        offset + direction * (index.div_ceil(2) as f32) * step
    }

    /// Shoots the arrows of a bow, matching vanilla `ProjectileWeaponItem::shoot` with
    /// `BowItem.shootProjectile`.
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
    ) {
        let max_angle = EnchantmentHelper::process_projectile_spread(weapon, shooter, 0.0);
        let (yaw, pitch) = (shooter.yaw.load(), shooter.pitch.load());

        for (i, projectile) in projectiles.iter().enumerate() {
            if projectile.item_count == 0 {
                continue;
            }
            let angle = Self::shot_angle(max_angle, projectiles.len(), i);
            let arrow = Self::create_projectile(
                world.clone(),
                shooter,
                weapon,
                projectile,
                is_crit,
                is_creative,
            );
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
            world.spawn_entity(Arc::new(arrow));
        }
    }

    /// One shot of vanilla `CrossbowItem.shoot`: the bolt or firework, and its shot sound.
    /// With a `target` (mobs) it is aimed there, otherwise along the shooter's view.
    #[allow(clippy::too_many_arguments)]
    pub fn shoot_crossbow_projectile(
        world: &Arc<World>,
        shooter: &Entity,
        weapon: &ItemStack,
        projectile: &ItemStack,
        index: usize,
        angle: f32,
        power: f32,
        uncertainty: f32,
        is_crit: bool,
        is_creative: bool,
        target: Option<&Entity>,
        category: SoundCategory,
    ) {
        let direction = |projectile_y: f64| {
            target.map_or_else(
                || Self::crossbow_shot_vector(shooter.pitch.load(), shooter.yaw.load(), angle),
                |target| Self::crossbow_target_vector(shooter, target, projectile_y, angle),
            )
        };
        let (power, uncertainty) = (f64::from(power), f64::from(uncertainty));

        if projectile.item.id == Item::FIREWORK_ROCKET.id {
            let pos = shooter.pos.load();
            let y = shooter.get_eye_y() - f64::from(0.15f32);
            let entity = Entity::new(
                world.clone(),
                Vector3::new(pos.x, y, pos.z),
                &EntityType::FIREWORK_ROCKET,
            );
            let rocket =
                crate::entity::projectile::firework_rocket::FireworkRocketEntity::new_shot_at_angle(
                    entity,
                    shooter,
                    projectile.copy_with_count(1),
                );
            let dir = direction(y);
            rocket
                .entity
                .set_velocity(dir.x, dir.y, dir.z, power, uncertainty);
            world.spawn_entity(Arc::new(rocket));
        } else {
            let arrow = Self::create_projectile(
                world.clone(),
                shooter,
                weapon,
                projectile,
                is_crit,
                is_creative,
            );
            let dir = direction(arrow.get_entity().pos.load().y);
            arrow.set_velocity(dir.x, dir.y, dir.z, power, uncertainty);
            arrow.hit_sound.store(Sound::ItemCrossbowHit);
            world.spawn_entity(Arc::new(arrow));
        }

        world.play_sound_fine(
            Sound::ItemCrossbowShoot,
            category,
            &shooter.pos.load(),
            1.0,
            Self::crossbow_shot_pitch(index),
        );
    }

    /// Vanilla `Monster.getProjectile`: a supported projectile from the off hand, then the main
    /// hand, with the slot it lies in; otherwise a plain arrow out of nowhere.
    #[must_use]
    pub fn mob_projectile(
        living: &LivingEntity,
        supported: fn(&Item) -> bool,
    ) -> (Option<EquipmentSlot>, ItemStack) {
        let equipment = living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for slot in [EquipmentSlot::OFF_HAND, EquipmentSlot::MAIN_HAND] {
            let stack = equipment.get(&slot);
            if !stack.is_empty() && supported(stack.item) {
                return (Some(slot), stack);
            }
        }
        (None, ItemStack::new(1, &Item::ARROW))
    }

    /// Vanilla `getShotPitch`: 1 for the first bolt, then alternating higher and lower.
    fn crossbow_shot_pitch(index: usize) -> f32 {
        if index == 0 {
            return 1.0;
        }
        let base = if index & 1 == 1 { 0.63 } else { 0.43 };
        1.0 / rand::random::<f32>().mul_add(0.5, 1.8) + base
    }

    /// The shot of vanilla `CrossbowItem.shootProjectile` at a target, turned by `angle` degrees
    /// (`getProjectileShotVector`).
    fn crossbow_target_vector(
        shooter: &Entity,
        target: &Entity,
        projectile_y: f64,
        angle: f32,
    ) -> Vector3<f64> {
        let (pos, target_pos) = (shooter.pos.load(), target.pos.load());
        let dx = target_pos.x - pos.x;
        let dz = target_pos.z - pos.z;
        let distance = dx.hypot(dz);
        let dy = target_pos.y + f64::from(target.entity_dimension.load().height) / 3.0
            - projectile_y
            + distance * f64::from(0.2f32);
        let view = Vector3::new(dx, dy, dz).normalize();
        if angle == 0.0 {
            return view;
        }
        let mut right = view.cross(&Vector3::new(0.0, 1.0, 0.0));
        if right.length_squared() <= 1.0e-7 {
            let up =
                Self::crossbow_shot_vector(shooter.pitch.load() - 90.0, shooter.yaw.load(), 0.0);
            right = view.cross(&up);
        }
        let up = Self::rotate_axis(view, std::f64::consts::FRAC_PI_2, right);
        Self::rotate_axis(view, f64::from(angle).to_radians(), up)
    }

    /// JOML `Vector3f.rotateAxis`. Vanilla passes it axes that are not unit length, which also
    /// changes the angle, so the quaternion is not normalized here either.
    fn rotate_axis(v: Vector3<f64>, angle: f64, axis: Vector3<f64>) -> Vector3<f64> {
        let (sin, w) = (angle * 0.5).sin_cos();
        let (x, y, z) = (axis.x * sin, axis.y * sin, axis.z * sin);
        Vector3::new(
            (w * w + x * x - z * z - y * y) * v.x
                + 2.0 * (x * y - z * w) * v.y
                + 2.0 * (x * z + y * w) * v.z,
            2.0 * (x * y + z * w) * v.x
                + (y * y - z * z + w * w - x * x) * v.y
                + 2.0 * (y * z - x * w) * v.z,
            2.0 * (x * z - y * w) * v.x
                + 2.0 * (y * z + x * w) * v.y
                + (z * z - y * y - x * x + w * w) * v.z,
        )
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
