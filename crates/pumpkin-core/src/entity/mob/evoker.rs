use rand::RngExt;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use uuid::Uuid;

use pumpkin_data::entity::EntityType;
use pumpkin_data::sound::Sound;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::ai::behavior::fleeing::{self, Flee};
use crate::entity::ai::behavior::hunting::{self, Hunt};
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::{
    Entity, EntityBase,
    ai::goal::{
        Controls, Goal, look_at_entity::LookAtEntityGoal, swim::SwimGoal,
        wander_around::WanderAroundGoal,
    },
    mob::{
        Mob, MobEntity,
        patrol::{LongDistancePatrolGoal, PatrolData, PatrollingMonster},
        raider::{
            self, ObtainRaidLeaderBannerGoal, PathfindToRaidGoal, Raider, RaiderCelebrationGoal,
            RaiderData, RaiderMoveThroughVillageGoal,
        },
    },
    projectile::evoker_fangs::EvokerFangsEntity,
    r#type::from_type,
};

pub use crate::entity::mob::spellcaster::IllagerSpell;
use crate::entity::mob::spellcaster::SpellcasterData;

const EVOKER_FLEES: &[Flee] = &[
    Flee::new(2, TargetMatch::Type(&EntityType::PLAYER), 8.0, 0.6, 1.0),
    raider::flee_creaking(3, 0.6, 1.0),
];

const EVOKER_HUNTS: &[Hunt] = &[
    Hunt::new(2, TargetMatch::Type(&EntityType::PLAYER), true).forget_unseen_after(300),
    Hunt::new(3, TargetMatch::VILLAGER_LIKE, false).forget_unseen_after(300),
    Hunt::new(3, TargetMatch::Type(&EntityType::IRON_GOLEM), false),
];

pub struct EvokerEntity {
    pub mob_entity: MobEntity,
    pub raider_data: RaiderData,
    spellcaster: SpellcasterData,
    wololo_target_id: Arc<Mutex<Option<i32>>>,
}

impl EvokerEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let evoker = Self {
            mob_entity,
            raider_data: RaiderData::default(),
            spellcaster: SpellcasterData::new(Sound::EntityEvokerCastSpell),
            wololo_target_id: Arc::new(Mutex::new(None)),
        };
        let mob_arc = Arc::new(evoker);
        let mob_weak: Weak<Self> = Arc::downgrade(&mob_arc);
        let mob_interface_weak: Weak<dyn Mob> = {
            let mob_dyn: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_dyn)
        };

        {
            let goal_selector = &mob_arc.mob_entity.goals_selector;

            // Vanilla `PatrollingMonster` and `Raider` goals first, then `Evoker`'s own.
            goal_selector.add_goal(4, Box::new(LongDistancePatrolGoal::new(0.7, 0.595)));
            goal_selector.add_goal(1, Box::new(ObtainRaidLeaderBannerGoal::default()));
            goal_selector.add_goal(3, Box::new(PathfindToRaidGoal::default()));
            goal_selector.add_goal(4, Box::new(RaiderMoveThroughVillageGoal::new(1.05)));
            goal_selector.add_goal(5, Box::new(RaiderCelebrationGoal));
            goal_selector.add_goal(0, Box::new(SwimGoal::default()));
            goal_selector.add_goal(1, Box::new(EvokerCastingSpellGoal::new(mob_weak.clone())));
            fleeing::apply(goal_selector, EVOKER_FLEES);
            goal_selector.add_goal(4, Box::new(EvokerSummonSpellGoal::new(mob_weak.clone())));
            goal_selector.add_goal(5, Box::new(EvokerAttackSpellGoal::new(mob_weak.clone())));
            goal_selector.add_goal(6, Box::new(EvokerWololoSpellGoal::new(mob_weak)));
            goal_selector.add_goal(8, Box::new(WanderAroundGoal::new(0.6)));
            goal_selector.add_goal(
                9,
                Box::new(LookAtEntityGoal::new(
                    mob_interface_weak.clone(),
                    &EntityType::PLAYER,
                    3.0,
                    1.0,
                    false,
                )),
            );
            goal_selector.add_goal(
                10,
                Box::new(LookAtEntityGoal::matching(
                    mob_interface_weak,
                    TargetMatch::Mob,
                    8.0,
                    0.02,
                    false,
                )),
            );

            let target_selector = &mob_arc.mob_entity.target_selector;
            target_selector.add_goal(1, raider::revenge_goal());
            hunting::apply(target_selector, &mob_arc.mob_entity, EVOKER_HUNTS);
        };

        mob_arc
    }

    pub fn is_casting_spell(&self) -> bool {
        self.spellcaster.is_casting_spell()
    }

    pub fn set_is_casting_spell(&self, spell: IllagerSpell) {
        self.spellcaster
            .set_is_casting_spell(&self.mob_entity.living_entity.entity, spell);
    }

    pub fn get_current_spell(&self) -> IllagerSpell {
        self.spellcaster.current_spell()
    }

    pub fn get_spell_casting_time(&self) -> i32 {
        self.spellcaster.spell_casting_time()
    }

    pub fn set_spell_casting_time(&self, ticks: i32) {
        self.spellcaster.set_spell_casting_time(ticks);
    }
}

