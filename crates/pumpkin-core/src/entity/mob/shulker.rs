use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};
use std::sync::{Arc, Weak};

use crossbeam::atomic::AtomicCell;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::damage::DamageType;
use pumpkin_data::entity::EntityType;
use pumpkin_data::game_event::GameEvent;
use pumpkin_data::sound::Sound;
use pumpkin_data::tag::Taggable;
use pumpkin_data::{Block, BlockDirection};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::java::client::play::CEntityPositionSync;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

use rand::RngExt;

use crate::block::entities::shulker_box::progress_delta_aabb;
use crate::entity::ai::behavior::hunting::{self, Hunt};
use crate::entity::ai::control::{Control, LookControlTrait};
use crate::entity::ai::goal::look_around::RandomLookAroundGoal;
use crate::entity::ai::goal::look_at_entity::LookAtEntityGoal;
use crate::entity::ai::goal::revenge::RevengeGoal;
use crate::entity::ai::goal::{Controls, Goal, to_goal_ticks};
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::attributes::{Modifier, ModifierOperation};
use crate::entity::mob::spawn::{EntitySpawnReason, SpawnGroupData};
use crate::entity::mob::{Mob, MobEntity};
use crate::entity::projectile::shulker_bullet::ShulkerBulletEntity;
use crate::entity::{Entity, EntityBase};
use crate::world::World;

const DEFAULT_ATTACH_FACE: BlockDirection = BlockDirection::Down;
const NO_COLOR: u8 = 16;
const PEEK_PER_TICK: f32 = 0.05;
const MAX_TELEPORT_DISTANCE: i32 = 8;
const COVERED_ARMOR_MODIFIER_ID: &str = "minecraft:covered";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X = 0,
    Y = 1,
    Z = 2,
}

trait BlockDirectionExt {
    fn axis_of(self) -> Axis;
}

impl BlockDirectionExt for BlockDirection {
    fn axis_of(self) -> Axis {
        match self {
            Self::East | Self::West => Axis::X,
            Self::Up | Self::Down => Axis::Y,
            Self::North | Self::South => Axis::Z,
        }
    }
}

/// Vanilla `ShulkerNearestAttackGoal`: players, but never on peaceful.
const SHULKER_HUNTS: &[Hunt] = &[Hunt::new(2, TargetMatch::Type(&EntityType::PLAYER), true)
    .gated_by(|mob| {
        mob.get_entity().world.load().level_info.load().difficulty
            != pumpkin_util::Difficulty::Peaceful
    })];

/// Vanilla `getTargetSearchArea` of the shulker target goals: only 4 blocks out along the
/// axis of its attach face.
fn shulker_target_search_area(
    mob: &dyn Mob,
    follow: f64,
) -> pumpkin_util::math::boundingbox::BoundingBox {
    let bbox = mob.get_entity().bounding_box.load();
    let face = mob
        .cast_any()
        .downcast_ref::<ShulkerEntity>()
        .map_or(DEFAULT_ATTACH_FACE, ShulkerEntity::get_attach_face);
    match face {
        BlockDirection::East | BlockDirection::West => bbox.expand(4.0, follow, follow),
        BlockDirection::North | BlockDirection::South => bbox.expand(follow, follow, 4.0),
        BlockDirection::Up | BlockDirection::Down => bbox.expand(follow, 4.0, follow),
    }
}

pub struct ShulkerEntity {
    pub mob_entity: MobEntity,
    attach_face: AtomicU8,
    peek_amount: AtomicU8,
    color: AtomicU8,
    current_peek_amount: AtomicCell<f32>,
    prev_peek_amount: AtomicCell<f32>,
    last_block_pos: AtomicCell<Option<BlockPos>>,
}

/// Vanilla `getPhysicalPeek`: how far the lid is out for a peek amount.
fn physical_peek(amount: f32) -> f32 {
    ((0.5 + amount) * std::f32::consts::PI)
        .sin()
        .mul_add(-0.5, 0.5)
}

