use crate::entity::projectile::owner::ProjectileOwner;
use std::sync::{Arc, RwLock};

use crate::item::potion::PotionContents;
use crate::{
    entity::{Entity, EntityBase, projectile::ThrownItemEntity},
    server::Server,
};
use pumpkin_data::data_component_impl::{PotionContentsImpl, PotionDurationScaleImpl};
use pumpkin_data::item_stack::ItemStack;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_world::world::BlockFlags;

const GRAVITY: f64 = 0.05;

/// Vanilla `AbstractThrownPotion.onHit` level events at the potion's block position: instant
/// splash particles (2007) and sound (1054) when the base potion has an instant effect, the
/// spell ones (2002, 1053) otherwise; no sound from a silent potion.
pub(crate) fn potion_splash_events(
    world: &crate::world::World,
    entity: &Entity,
    stack: &ItemStack,
) {
    use pumpkin_data::world::WorldEvent;
    let contents = stack.get_data_component::<PotionContentsImpl>();
    let color = contents.map_or(PotionContents::BASE_COLOR, PotionContents::color);
    let instant = contents
        .and_then(PotionContents::base_potion)
        .is_some_and(|potion| {
            potion
                .effects
                .iter()
                .any(|effect| effect.effect_type.instantaneous)
        });
    let (particles, sound) = if instant {
        (
            WorldEvent::ParticlesInstantPotionSplash,
            WorldEvent::SoundInstantPotionSplash,
        )
    } else {
        (
            WorldEvent::ParticlesSpellPotionSplash,
            WorldEvent::SoundSpellPotionSplash,
        )
    };
    let pos = entity.block_pos.load();
    world.sync_world_event(particles, pos, color);
    if !entity.is_silent() {
        world.sync_world_event(sound, pos, 0);
    }
}

pub struct SplashPotionEntity {
    pub thrown: ThrownItemEntity,
    pub item_stack: RwLock<ItemStack>,
}