impl Mob for EvokerEntity {
    fn can_attack(&self, target: &dyn EntityBase) -> bool {
        raider::illager_can_attack(self, target)
    }

    fn mob_considers_entity_as_ally(
        &self,
        other: &dyn EntityBase,
        _brain: Option<&crate::entity::ai::brain::BrainState>,
    ) -> Option<bool> {
        // Vanilla `Evoker.considersEntityAsAlly`: also its own vexes and those of its allies.
        Some(
            raider::illager_considers_ally(self, other)
                || other
                    .cast_any()
                    .downcast_ref::<crate::entity::mob::vex::VexEntity>()
                    .and_then(crate::entity::mob::vex::VexEntity::get_root_owner)
                    .is_some_and(|owner| {
                        owner.get_entity().entity_id == self.get_entity().entity_id
                            || raider::illager_considers_ally(self, owner.as_ref())
                    }),
        )
    }

    fn as_patrolling_monster(&self) -> Option<&dyn PatrollingMonster> {
        Some(self)
    }

    fn as_raider(&self) -> Option<&dyn Raider> {
        Some(self)
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        self.write_raider_nbt(nbt);
        self.spellcaster.write_nbt(nbt);
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        self.read_raider_nbt(nbt);
        self.spellcaster.read_nbt(nbt);
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.mob_entity
    }

    fn spellcaster_data(&self) -> Option<&SpellcasterData> {
        Some(&self.spellcaster)
    }

    fn mob_tick(&self, _caller: &dyn EntityBase) {
        self.spellcaster.tick();
    }
}

impl PatrollingMonster for EvokerEntity {
    fn get_patrol_data(&self) -> &PatrolData {
        &self.raider_data.patrol_data
    }
}

impl Raider for EvokerEntity {
    fn get_raider_data(&self) -> &RaiderData {
        &self.raider_data
    }

    fn get_celebrate_sound(&self) -> Sound {
        Sound::EntityEvokerCelebrate
    }
}

pub struct EvokerCastingSpellGoal {
    evoker: Weak<EvokerEntity>,
}

impl EvokerCastingSpellGoal {
    #[must_use]
    pub const fn new(evoker: Weak<EvokerEntity>) -> Self {
        Self { evoker }
    }
}

impl Goal for EvokerCastingSpellGoal {
    fn can_start(&mut self, _mob: &dyn Mob) -> bool {
        let Some(evoker) = self.evoker.upgrade() else {
            return false;
        };
        evoker.is_casting_spell()
    }

    fn should_continue(&mut self, _mob: &dyn Mob) -> bool {
        let Some(evoker) = self.evoker.upgrade() else {
            return false;
        };
        evoker.is_casting_spell()
    }