/// Vanilla `entityCanStandOnFace`: the collision shape fills this side, so leaves count and
/// mud or soul sand do not.
fn has_full_collision_face(state: &pumpkin_data::BlockState, face: BlockDirection) -> bool {
    let mut touches = false;
    for shape in state.get_block_collision_shapes() {
        let (min, max) = (shape.min, shape.max);
        let full = |low: f64, high: f64| low <= 0.0 && high >= 1.0;
        let (touching, covers) = match face {
            BlockDirection::Down => (min.y <= 0.0, full(min.x, max.x) && full(min.z, max.z)),
            BlockDirection::Up => (max.y >= 1.0, full(min.x, max.x) && full(min.z, max.z)),
            BlockDirection::North => (min.z <= 0.0, full(min.x, max.x) && full(min.y, max.y)),
            BlockDirection::South => (max.z >= 1.0, full(min.x, max.x) && full(min.y, max.y)),
            BlockDirection::West => (min.x <= 0.0, full(min.z, max.z) && full(min.y, max.y)),
            BlockDirection::East => (max.x >= 1.0, full(min.z, max.z) && full(min.y, max.y)),
        };
        if touching && covers {
            return true;
        }
        touches |= touching;
    }
    // Sides made of several boxes, like the back of stairs
    touches && state.is_side_solid(face)
}