impl SplashPotionEntity {
    pub fn new(entity: Entity) -> Self {
        let thrown = ThrownItemEntity {
            entity,
            owner: ProjectileOwner::none(),
            gravity: GRAVITY,
        };

        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &pumpkin_data::item::Item::SPLASH_POTION)),
        }
    }

    pub fn new_shot(entity: Entity, shooter: &Entity) -> Self {
        let thrown = ThrownItemEntity::new(entity, shooter, GRAVITY);
        Self {
            thrown,
            item_stack: RwLock::new(ItemStack::new(1, &pumpkin_data::item::Item::SPLASH_POTION)),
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

/// Vanilla `PotionContents.is(PotionTags.REHYDRATES_AXOLOTLS)`.
fn rehydrates_axolotls(stack: &ItemStack) -> bool {
    potion_has_tag(
        stack,
        &pumpkin_data::tag::Potion::MINECRAFT_REHYDRATES_AXOLOTLS,
    )
}

pub(crate) fn potion_has_tag(stack: &ItemStack, tag: &'static pumpkin_data::tag::Tag) -> bool {
    let (names, ids) = (tag.values(), tag.ids());
    stack
        .get_data_component::<PotionContentsImpl>()
        .filter(|contents| contents.custom_effects.is_empty())
        .and_then(PotionContents::base_potion)
        .is_some_and(|potion| names.contains(&potion.name) || ids.contains(&u16::from(potion.id)))
}

/// Vanilla `AbstractThrownPotion.affectEntitiesAround` without the axolotls: hurts those that
/// water hurts and puts out those on fire, within 4 blocks. `false` when a plugin cancelled it.
pub(crate) fn affect_entities_around(
    world: &Arc<crate::world::World>,
    potion: &dyn EntityBase,
    stack: &ItemStack,
    owner: Option<&dyn EntityBase>,
) -> bool {
    let hurts = potion_has_tag(
        stack,
        &pumpkin_data::tag::Potion::MINECRAFT_HURTS_WATER_SENSITIVE_ENTITIES,
    );
    let extinguishes = potion_has_tag(
        stack,
        &pumpkin_data::tag::Potion::MINECRAFT_EXTINGUISHES_ENTITIES,
    );
    if !hurts && !extinguishes {
        return true;
    }
    let entity = potion.get_entity();
    let potion_pos = entity.pos.load();
    let around: Vec<Arc<dyn EntityBase>> = world
        .get_all_at_box(&entity.bounding_box.load().expand(4.0, 2.0, 4.0))
        .into_iter()
        .filter(|other| {
            other.get_living_entity().is_some()
                && !other.is_spectator()
                && (other.is_sensitive_to_water() || other.get_entity().is_on_fire())
                && other
                    .get_entity()
                    .pos
                    .load()
                    .squared_distance_to_vec(&potion_pos)
                    < 16.0
        })
        .collect();
    if hurts {
        let mut to_damage: Vec<Arc<dyn EntityBase>> = around
            .iter()
            .filter(|other| other.is_sensitive_to_water())
            .cloned()
            .collect();
        // Paper `WaterBottleSplashEvent`: change who gets hurt, or cancel the splash
        match world.entity_event(entity.entity_id, |potion| {
            crate::plugin::api::events::entity::water_bottle_splash::WaterBottleSplashEvent {
                potion,
                to_damage: to_damage.clone(),
                cancelled: false,
            }
        }) {
            Some(event) if event.cancelled => return false,
            Some(event) => to_damage = event.to_damage,
            None => {}
        }
        for other in to_damage {
            other.damage_with_context(
                other.as_ref(),
                1.0,
                pumpkin_data::damage::DamageType::INDIRECT_MAGIC,
                None,
                Some(potion),
                owner,
            );
        }
    }
    if extinguishes {
        for other in around {
            if other.get_entity().is_on_fire() && other.get_entity().is_alive() {
                // Vanilla `extinguishFire`
                other
                    .get_entity()
                    .play_on_fire_extinguished_sound(other.as_ref());
                other.get_entity().extinguish();
            }
        }
    }
    true
}

/// Vanilla `AbstractThrownPotion.affectEntitiesAround`: a potion that rehydrates axolotls gives
/// air back to those within 4 blocks sideways and 2 blocks up and down of the thrown potion.
/// `excluded` are entity ids a plugin took out of the splash (`PotionSplashEvent`), which the
/// potion then leaves alone.
pub(crate) fn rehydrate_axolotls_around(
    world: &Arc<crate::world::World>,
    potion_bounds: &BoundingBox,
    stack: &ItemStack,
    excluded: &[i32],
) {
    if !rehydrates_axolotls(stack) {
        return;
    }
    for entity in world.get_entities_at_box(&potion_bounds.expand(4.0, 2.0, 4.0)) {
        if excluded.contains(&entity.get_entity().entity_id) {
            continue;
        }
        if let Some(axolotl) = entity
            .cast_any()
            .downcast_ref::<crate::entity::passive::axolotl::AxolotlEntity>()
        {
            axolotl.rehydrate();
        }
    }
}

/// Vanilla `AbstractThrownPotion.onHitBlock`: a potion tagged `douses_fire` douses the block
/// in front of the hit face, the hit block itself, and the four horizontal neighbours of the
/// first. Only block hits douse.
pub(crate) fn extinguish_fire_if_water_potion(
    world: &Arc<crate::world::World>,
    hit: &crate::entity::projectile::ProjectileHit,
    stack: &ItemStack,
    owner: Option<&dyn crate::entity::EntityBase>,
) {
    let crate::entity::projectile::ProjectileHit::Block { pos, face, .. } = hit else {
        return;
    };
    if !potion_has_tag(stack, &pumpkin_data::tag::Potion::MINECRAFT_DOUSES_FIRE) {
        return;
    }
    let front = pos.offset(face.to_offset());
    douse_fire(world, front, owner);
    douse_fire(world, front.offset(face.opposite().to_offset()), owner);
    for direction in [
        pumpkin_data::BlockDirection::North,
        pumpkin_data::BlockDirection::East,
        pumpkin_data::BlockDirection::South,
        pumpkin_data::BlockDirection::West,
    ] {
        douse_fire(world, front.offset(direction.to_offset()), owner);
    }
}

/// Vanilla `AbstractThrownPotion.douseFire`: fire is destroyed, lit candles are blown out, and
/// a lit campfire goes out with the extinguish sound.
fn douse_fire(
    world: &Arc<crate::world::World>,
    pos: BlockPos,
    owner: Option<&dyn crate::entity::EntityBase>,
) {
    use pumpkin_data::block_properties::{
        CampfireLikeProperties, CandleCakeProperties, CandleLikeProperties,
    };
    use pumpkin_data::tag::Taggable;
    let (block, state) = world.get_block_and_state(&pos);
    if block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_FIRE) {
        // `Level.destroyBlock(pos, false, this)`
        world.break_block(&pos, None, BlockFlags::NOTIFY_ALL | BlockFlags::SKIP_DROPS);
        return;
    }
    let unlit = if block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_CANDLES) {
        let mut props = CandleLikeProperties::from_state_id(state.id);
        props.lit.then(|| {
            props.lit = false;
            props.to_state_id(block)
        })
    } else if block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_CANDLE_CAKES) {
        let mut props = CandleCakeProperties::from_state_id(state.id);
        props.lit.then(|| {
            props.lit = false;
            props.to_state_id(block)
        })
    } else {
        None
    };
    if let Some(unlit) = unlit {
        // `AbstractCandleBlock.extinguish(null, ...)`
        world.set_block_state(&pos, unlit, BlockFlags::NOTIFY_ALL);
        world.play_sound(
            pumpkin_data::sound::Sound::BlockCandleExtinguish,
            pumpkin_data::sound::SoundCategory::Blocks,
            &pos.to_centered_f64(),
        );
        world.emit_game_event(
            pumpkin_data::game_event::GameEvent::BlockChange.name(),
            pos.to_centered_f64(),
        );
        return;
    }
    if crate::block::blocks::campfire::CampfireBlock::is_lit_campfire(block, state.id) {
        world.sync_world_event(pumpkin_data::world::WorldEvent::SoundExtinguishFire, pos, 0);
        // `CampfireBlock.douse`: heard with the thrower as source
        world.emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::BlockChange.name(),
            pos.to_centered_f64(),
            &crate::world::game_event::GameEventContext {
                source_entity: owner,
            },
        );
        let mut props = CampfireLikeProperties::from_state_id(state.id);
        props.lit = false;
        world.set_block_state(&pos, props.to_state_id(block), BlockFlags::NOTIFY_ALL);
    }
}