    /// Vanilla `SpellcasterCastingSpellGoal.start`: the caster stands still, which also ends a
    /// flee route the avoid goal left behind when this goal took over movement.
    fn start(&mut self, mob: &dyn Mob) {
        mob.get_mob_entity().steered().navigator().stop();
    }

    fn stop(&mut self, _mob: &dyn Mob) {
        if let Some(evoker) = self.evoker.upgrade() {
            evoker.set_is_casting_spell(IllagerSpell::None);
        }
    }

    /// Vanilla `EvokerCastingSpellGoal.tick`: face the target, or else the sheep being turned.
    fn tick(&mut self, mob: &dyn Mob) {
        let Some(evoker) = self.evoker.upgrade() else {
            return;
        };
        let look_target = evoker.mob_entity.get_target().or_else(|| {
            let wololo_id = *evoker
                .wololo_target_id
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            wololo_id.and_then(|id| mob.get_entity().world.load().get_entity_by_id(id))
        });
        if let Some(target) = look_target {
            mob.get_mob_entity()
                .look_control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .look_at_entity(mob, &target);
        }
    }

    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::LOOK
    }
}

pub struct EvokerAttackSpellGoal {
    evoker: Weak<EvokerEntity>,
    warmup_delay: i32,
    next_attack_tick: i32,
}

impl EvokerAttackSpellGoal {
    #[must_use]
    pub const fn new(evoker: Weak<EvokerEntity>) -> Self {
        Self {
            evoker,
            warmup_delay: 0,
            next_attack_tick: 0,
        }
    }
}

impl Goal for EvokerAttackSpellGoal {
    fn can_start(&mut self, _mob: &dyn Mob) -> bool {
        let Some(evoker) = self.evoker.upgrade() else {
            return false;
        };
        if evoker.is_casting_spell() {
            return false;
        }
        let entity = &evoker.mob_entity.living_entity.entity;
        if entity.tick_count.load(Ordering::Relaxed) < self.next_attack_tick {
            return false;
        }
        let target = evoker.mob_entity.get_target();
        target.is_some()
    }

    fn should_continue(&mut self, _mob: &dyn Mob) -> bool {
        self.warmup_delay > 0
    }

    fn start(&mut self, _mob: &dyn Mob) {
        self.warmup_delay = 20;
        if let Some(evoker) = self.evoker.upgrade() {
            evoker.set_spell_casting_time(40);
            let age = evoker
                .mob_entity
                .living_entity
                .entity
                .tick_count
                .load(Ordering::Relaxed);
            self.next_attack_tick = age + 100;
            evoker.set_is_casting_spell(IllagerSpell::Fangs);
            evoker
                .mob_entity
                .living_entity
                .entity
                .play_sound(Sound::EntityEvokerPrepareAttack);
        }
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        self.warmup_delay -= 1;
        if self.warmup_delay == 0 {
            let Some(evoker) = self.evoker.upgrade() else {
                return;
            };
            let target = evoker.mob_entity.get_target();
            let Some(target) = target else {
                return;
            };

            let evoker_ent = &evoker.mob_entity.living_entity.entity;
            evoker_ent.play_sound(Sound::EntityEvokerCastSpell);

            let evoker_pos = evoker_ent.pos.load();
            let target_pos = target.get_entity().pos.load();

            let dx = target_pos.x - evoker_pos.x;
            let dz = target_pos.z - evoker_pos.z;
            let angle_towards_target = (dz.atan2(dx)) as f32;

            let min_y = evoker_pos.y.min(target_pos.y);
            let max_y = evoker_pos.y.max(target_pos.y) + 1.0;
            let dist_sq = evoker_pos.squared_distance_to_vec(&target_pos);
            let world = evoker_ent.world.load();
            let fang = |x: f64, z: f64, angle: f32, delay: u32| {
                create_spell_entity(&world, &evoker, x, z, min_y, max_y, angle, delay);
            };

            // Vanilla `EvokerAttackSpellGoal.performSpellCasting`: rings within 3 blocks.
            if dist_sq < 9.0 {
                for i in 0..5 {
                    let angle = angle_towards_target + (i as f32) * std::f32::consts::PI * 0.4;
                    fang(
                        evoker_pos.x + f64::from(angle.cos()) * 1.5,
                        evoker_pos.z + f64::from(angle.sin()) * 1.5,
                        angle,
                        0,
                    );
                }
                for i in 0..8 {
                    let angle = angle_towards_target
                        + (i as f32) * std::f32::consts::PI * 2.0 / 8.0
                        + (std::f64::consts::PI * 2.0 / 5.0) as f32;
                    fang(
                        evoker_pos.x + f64::from(angle.cos()) * 2.5,
                        evoker_pos.z + f64::from(angle.sin()) * 2.5,
                        angle,
                        3,
                    );
                }
            } else {
                for i in 0..16u32 {
                    let reach = 1.25 * f64::from(i + 1);
                    fang(
                        evoker_pos.x + f64::from(angle_towards_target.cos()) * reach,
                        evoker_pos.z + f64::from(angle_towards_target.sin()) * reach,
                        angle_towards_target,
                        i,
                    );
                }
            }
        }
    }
}