impl ShulkerEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let shulker = Self {
            mob_entity,
            attach_face: AtomicU8::new(DEFAULT_ATTACH_FACE as u8),
            peek_amount: AtomicU8::new(0),
            color: AtomicU8::new(NO_COLOR),
            current_peek_amount: AtomicCell::new(0.0),
            prev_peek_amount: AtomicCell::new(0.0),
            last_block_pos: AtomicCell::new(None),
        };
        let entity = &shulker.mob_entity.living_entity.entity;
        // Onto the block grid, which `Entity::set_pos` does for shulkers
        entity.set_pos(entity.pos.load());
        *shulker
            .mob_entity
            .look_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Box::new(ShulkerLookControl::default());
        let mob_arc = Arc::new(shulker);
        let mob_weak: Weak<dyn Mob> = {
            let mob_arc: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_arc)
        };

        {
            let goal_selector = &mob_arc.mob_entity.goals_selector;
            let target_selector = &mob_arc.mob_entity.target_selector;

            goal_selector.add_goal(
                1,
                LookAtEntityGoal::with_default(mob_weak, &EntityType::PLAYER, 8.0),
            );
            goal_selector.add_goal(
                4,
                Box::new(ShulkerAttackGoal::new(Arc::downgrade(&mob_arc))),
            );
            goal_selector.add_goal(7, Box::new(ShulkerPeekGoal::new(Arc::downgrade(&mob_arc))));
            goal_selector.add_goal(8, Box::new(RandomLookAroundGoal::default()));

            target_selector.add_goal(
                1,
                Box::new(
                    RevengeGoal::new(true)
                        .ignoring(|entity_type| entity_type == &EntityType::SHULKER)
                        .alerting_others(),
                ),
            );
            hunting::apply(target_selector, &mob_arc.mob_entity, SHULKER_HUNTS);
            // Vanilla `ShulkerDefenseAttackGoal`: a shulker on a team attacks enemies, searched
            // in a box flattened to 4 blocks along its attach face.
            target_selector.add_goal(
                3,
                Box::new(
                    crate::entity::ai::goal::active_target::ActiveTargetGoal::new(
                        &mob_arc.mob_entity,
                        TargetMatch::Enemy,
                        10,
                        true,
                        false,
                        None::<
                            fn(&crate::entity::living::LivingEntity, &crate::world::World) -> bool,
                        >,
                    ),
                )
                .gated_by(|mob| mob.get_team_name().is_some())
                .searching_in(shulker_target_search_area),
            );
        };

        mob_arc
    }

    pub fn get_attach_face(&self) -> BlockDirection {
        BlockDirection::try_from(i32::from(self.attach_face.load(Ordering::Relaxed)))
            .unwrap_or(DEFAULT_ATTACH_FACE)
    }

    pub fn set_attach_face(&self, face: BlockDirection) {
        self.attach_face.store(face as u8, Ordering::Relaxed);
        self.mob_entity.living_entity.entity.set_synced_data(
            pumpkin_data::tracked_data::shulker::ATTACH_FACE_ID,
            VarInt(face as i32),
        );
        self.update_bounding_box();
    }

    fn scale(&self) -> f32 {
        self.mob_entity
            .living_entity
            .entity
            .entity_dimension
            .load()
            .width
    }

    /// Vanilla `Shulker.makeBoundingBox`: the shell grows away from its attach face as it opens.
    fn update_bounding_box(&self) {
        let entity = &self.mob_entity.living_entity.entity;
        entity.bounding_box.store(progress_delta_aabb(
            self.scale(),
            self.get_attach_face().opposite(),
            -1.0,
            physical_peek(self.current_peek_amount.load()),
            entity.pos.load(),
        ));
    }

    pub fn get_color(&self) -> Option<u8> {
        let c = self.color.load(Ordering::Relaxed);
        if c == NO_COLOR { None } else { Some(c) }
    }

    pub fn set_color(&self, color: Option<u8>) {
        let val = color.unwrap_or(NO_COLOR);
        self.color.store(val, Ordering::Relaxed);
        let entity = &self.mob_entity.living_entity.entity;
        entity.set_synced_data(pumpkin_data::tracked_data::shulker::COLOR, val as i8);
    }

    pub fn get_raw_peek(&self) -> u8 {
        self.peek_amount.load(Ordering::Relaxed)
    }

    /// Vanilla `Shulker.setRawPeekAmount`: a closed shell is worth 20 armor.
    pub fn set_raw_peek(&self, amount: u8) {
        let living = &self.mob_entity.living_entity;
        living.update_attribute(&Attributes::ARMOR, |armor| {
            if amount == 0 {
                armor.add_or_replace_permanent_modifier(Modifier {
                    id: COVERED_ARMOR_MODIFIER_ID.to_string(),
                    amount: 20.0,
                    operation: ModifierOperation::Add,
                });
            } else {
                armor.remove_modifier(COVERED_ARMOR_MODIFIER_ID);
            }
        });
        crate::entity::attributes::send_attribute_updates_for_living(
            living,
            vec![Attributes::ARMOR],
        );

        let (sound, event) = if amount == 0 {
            (Sound::EntityShulkerClose, GameEvent::ContainerClose)
        } else {
            (Sound::EntityShulkerOpen, GameEvent::ContainerOpen)
        };
        self.play_entity_sound(sound, 1.0, 1.0);
        let entity = &living.entity;
        entity.world.load().emit_game_event_with_context(
            event.name(),
            entity.pos.load(),
            &crate::world::game_event::GameEventContext {
                source_entity: Some(self),
            },
        );
        self.set_peek_data(amount);
    }

    /// The tracked value alone, as vanilla sets it after a teleport: no sound, no armor change.
    fn set_peek_data(&self, amount: u8) {
        self.peek_amount.store(amount, Ordering::Relaxed);
        self.mob_entity
            .living_entity
            .entity
            .set_synced_data(pumpkin_data::tracked_data::shulker::PEEK_ID, amount);
    }

    pub fn is_closed(&self) -> bool {
        self.peek_amount.load(Ordering::Relaxed) == 0
    }

    fn update_peek_amount(&self) -> bool {
        let current = self.current_peek_amount.load();
        self.prev_peek_amount.store(current);
        let target = f32::from(self.get_raw_peek()) * 0.01;

        if (current - target).abs() < 1e-6 {
            return false;
        }

        let new = if current > target {
            (current - PEEK_PER_TICK).max(target)
        } else {
            (current + PEEK_PER_TICK).min(target)
        };

        self.current_peek_amount.store(new);
        true
    }

    /// Vanilla `onPeekAmountChange`: the rising lid pushes what stands in its way.
    fn push_entities_aside(&self) {
        let physical = physical_peek(self.current_peek_amount.load());
        let physical_old = physical_peek(self.prev_peek_amount.load());
        let scale = self.scale();
        let push = (physical - physical_old) * scale;
        if push <= 0.0 {
            return;
        }
        let entity = &self.mob_entity.living_entity.entity;
        let direction = self.get_attach_face().opposite();
        let area = progress_delta_aabb(scale, direction, physical_old, physical, entity.pos.load());
        let step = direction.to_offset();
        let movement = Vector3::new(
            f64::from(push * step.x as f32),
            f64::from(push * step.y as f32),
            f64::from(push * step.z as f32),
        );
        for other in entity.world.load().get_entities_at_box(&area) {
            let base = other.get_entity();
            if base.entity_id == entity.entity_id
                || base.entity_type == &EntityType::SHULKER
                || other.is_spectator()
                || base.no_physics.load(Ordering::Relaxed)
                || base.is_passenger_of_same_vehicle(entity)
            {
                continue;
            }
            base.move_pushed(other.as_ref(), movement, false);
        }
    }

    /// Vanilla `findAttachableSurface`.
    fn find_attachable_face(&self, pos: &BlockPos) -> Option<BlockDirection> {
        BlockDirection::all()
            .into_iter()
            .find(|face| self.can_stay_at(pos, *face))
    }

    /// Vanilla `canStayAt`: a full face to hold on to and room to open completely.
    fn can_stay_at(&self, pos: &BlockPos, face: BlockDirection) -> bool {
        let entity = &self.mob_entity.living_entity.entity;
        let world = entity.world.load();

        let (block, state) = world.get_block_and_state(pos);
        let own_piston = block == &Block::MOVING_PISTON && *pos == entity.block_pos.load();
        if !state.is_air() && !own_piston {
            return false;
        }
        let opposite = face.opposite();
        if !has_full_collision_face(world.get_block_state(&pos.offset_direction(face)), opposite) {
            return false;
        }
        let fully_opened = progress_delta_aabb(
            self.scale(),
            opposite,
            -1.0,
            1.0,
            Vector3::new(
                f64::from(pos.0.x) + 0.5,
                f64::from(pos.0.y),
                f64::from(pos.0.z) + 0.5,
            ),
        )
        .contract_all(1.0e-6);
        world.no_collision(self, fully_opened)
    }

    fn find_new_attachment(&self) {
        let pos = self.mob_entity.living_entity.entity.block_pos.load();
        if let Some(dir) = self.find_attachable_face(&pos) {
            self.set_attach_face(dir);
        } else {
            self.teleport_somewhere();
        }
    }

    /// Vanilla `Shulker.teleportSomewhere`: five tries within 8 blocks.
    pub fn teleport_somewhere(&self) -> bool {
        let entity = &self.mob_entity.living_entity.entity;
        if self.mob_entity.is_no_ai() || !entity.is_alive() {
            return false;
        }
        let base_pos = entity.block_pos.load();
        let world = entity.world.load_full();

        for _ in 0..5 {
            let mut random = self.get_random();
            let mut offset = || random.random_range(-MAX_TELEPORT_DISTANCE..=MAX_TELEPORT_DISTANCE);
            let candidate = BlockPos::new(
                base_pos.0.x + offset(),
                base_pos.0.y + offset(),
                base_pos.0.z + offset(),
            );
            drop(random);

            if candidate.0.y <= world.get_bottom_y()
                || !world.get_block_state(&candidate).is_air()
                || !world
                    .worldborder
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .contains_block(candidate.0.x, candidate.0.z)
                || !world.no_collision(
                    self,
                    BoundingBox::from_block(&candidate).contract_all(1.0e-6),
                )
            {
                continue;
            }
            let Some(dir) = self.find_attachable_face(&candidate) else {
                continue;
            };
            if world
                .get_block(&candidate.offset_direction(dir))
                .has_tag(&pumpkin_data::tag::Block::MINECRAFT_SHULKER_DOES_NOT_TELEPORT_TO)
            {
                continue;
            }
            let new_pos = Vector3::new(
                f64::from(candidate.0.x) + 0.5,
                f64::from(candidate.0.y),
                f64::from(candidate.0.z) + 0.5,
            );
            entity.stop_riding();

            // Vanilla `Shulker.teleportSomewhere`: the sound plays before moving, from the
            // old spot; `TELEPORT` and the particles (event 2016) start there too.
            self.set_attach_face(dir);
            self.play_entity_sound(Sound::EntityShulkerTeleport, 1.0, 1.0);
            entity.set_pos(new_pos);
            self.update_bounding_box();
            world.emit_game_event_with_context(
                pumpkin_data::game_event::GameEvent::Teleport.name(),
                base_pos.to_centered_f64(),
                &crate::world::game_event::GameEventContext {
                    source_entity: Some(self as &dyn crate::entity::EntityBase),
                },
            );
            world.sync_world_event(
                pumpkin_data::world::WorldEvent::ParticlesShulkerTeleport,
                base_pos,
                base_pos.pack_difference_in_position(&entity.block_pos.load(), 8, 8, 8),
            );

            let chunk_pos = entity.chunk_pos.load();
            world.broadcast_to_chunk(
                chunk_pos,
                &CEntityPositionSync::new(
                    entity.entity_id.into(),
                    new_pos,
                    Vector3::new(0.0, 0.0, 0.0),
                    entity.yaw.load(),
                    entity.pitch.load(),
                    entity.head_yaw.load(),
                    entity.on_ground.load(Ordering::Relaxed),
                ),
            );

            entity.last_sent_pos.store(new_pos);

            self.set_peek_data(0);
            self.last_block_pos.store(Some(candidate));
            self.mob_entity.set_target(None);

            return true;
        }
        false
    }

    /// Vanilla `Shulker.hitByShulkerBullet`: an open shulker that manages to teleport leaves a
    /// copy behind, less often the more shulkers are near.
    fn hit_by_shulker_bullet(&self) {
        let entity = &self.mob_entity.living_entity.entity;
        let old_pos = entity.pos.load();
        let old_box = entity.bounding_box.load();
        if self.is_closed() || !self.teleport_somewhere() {
            return;
        }
        let world = entity.world.load_full();
        let nearby = world
            .get_entities_at_box(&old_box.expand(8.0, 8.0, 8.0))
            .iter()
            .filter(|other| {
                other.get_entity().entity_type == &EntityType::SHULKER
                    && other.get_entity().is_alive()
            })
            .count();
        let fail_chance = (nearby as f32 - 1.0) / 5.0;
        if rand::rng().random::<f32>() < fail_chance {
            return;
        }
        let baby = crate::entity::r#type::from_type(
            &EntityType::SHULKER,
            old_pos,
            &world,
            uuid::Uuid::new_v4(),
        );
        if let Some(shulker) = baby.cast_any().downcast_ref::<Self>() {
            shulker.set_color(self.get_color());
        }
        // Paper `ShulkerDuplicateEvent`
        if world
            .entity_event(entity.entity_id, |parent| {
                crate::plugin::api::events::entity::shulker_duplicate::ShulkerDuplicateEvent {
                    entity: baby.clone(),
                    parent,
                    cancelled: false,
                }
            })
            .is_some_and(|event| event.cancelled)
        {
            return;
        }
        world.spawn_entity(baby);
    }
}