impl EntityBase for SplashPotionEntity {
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

        // Sync the item stack
        entity.set_synced_data(
            pumpkin_data::tracked_data::splash_potion::ITEM_STACK,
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

    #[allow(clippy::too_many_lines)]
    fn on_hit(&self, hit: crate::entity::projectile::ProjectileHit) {
        let world = self.get_entity().world.load();
        let hit_pos = hit.hit_pos();

        // Extinguish fire if it's a water potion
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
        let effects = PotionContents::read_potion_effects(&stack);
        let potion_bounds = self.get_entity().bounding_box.load();
        if effects.is_empty() {
            rehydrate_axolotls_around(&world, &potion_bounds, &stack, &[]);
            potion_splash_events(&world, self.get_entity(), &stack);
            return;
        }

        // Vanilla `ThrownSplashPotion.onHitAsPotion`: the distance between the boxes counts.
        let duration_scale = stack
            .get_data_component::<PotionDurationScaleImpl>()
            .map_or(1.0, |component| component.scale);
        let hit_bounds = potion_bounds.shift(hit_pos - self.get_entity().pos.load());
        let margin = super::compute_margin(self.get_entity());
        let mut affected: Vec<(Arc<dyn EntityBase>, f64)> = world
            .get_all_at_box(&hit_bounds.expand(4.0, 2.0, 4.0))
            .into_iter()
            .filter(|other| !other.is_spectator() && PotionContents::affects(other.as_ref()))
            .filter_map(|other| {
                let bounds = other
                    .get_entity()
                    .bounding_box
                    .load()
                    .expand(margin, margin, margin);
                let distance_squared = box_distance_squared(&hit_bounds, &bounds);
                (distance_squared < 16.0).then(|| (other, 1.0 - distance_squared.sqrt() / 4.0))
            })
            .collect();

        let mut removed_by_plugin: Vec<i32> = Vec::new();
        if let Some(server) = world.server.upgrade() {
            let mut event =
                crate::plugin::api::events::entity::potion_splash::PotionSplashEvent::new(
                    self.get_entity().entity_id,
                    BlockPos::floored_v(hit_pos),
                    stack.item.registry_key.to_string(),
                    affected
                        .iter()
                        .map(|(other, _)| other.get_entity().entity_id)
                        .collect(),
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
            if event.cancelled {
                potion_splash_events(&world, self.get_entity(), &stack);
                return;
            }
            affected.retain(|(other, _)| {
                let id = other.get_entity().entity_id;
                let kept = event.affected_entities.contains(&id);
                if !kept {
                    removed_by_plugin.push(id);
                }
                kept
            });
        }
        // Only a splash that no plugin cancelled rehydrates, and not the entities a plugin took
        // out of it.
        rehydrate_axolotls_around(&world, &potion_bounds, &stack, &removed_by_plugin);

        let effect_source: &dyn EntityBase = owner.as_deref().unwrap_or(self);
        for (other, scale) in affected {
            let Some(living) = other.get_living_entity() else {
                continue;
            };
            for &(effect_type, duration, amplifier, ambient, show_particles, _) in &effects {
                if effect_type.instantaneous {
                    living.apply_instantaneous_effect(
                        effect_type,
                        amplifier,
                        scale,
                        crate::entity::living::EffectSource {
                            direct: self,
                            owner: owner.as_deref(),
                        },
                    );
                    continue;
                }
                let duration = if duration == -1 || duration == 0 {
                    duration
                } else {
                    (scale * f64::from(duration) * f64::from(duration_scale) + 0.5) as i32
                };
                // `endsWithin(20)`
                if duration == -1 || duration > 20 {
                    living.add_effect_with_source(
                        pumpkin_data::potion::Effect {
                            effect_type,
                            duration,
                            amplifier,
                            ambient,
                            show_particles,
                            show_icon: show_particles,
                            blend: false,
                        },
                        Some(effect_source),
                    );
                }
            }
        }
        potion_splash_events(&world, self.get_entity(), &stack);
    }
}

/// Vanilla `AABB.distanceToSqr(AABB)`: the gap between two boxes.
fn box_distance_squared(a: &BoundingBox, b: &BoundingBox) -> f64 {
    let gap = |a_min: f64, a_max: f64, b_min: f64, b_max: f64| {
        (a_min - b_max).max(b_min - a_max).max(0.0)
    };
    let x = gap(a.min.x, a.max.x, b.min.x, b.max.x);
    let y = gap(a.min.y, a.max.y, b.min.y, b.max.y);
    let z = gap(a.min.z, a.max.z, b.min.z, b.max.z);
    x * x + y * y + z * z
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use pumpkin_data::{
        data_component::DataComponent, data_component_impl::PotionContentsImpl, entity::EntityType,
        item::Item, potion::Potion,
    };

    use super::*;
    use crate::entity::{ai::test_support::world, passive::axolotl::AxolotlEntity};
    use crate::item::items::glass_bottle::water_bottle;
    use pumpkin_util::math::vector3::Vector3;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn potion_stack(potion: &Potion) -> ItemStack {
        ItemStack::new_with_component(
            1,
            &Item::SPLASH_POTION,
            vec![(
                DataComponent::PotionContents,
                Some(Box::new(PotionContentsImpl {
                    potion_id: Some(i32::from(potion.id)),
                    custom_color: None,
                    custom_effects: Vec::new(),
                    custom_name: None,
                }) as Box<_>),
            )],
        )
    }

    fn axolotl_at(world: &Arc<crate::world::World>, x: f64, y: f64) -> Arc<AxolotlEntity> {
        let axolotl = AxolotlEntity::new(Entity::new(
            world.clone(),
            Vector3::new(x, y, 0.0),
            &EntityType::AXOLOTL,
        ));
        axolotl
            .get_entity()
            .air_supply
            .store(100, Ordering::Relaxed);
        world.spawn_entity(axolotl.clone());
        axolotl
    }

    /// Only the water potion is in the `rehydrates_axolotls` tag: not another potion, not a splash
    /// potion without potion contents.
    #[test]
    fn only_the_water_potion_rehydrates_axolotls() {
        assert!(rehydrates_axolotls(&potion_stack(&Potion::WATER)));
        assert!(rehydrates_axolotls(&water_bottle()));
        assert!(!rehydrates_axolotls(&potion_stack(&Potion::AWKWARD)));
        assert!(!rehydrates_axolotls(&ItemStack::new(
            1,
            &Item::SPLASH_POTION
        )));
    }

    /// A water potion gives 1800 air to the axolotls within 4 blocks sideways and 2 up or down of
    /// it and to no others, and another potion gives none.
    #[tokio::test]
    async fn splash_water_rehydrates_the_axolotls_around_it() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let near = axolotl_at(&world, 3.0, 64.0);
        let above = axolotl_at(&world, 0.0, 65.5);
        let too_high = axolotl_at(&world, 0.0, 68.0);
        let too_far = axolotl_at(&world, 8.0, 64.0);
        let potion = BoundingBox::new(
            Vector3::new(-0.125, 64.0, -0.125),
            Vector3::new(0.125, 64.25, 0.125),
        );

        rehydrate_axolotls_around(&world, &potion, &potion_stack(&Potion::AWKWARD), &[]);
        for axolotl in [&near, &above, &too_high, &too_far] {
            assert_eq!(axolotl.get_entity().air_supply.load(Ordering::Relaxed), 100);
        }

        let left_out = [above.get_entity().entity_id];
        rehydrate_axolotls_around(&world, &potion, &potion_stack(&Potion::WATER), &left_out);
        let airs: Vec<i32> = [&near, &above, &too_high, &too_far]
            .iter()
            .map(|axolotl| axolotl.get_entity().air_supply.load(Ordering::Relaxed))
            .collect();
        assert_eq!(airs, [1900, 100, 100, 100]);
        rehydrate_axolotls_around(&world, &potion, &potion_stack(&Potion::WATER), &[]);
        assert_eq!(above.get_entity().air_supply.load(Ordering::Relaxed), 1900);
        world.level.shutdown().await;
        Ok(())
    }

    /// A water potion that hits the ground rehydrates the axolotls around it through the real
    /// `on_hit` path, and a potion that is not in the tag does not.
    #[tokio::test]
    async fn a_thrown_water_potion_rehydrates_the_axolotls_it_lands_next_to() -> TestResult {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let throw = |stack: ItemStack| {
            let potion = SplashPotionEntity::new(Entity::new(
                world.clone(),
                Vector3::new(0.0, 64.0, 0.0),
                &EntityType::SPLASH_POTION,
            ));
            *potion
                .item_stack
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = stack;
            potion.on_hit(crate::entity::projectile::ProjectileHit::Block {
                pos: BlockPos(Vector3::new(0, 63, 0)),
                face: pumpkin_data::BlockDirection::Up,
                hit_pos: Vector3::new(0.0, 64.0, 0.0),
                normal: Vector3::new(0.0, 1.0, 0.0),
                world_border: false,
            });
        };
        let air =
            |axolotl: &Arc<AxolotlEntity>| axolotl.get_entity().air_supply.load(Ordering::Relaxed);
        let near = axolotl_at(&world, 2.0, 64.0);
        let far = axolotl_at(&world, 9.0, 64.0);

        throw(potion_stack(&Potion::AWKWARD));
        let awkward = (air(&near), air(&far));
        throw(potion_stack(&Potion::WATER));
        let water = (air(&near), air(&far));
        near.get_entity().air_supply.store(100, Ordering::Relaxed);
        let lingering = super::super::lingering_potion::LingeringPotionEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.0, 64.0, 0.0),
            &EntityType::LINGERING_POTION,
        ));
        lingering.set_item_stack(potion_stack(&Potion::WATER));
        lingering.on_hit(crate::entity::projectile::ProjectileHit::Block {
            pos: BlockPos(Vector3::new(0, 63, 0)),
            face: pumpkin_data::BlockDirection::Up,
            hit_pos: Vector3::new(0.0, 64.0, 0.0),
            normal: Vector3::new(0.0, 1.0, 0.0),
            world_border: false,
        });
        let lingering_water = (air(&near), air(&far));
        world.level.shutdown().await;

        assert_eq!(awkward, (100, 100));
        assert_eq!(water, (1900, 100));
        assert_eq!(lingering_water, (1900, 100));
        Ok(())
    }
}