/// Vanilla `EvokerAttackSpellGoal.createSpellEntity`: from `max_y` down to one below
/// `min_y`, the fangs rise from the first block standing on a sturdy top face (on top of
/// that block's own collision shape); nothing spawns without one.
#[expect(clippy::too_many_arguments)]
fn create_spell_entity(
    world: &Arc<crate::world::World>,
    evoker: &Arc<EvokerEntity>,
    x: f64,
    z: f64,
    min_y: f64,
    max_y: f64,
    angle: f32,
    delay: u32,
) {
    use pumpkin_util::math::position::BlockPos;
    let mut pos = BlockPos::floored(x, max_y, z);
    let mut top_offset = 0.0;
    let mut success = false;
    loop {
        let below = pos.down();
        if world.is_face_sturdy(&below, pumpkin_data::BlockDirection::Up) {
            let state = world.get_block_state(&pos);
            if !state.is_air()
                && let Some(top) = state
                    .get_block_collision_shapes()
                    .map(|shape| shape.max.y)
                    .reduce(f64::max)
            {
                top_offset = top;
            }
            success = true;
            break;
        }
        pos = below;
        if pos.0.y < min_y.floor() as i32 - 1 {
            break;
        }
    }
    if !success {
        return;
    }
    let evoker_ent = &evoker.mob_entity.living_entity.entity;
    let spawn = Vector3::new(x, f64::from(pos.0.y) + top_offset, z);
    let entity = Entity::from_uuid(
        Uuid::new_v4(),
        world.clone(),
        spawn,
        &EntityType::EVOKER_FANGS,
    );
    // `EvokerFangs(..., rotationRadians, ...)` turns the angle into degrees.
    world.spawn_entity(Arc::new(EvokerFangsEntity::new(
        entity,
        delay,
        angle * (180.0 / std::f32::consts::PI),
        Some(evoker_ent),
    )));
    world.emit_game_event_with_context(
        pumpkin_data::game_event::GameEvent::EntityPlace.name(),
        spawn,
        &crate::world::game_event::GameEventContext {
            source_entity: Some(evoker.as_ref()),
        },
    );
}

pub struct EvokerSummonSpellGoal {
    evoker: Weak<EvokerEntity>,
    warmup_delay: i32,
    next_attack_tick: i32,
}

impl EvokerSummonSpellGoal {
    #[must_use]
    pub const fn new(evoker: Weak<EvokerEntity>) -> Self {
        Self {
            evoker,
            warmup_delay: 0,
            next_attack_tick: 0,
        }
    }
}