impl Mob for ShulkerEntity {
    fn mob_set_variant_name(&self, name: &str) {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if let Some(color) = pumpkin_data::dye_color::DyeColor::by_name(name) {
            self.set_color(Some(color.id()));
        }
    }

    fn mob_get_component(
        &self,
        component: pumpkin_data::data_component::DataComponent,
    ) -> Option<Box<dyn pumpkin_data::data_component_impl::DataComponentImpl>> {
        use pumpkin_data::{data_component::DataComponent, data_component_impl::ShulkerColorImpl};
        let color = self.get_color()?;
        (component == DataComponent::ShulkerColor).then(|| {
            Box::new(ShulkerColorImpl {
                value: pumpkin_data::dye_color::DyeColor::from(color).name().into(),
            }) as Box<_>
        })
    }

    /// Vanilla `AbstractGolem.getAmbientSoundInterval`.
    fn get_ambient_sound_interval(&self) -> i32 {
        crate::entity::passive::abstract_golem::AMBIENT_SOUND_INTERVAL
    }

    fn as_custom_sound(&self) -> Option<&dyn crate::entity::custom_sound::CustomSound> {
        Some(self)
    }

    /// Vanilla `AbstractGolem.removeWhenFarAway`: never despawns for distance.
    fn remove_when_far_away(&self, _distance_sq: f64) -> bool {
        false
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        nbt.put_byte("AttachFace", self.attach_face.load(Ordering::Relaxed) as i8);
        nbt.put_byte("Peek", self.peek_amount.load(Ordering::Relaxed) as i8);
        nbt.put_byte("Color", self.color.load(Ordering::Relaxed) as i8);
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        self.set_attach_face(
            nbt.get_byte("AttachFace")
                .and_then(|face| BlockDirection::try_from(i32::from(face)).ok())
                .unwrap_or(DEFAULT_ATTACH_FACE),
        );
        self.set_peek_data(nbt.get_byte("Peek").unwrap_or(0) as u8);
        self.set_color(Some(nbt.get_byte("Color").map_or(NO_COLOR, |c| c as u8)));
    }