impl Goal for EvokerSummonSpellGoal {
    fn can_start(&mut self, _mob: &dyn Mob) -> bool {
        let Some(evoker) = self.evoker.upgrade() else {
            return false;
        };
        if evoker.is_casting_spell() {
            return false;
        }
        let entity = &evoker.mob_entity.living_entity.entity;
        if entity.tick_count.load(Ordering::Relaxed) < self.next_attack_tick {
            return false;
        }
        let target = evoker.mob_entity.get_target();
        if target.is_none() {
            return false;
        }

        // Count nearby Vexes
        let bb = entity.bounding_box.load().expand(16.0, 16.0, 16.0);
        let world = entity.world.load();
        let nearby = world.get_entities_at_box(&bb);
        let vex_count = nearby
            .iter()
            .filter(|e| *e.get_entity().entity_type == EntityType::VEX)
            .count();

        let max_allowed = (rand::random::<u8>() % 8 + 1) as usize;
        vex_count < max_allowed
    }

    fn should_continue(&mut self, _mob: &dyn Mob) -> bool {
        self.warmup_delay > 0
    }

    fn start(&mut self, _mob: &dyn Mob) {
        self.warmup_delay = 20;
        if let Some(evoker) = self.evoker.upgrade() {
            evoker.set_spell_casting_time(100);
            let age = evoker
                .mob_entity
                .living_entity
                .entity
                .tick_count
                .load(Ordering::Relaxed);
            self.next_attack_tick = age + 340;
            evoker.set_is_casting_spell(IllagerSpell::SummonVex);
            evoker
                .mob_entity
                .living_entity
                .entity
                .play_sound(Sound::EntityEvokerPrepareSummon);
        }
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        self.warmup_delay -= 1;
        if self.warmup_delay == 0 {
            let Some(evoker) = self.evoker.upgrade() else {
                return;
            };
            let evoker_ent = &evoker.mob_entity.living_entity.entity;
            evoker_ent.play_sound(Sound::EntityEvokerCastSpell);

            let world = evoker_ent.world.load_full();
            let evoker_block = evoker_ent.block_pos.load();
            let team = evoker.get_team_name();

            // Vanilla `EvokerSummonSpellGoal.performSpellCasting`.
            for _ in 0..3 {
                let mut rng = rand::rng();
                let pos = pumpkin_util::math::position::BlockPos::new(
                    evoker_block.0.x - 2 + rng.random_range(0..5),
                    evoker_block.0.y + 1,
                    evoker_block.0.z - 2 + rng.random_range(0..5),
                );
                let spawn_pos = Vector3::new(
                    f64::from(pos.0.x) + 0.5,
                    f64::from(pos.0.y),
                    f64::from(pos.0.z) + 0.5,
                );
                let vex = from_type(&EntityType::VEX, spawn_pos, &world, Uuid::new_v4());
                vex.get_entity().set_rotation(0.0, 0.0);
                crate::entity::mob::spawn::finalize_spawn(
                    &vex,
                    &world,
                    crate::entity::mob::spawn::EntitySpawnReason::MobSummoned,
                    None,
                );
                if let Some(vex_entity) = vex
                    .cast_any()
                    .downcast_ref::<crate::entity::mob::vex::VexEntity>()
                {
                    vex_entity.set_owner(Some(evoker_ent.entity_uuid));
                    vex_entity.set_bound_origin(Some(pos));
                    vex_entity.set_limited_life(20 * (30 + rng.random_range(0..90)));
                }
                if let Some(team) = &team {
                    vex.get_entity().join_team(team);
                }
                world.spawn_entity(vex);
                // Vanilla `performSpellCasting`: heard with the evoker as source
                world.emit_game_event_with_context(
                    pumpkin_data::game_event::GameEvent::EntityPlace.name(),
                    pos.to_centered_f64(),
                    &crate::world::game_event::GameEventContext {
                        source_entity: Some(evoker.as_ref()),
                    },
                );
            }
        }
    }
}

pub struct EvokerWololoSpellGoal {
    evoker: Weak<EvokerEntity>,
    warmup_delay: i32,
    next_attack_tick: i32,
}