    /// Vanilla `Shulker.finalizeSpawn`.
    fn finalize_spawn(
        &self,
        world: &Arc<World>,
        _reason: EntitySpawnReason,
        group_data: Option<SpawnGroupData>,
    ) -> Option<SpawnGroupData> {
        let entity = self.get_entity();
        entity.yaw.store(0.0);
        entity.head_yaw.store(0.0);
        self.default_finalize_spawn(world, group_data)
    }

    /// Vanilla `ShulkerBodyRotationControl` does nothing.
    fn ticks_body_rotation(&self) -> bool {
        false
    }

    /// Vanilla `Shulker.playAmbientSound`: quiet while closed.
    fn play_ambient_sound(&self) {
        if !self.is_closed()
            && let Some(sound) = self.get_ambient_sound()
        {
            self.make_sound(sound);
        }
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.mob_entity
    }

    fn get_mob_gravity(&self) -> f64 {
        0.0
    }

    fn mob_can_be_collided_with(&self, _other: Option<&dyn EntityBase>) -> bool {
        self.mob_entity.living_entity.entity.is_alive()
    }

    fn mob_tick(&self, _caller: &dyn EntityBase) {
        let entity = &self.mob_entity.living_entity.entity;

        if !entity.is_alive() {
            return;
        }

        entity.velocity.store(Vector3::new(0.0, 0.0, 0.0));

        // Vanilla `Shulker.setPos`: any other way to a new block closes the shell
        let pos = entity.block_pos.load();
        if self
            .last_block_pos
            .swap(Some(pos))
            .is_some_and(|last| last != pos)
        {
            self.set_peek_data(0);
        }
        if entity.has_vehicle() {
            // Vanilla `Shulker.startRiding`
            if self.get_attach_face() != BlockDirection::Down {
                self.set_attach_face(BlockDirection::Down);
            }
        } else if !self.can_stay_at(&pos, self.get_attach_face()) {
            self.find_new_attachment();
        }
        let changed = self.update_peek_amount();
        self.update_bounding_box();
        if changed {
            self.push_entities_aside();
        }
        // A shulker never counts as stepping, so it cracks the ice below by hand.
        if self.get_attach_face() == BlockDirection::Down {
            let world = entity.world.load_full();
            let below = entity.block_pos.load().down();
            let (block, state) = world.get_block_and_state(&below);
            if block == &Block::BRITTLE_ICE {
                world
                    .block_registry
                    .on_entity_step(block, &world, self, &below, state, false);
            }
        }
    }