impl EvokerWololoSpellGoal {
    #[must_use]
    pub const fn new(evoker: Weak<EvokerEntity>) -> Self {
        Self {
            evoker,
            warmup_delay: 0,
            next_attack_tick: 0,
        }
    }
}

impl Goal for EvokerWololoSpellGoal {
    fn can_start(&mut self, _mob: &dyn Mob) -> bool {
        let Some(evoker) = self.evoker.upgrade() else {
            return false;
        };
        if evoker.is_casting_spell() {
            return false;
        }
        let entity = &evoker.mob_entity.living_entity.entity;
        if entity.tick_count.load(Ordering::Relaxed) < self.next_attack_tick {
            return false;
        }
        let target = evoker.mob_entity.get_target();
        if target.is_some() {
            return false;
        }
        let world = entity.world.load();
        // Vanilla `EvokerWololoSpellGoal.canUse`: needs `mobGriefing`, then picks a random blue
        // sheep within 16 blocks.
        if !world.level_info.load().game_rules.mob_griefing {
            return false;
        }

        let bb = entity.bounding_box.load().expand(16.0, 4.0, 16.0);
        let my_pos = entity.pos.load();
        let blue_sheep: Vec<i32> = world
            .get_entities_at_box(&bb)
            .into_iter()
            .filter(|cand| {
                *cand.get_entity().entity_type == EntityType::SHEEP
                    && cand
                        .get_entity()
                        .pos
                        .load()
                        .squared_distance_to_vec(&my_pos)
                        <= 256.0
                    && cand
                        .cast_any()
                        .downcast_ref::<crate::entity::passive::sheep::SheepEntity>()
                        // Blue is dye colour 11.
                        .is_some_and(|sheep| sheep.get_color() == 11)
            })
            .map(|cand| cand.get_entity().entity_id)
            .collect();
        if blue_sheep.is_empty() {
            return false;
        }
        let pick = blue_sheep[rand::random_range(0..blue_sheep.len())];
        *evoker
            .wololo_target_id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(pick);
        true
    }

    fn should_continue(&mut self, _mob: &dyn Mob) -> bool {
        self.warmup_delay > 0
    }

    fn start(&mut self, _mob: &dyn Mob) {
        self.warmup_delay = 40;
        if let Some(evoker) = self.evoker.upgrade() {
            evoker.set_spell_casting_time(60);
            let age = evoker
                .mob_entity
                .living_entity
                .entity
                .tick_count
                .load(Ordering::Relaxed);
            self.next_attack_tick = age + 140;
            evoker.set_is_casting_spell(IllagerSpell::Wololo);
            evoker
                .mob_entity
                .living_entity
                .entity
                .play_sound(Sound::EntityEvokerPrepareWololo);
        }
    }

    fn stop(&mut self, _mob: &dyn Mob) {
        if let Some(evoker) = self.evoker.upgrade() {
            *evoker
                .wololo_target_id
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        }
    }

    fn tick(&mut self, _mob: &dyn Mob) {
        self.warmup_delay -= 1;
        if self.warmup_delay == 0 {
            let Some(evoker) = self.evoker.upgrade() else {
                return;
            };
            let evoker_ent = &evoker.mob_entity.living_entity.entity;
            evoker_ent.play_sound(Sound::EntityEvokerCastSpell);

            let target_id = *evoker
                .wololo_target_id
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(target_id) = target_id else {
                return;
            };

            let world = evoker_ent.world.load();
            let bb = evoker_ent.bounding_box.load().expand(16.0, 4.0, 16.0);
            let candidates = world.get_entities_at_box(&bb);

            for cand in candidates {
                if cand.get_entity().entity_id == target_id
                    && let Some(sheep) = cand
                        .cast_any()
                        .downcast_ref::<crate::entity::passive::sheep::SheepEntity>()
                {
                    // Convert color to Red (14)
                    sheep.set_color(14);
                    break;
                }
            }
        }
    }
}