    fn on_damage(&self, damage_type: DamageType, source: Option<&dyn EntityBase>) {
        // Vanilla `Shulker.hurtServer`: a hurt shulker below half health may teleport,
        // otherwise a shulker bullet hit may duplicate it
        let living = &self.mob_entity.living_entity;
        if living.health.load() < living.get_max_health() * 0.5
            && rand::rng().random_range(0..4) == 0
        {
            self.teleport_somewhere();
        } else if pumpkin_data::tag::Taggable::has_tag(
            &damage_type,
            &pumpkin_data::tag::DamageType::MINECRAFT_IS_PROJECTILE,
        ) && source
            .is_some_and(|direct| direct.get_entity().entity_type == &EntityType::SHULKER_BULLET)
        {
            self.hit_by_shulker_bullet();
        }
    }

    /// Vanilla `Shulker.hurtServer`: arrows and tridents bounce off a closed shell.
    fn pre_damage(&self, _damage_type: DamageType, source: Option<&dyn EntityBase>) -> bool {
        !(self.is_closed()
            && source.is_some_and(|direct| {
                let entity_type = direct.get_entity().entity_type;
                entity_type == &EntityType::ARROW
                    || entity_type == &EntityType::SPECTRAL_ARROW
                    || entity_type == &EntityType::TRIDENT
            }))
    }
}

/// Vanilla `ShulkerLookControl`: looks around the axis of the attach face, never up or down.
#[derive(Default)]
struct ShulkerLookControl {
    position: Vector3<f64>,
    max_yaw_change: f32,
    look_at_timer: i32,
}

impl ShulkerLookControl {
    fn target_yaw(&self, shulker: &ShulkerEntity) -> Option<f32> {
        let entity = shulker.get_entity();
        let pos = entity.pos.load();
        let x = self.position.x - pos.x;
        let y = self.position.y - entity.get_eye_y();
        let z = self.position.z - pos.z;
        let (right, forward) = match shulker.get_attach_face().opposite() {
            BlockDirection::Up => (x, z),
            BlockDirection::Down => (x, -z),
            side => {
                let normal = side.to_offset();
                (x * f64::from(normal.z) - z * f64::from(normal.x), -y)
            }
        };
        (right.abs() > 1.0e-5 || forward.abs() > 1.0e-5)
            .then(|| (-right).atan2(forward).to_degrees() as f32)
    }
}

impl Control for ShulkerLookControl {}

impl LookControlTrait for ShulkerLookControl {
    fn wanted_position(&self) -> Option<Vector3<f64>> {
        Some(self.position)
    }

    fn is_looking_at_target(&self) -> bool {
        self.look_at_timer > 0
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let entity = mob.get_entity();
        entity.set_pitch(0.0);
        let (target, max_change) = if self.look_at_timer > 0 {
            self.look_at_timer -= 1;
            let yaw = mob
                .cast_any()
                .downcast_ref::<ShulkerEntity>()
                .and_then(|shulker| self.target_yaw(shulker));
            (yaw, self.max_yaw_change)
        } else {
            (Some(entity.body_yaw.load()), 10.0)
        };
        if let Some(yaw) = target {
            entity
                .head_yaw
                .store(self.change_angle(entity.head_yaw.load(), yaw, max_change));
        }
    }

    fn look_at_with_range(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        max_yaw_change: f32,
        _max_pitch_change: f32,
    ) {
        self.position = Vector3::new(x, y, z);
        self.max_yaw_change = max_yaw_change;
        self.look_at_timer = 2;
    }
}

fn is_peaceful(mob: &dyn Mob) -> bool {
    mob.get_entity().world.load().level_info.load().difficulty == pumpkin_util::Difficulty::Peaceful
}

struct ShulkerAttackGoal {
    shulker: Weak<ShulkerEntity>,
    attack_cooldown: AtomicI32,
}

impl ShulkerAttackGoal {
    const fn new(shulker: Weak<ShulkerEntity>) -> Self {
        Self {
            shulker,
            attack_cooldown: AtomicI32::new(20),
        }
    }
}

impl Goal for ShulkerAttackGoal {
    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::LOOK
    }

    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let target = mob.get_mob_entity().get_target();
        target
            .as_ref()
            .is_some_and(|t| t.get_living_entity().is_some_and(|l| l.entity.is_alive()))
            && !is_peaceful(mob)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.can_start(mob)
    }

    fn start(&mut self, _mob: &dyn Mob) {
        self.attack_cooldown.store(20, Ordering::Relaxed);
        if let Some(shulker) = self.shulker.upgrade() {
            shulker.set_raw_peek(100);
        }
    }

    fn stop(&mut self, _mob: &dyn Mob) {
        if let Some(shulker) = self.shulker.upgrade() {
            shulker.set_raw_peek(0);
        }
    }

    fn should_run_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let Some(shulker) = self.shulker.upgrade() else {
            return;
        };
        if is_peaceful(mob) {
            return;
        }
        let cooldown = self.attack_cooldown.fetch_sub(1, Ordering::Relaxed) - 1;
        let mob_entity = mob.get_mob_entity();
        let Some(target) = mob_entity.get_target() else {
            return;
        };
        mob_entity
            .look_control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .look_at_entity_with_range(&target, 180.0, 180.0);

        let entity = &mob_entity.living_entity.entity;
        let dist_sq = entity
            .pos
            .load()
            .squared_distance_to_vec(&target.get_entity().pos.load());
        if dist_sq >= 400.0 {
            mob_entity.set_target(None);
            return;
        }

        if cooldown <= 0 {
            let new_cd = 20 + mob.get_random().random_range(0..10) * 10;
            self.attack_cooldown.store(new_cd, Ordering::Relaxed);

            let world = entity.world.load();
            let bullet = ShulkerBulletEntity::new(
                entity,
                target.get_entity(),
                shulker.get_attach_face().axis_of(),
            );
            world.spawn_entity(Arc::new(bullet));

            let pitch =
                1.0 + (mob.get_random().random::<f32>() - mob.get_random().random::<f32>()) * 0.2;
            shulker.play_entity_sound(Sound::EntityShulkerShoot, 2.0, pitch);
        }
    }
}

struct ShulkerPeekGoal {
    shulker: Weak<ShulkerEntity>,
    peek_time: AtomicI32,
}

impl ShulkerPeekGoal {
    const fn new(shulker: Weak<ShulkerEntity>) -> Self {
        Self {
            shulker,
            peek_time: AtomicI32::new(0),
        }
    }
}

impl Goal for ShulkerPeekGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let Some(shulker) = self.shulker.upgrade() else {
            return false;
        };
        let has_target = mob.get_mob_entity().get_target().is_some();
        if has_target {
            return false;
        }
        if mob.get_random().random_range(0..to_goal_ticks(40)) != 0 {
            return false;
        }
        let pos = mob.get_mob_entity().living_entity.entity.block_pos.load();
        let face = shulker.get_attach_face();
        shulker.can_stay_at(&pos, face)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        let has_target = mob.get_mob_entity().get_target().is_some();
        !has_target && self.peek_time.load(Ordering::Relaxed) > 0
    }

    fn start(&mut self, mob: &dyn Mob) {
        let duration = to_goal_ticks(20 * (1 + mob.get_random().random_range(0..3)));
        self.peek_time.store(duration, Ordering::Relaxed);
        if let Some(shulker) = self.shulker.upgrade() {
            shulker.set_raw_peek(30);
        }
    }

    fn stop(&mut self, _mob: &dyn Mob) {
        let Some(shulker) = self.shulker.upgrade() else {
            return;
        };
        let has_target = shulker.mob_entity.get_target().is_some();
        if !has_target {
            shulker.set_raw_peek(0);
        }
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        self.peek_time.fetch_sub(1, Ordering::Relaxed);
    }
}

trait BlockPosExt {
    fn offset_direction(&self, dir: BlockDirection) -> Self;
}

impl BlockPosExt for BlockPos {
    fn offset_direction(&self, dir: BlockDirection) -> Self {
        let offset = dir.to_offset();
        Self::new(
            self.0.x + offset.x,
            self.0.y + offset.y,
            self.0.z + offset.z,
        )
    }
}

impl crate::entity::custom_sound::CustomSound for ShulkerEntity {
    fn death_sound(&self) -> Option<pumpkin_data::sound::Sound> {
        None
    }

    /// Vanilla `Shulker.getHurtSound`: a different sound while the shell is closed.
    fn hurt_sound(&self) -> Option<pumpkin_data::sound::Sound> {
        Some(if self.is_closed() {
            pumpkin_data::sound::Sound::EntityShulkerHurtClosed
        } else {
            pumpkin_data::sound::Sound::EntityShulkerHurt
        })
    }
}

#[cfg(test)]
mod search_area_tests {
    use super::*;
    use crate::entity::ai::test_support::world;
    use pumpkin_util::math::vector3::Vector3;

    #[test]
    fn only_complete_collision_faces_hold_a_shulker() {
        let full = |block: &Block, face| has_full_collision_face(block.default_state, face);
        assert!(full(&Block::STONE, BlockDirection::Up));
        assert!(full(&Block::OAK_LEAVES, BlockDirection::North));
        assert!(!full(&Block::SOUL_SAND, BlockDirection::Up));
        assert!(!full(&Block::AIR, BlockDirection::Up));
        assert!(!full(&Block::OAK_FENCE, BlockDirection::Up));
    }

    #[tokio::test]
    async fn shell_grows_away_from_its_attach_face_and_armors_when_closed()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let shulker = ShulkerEntity::new(Entity::new(
            world,
            Vector3::new(0.2, 64.3, 0.9),
            &EntityType::SHULKER,
        ));
        let living = &shulker.mob_entity.living_entity;
        assert_eq!(living.entity.pos.load(), Vector3::new(0.5, 64.0, 0.5));

        shulker.set_raw_peek(0);
        assert!((living.get_attribute_value(&Attributes::ARMOR) - 20.0).abs() < 1.0e-6);
        shulker.set_raw_peek(100);
        assert!(living.get_attribute_value(&Attributes::ARMOR).abs() < 1.0e-6);

        while shulker.update_peek_amount() {}
        shulker.set_attach_face(BlockDirection::Down);
        let open = living.entity.bounding_box.load();
        assert!((open.min.y - 64.0).abs() < 1.0e-5 && (open.max.y - 66.0).abs() < 1.0e-5);
        shulker.set_attach_face(BlockDirection::Up);
        let open = living.entity.bounding_box.load();
        assert!((open.min.y - 63.0).abs() < 1.0e-5 && (open.max.y - 65.0).abs() < 1.0e-5);
        Ok(())
    }

    #[tokio::test]
    async fn target_box_is_flattened_along_the_attach_face()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = world(&folder);
        let shulker = ShulkerEntity::new(Entity::new(
            world.clone(),
            Vector3::new(0.5, 64.0, 0.5),
            &EntityType::SHULKER,
        ));
        let bbox = shulker.mob_entity.living_entity.entity.bounding_box.load();
        let grown = |face| {
            shulker.set_attach_face(face);
            let area = shulker_target_search_area(&*shulker, 16.0);
            (
                bbox.min.x - area.min.x,
                bbox.min.y - area.min.y,
                bbox.min.z - area.min.z,
            )
        };
        let down = grown(BlockDirection::Down);
        let east = grown(BlockDirection::East);
        let north = grown(BlockDirection::North);
        world.level.shutdown().await;

        assert_eq!(down, (16.0, 4.0, 16.0));
        assert_eq!(east, (4.0, 16.0, 16.0));
        assert_eq!(north, (16.0, 16.0, 4.0));
        Ok(())
    }
}
