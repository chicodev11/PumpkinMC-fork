use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crossbeam::atomic::AtomicCell;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{
    BannerPatternLayer, BannerPatternsImpl, EquipmentSlot, ItemNameImpl, Rarity, RarityImpl,
    TooltipDisplayImpl,
};
use pumpkin_data::dye_color::DyeColor;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::tracked_data;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_util::math::vector3::Vector3;

use crate::entity::EntityBase;
use crate::entity::ai::behavior::fleeing::Flee;
use crate::entity::ai::goal::revenge::RevengeGoal;
use crate::entity::ai::goal::{Controls, Goal};
use crate::entity::ai::pathfinder::NavigatorGoal;
use crate::entity::ai::pathfinder::path::Path;
use crate::entity::ai::target_match::TargetMatch;
use crate::entity::item::ItemEntity;
use crate::entity::mob::Mob;
use crate::entity::mob::patrol::{PatrolData, PatrollingMonster};

#[must_use]
pub fn is_raider(entity_type: &'static EntityType) -> bool {
    entity_type.has_tag(&tag::EntityType::MINECRAFT_RAIDERS)
}

/// Vanilla `HurtByTargetGoal(this, Raider.class).setAlertOthers()`.
#[must_use]
pub fn revenge_goal() -> Box<RevengeGoal> {
    Box::new(RevengeGoal::new(true).ignoring(is_raider).alerting_others())
}

/// Vanilla `AbstractIllager.RaiderOpenDoorGoal`: opens doors (without closing them) only
/// during a raid.
pub struct RaiderOpenDoorGoal {
    inner: crate::entity::ai::goal::open_door::OpenDoorGoal,
}

impl RaiderOpenDoorGoal {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inner: crate::entity::ai::goal::open_door::OpenDoorGoal::new(false),
        }
    }
}

impl Default for RaiderOpenDoorGoal {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::entity::ai::goal::Goal for RaiderOpenDoorGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        self.inner.can_start(mob) && mob.as_raider().is_some_and(Raider::has_active_raid)
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.inner.should_continue(mob)
    }

    fn start(&mut self, mob: &dyn Mob) {
        self.inner.start(mob);
    }

    fn stop(&mut self, mob: &dyn Mob) {
        self.inner.stop(mob);
    }

    fn tick(&mut self, mob: &dyn Mob) {
        self.inner.tick(mob);
    }

    fn should_run_every_tick(&self) -> bool {
        self.inner.should_run_every_tick()
    }

    fn controls(&self) -> crate::entity::ai::goal::Controls {
        self.inner.controls()
    }
}

/// Illagers keep 8 blocks from a creaking.
#[must_use]
pub const fn flee_creaking(priority: u8, walk_speed: f64, sprint_speed: f64) -> Flee {
    Flee::new(
        priority,
        TargetMatch::Type(&EntityType::CREAKING),
        8.0,
        walk_speed,
        sprint_speed,
    )
}

/// Vanilla `Raid.getOminousBannerInstance`.
#[must_use]
pub fn create_ominous_banner() -> ItemStack {
    let layers = [
        ("minecraft:rhombus", DyeColor::Cyan),
        ("minecraft:stripe_bottom", DyeColor::LightGray),
        ("minecraft:stripe_center", DyeColor::Gray),
        ("minecraft:border", DyeColor::LightGray),
        ("minecraft:stripe_middle", DyeColor::Black),
        ("minecraft:half_horizontal", DyeColor::LightGray),
        ("minecraft:circle", DyeColor::LightGray),
        ("minecraft:border", DyeColor::Black),
    ]
    .map(|(pattern, color)| BannerPatternLayer {
        pattern: pattern.to_string(),
        color,
    })
    .to_vec();
    let mut stack = ItemStack::new(1, &Item::WHITE_BANNER);
    stack.set_data_component(BannerPatternsImpl { layers });
    stack.set_data_component(TooltipDisplayImpl {
        hidden_components: Cow::Borrowed(&[DataComponent::BannerPatterns]),
        ..TooltipDisplayImpl::DEFAULT
    });
    stack.set_data_component(ItemNameImpl {
        name: Cow::Borrowed(pumpkin_data::translation::java::BLOCK_MINECRAFT_OMINOUS_BANNER),
    });
    stack.set_data_component(RarityImpl {
        rarity: Rarity::Uncommon,
    });
    stack
}

/// Vanilla `ItemStack.matches(stack, Raid.getOminousBannerInstance(..))`.
#[must_use]
pub fn is_ominous_banner(stack: &ItemStack) -> bool {
    stack.item.id == Item::WHITE_BANNER.id && stack.are_equal(&create_ominous_banner())
}

/// Vanilla `Raider.pickUpItem`: in a raid wave without a leader, a raider that takes an ominous
/// banner becomes its leader. `false` leaves the item to the usual mob pickup.
pub fn pick_up_leader_banner(raider: &dyn Raider, item: &ItemEntity) -> bool {
    let stack = item
        .get_item_stack()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let Some(raid_id) = raider.get_raider_data().raid_id.load() else {
        return false;
    };
    if !is_ominous_banner(&stack) {
        return false;
    }
    let mob_entity = raider.get_mob_entity();
    let living = &mob_entity.living_entity;
    let world = living.entity.world.load_full();
    let wave = raider.get_wave();
    let leaderless = world
        .raids
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(raid_id)
        .is_some_and(|raid| raid.is_active() && !raid.group_to_leader_map.contains_key(&wave));
    if !leaderless {
        return false;
    }
    let Some(this) = world.get_entity_by_id(living.entity.entity_id) else {
        return false;
    };

    // A plugin may refuse the pickup, so the worn helmet is only dropped once it went through.
    if living
        .pick_up_from(item, stack.item_count, |ground| {
            std::mem::replace(ground, ItemStack::EMPTY.clone())
        })
        .is_none()
    {
        return true;
    }
    let current = living
        .entity_equipment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&EquipmentSlot::HEAD);
    if !current.is_empty()
        && (rand::random::<f32>() - 0.1).max(0.0) < mob_entity.drop_chance(&EquipmentSlot::HEAD)
    {
        living.entity.spawn_at_location(current);
    }
    if let Some(raid) = world
        .raids
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_mut(raid_id)
    {
        // Also puts the banner on its head.
        raid.set_leader(wave, &this);
    }
    raider.set_patrol_leader(true);
    true
}

pub struct RaiderData {
    pub patrol_data: PatrolData,
    pub wave: AtomicI32,
    pub can_join_raid: AtomicBool,
    pub ticks_outside_raid: AtomicI32,
    pub is_celebrating: AtomicBool,
    pub raid_id: AtomicCell<Option<i32>>,
}

impl Default for RaiderData {
    fn default() -> Self {
        Self {
            patrol_data: PatrolData::default(),
            wave: AtomicI32::new(0),
            can_join_raid: AtomicBool::new(false),
            ticks_outside_raid: AtomicI32::new(0),
            is_celebrating: AtomicBool::new(false),
            raid_id: AtomicCell::new(None),
        }
    }
}

pub trait Raider: PatrollingMonster {
    fn get_raider_data(&self) -> &RaiderData;

    fn can_join_raid(&self) -> bool {
        self.get_raider_data().can_join_raid.load(Ordering::Relaxed)
    }

    fn set_can_join_raid(&self, can_join: bool) {
        self.get_raider_data()
            .can_join_raid
            .store(can_join, Ordering::Relaxed);
    }

    fn get_wave(&self) -> i32 {
        self.get_raider_data().wave.load(Ordering::Relaxed)
    }

    fn set_wave(&self, wave: i32) {
        self.get_raider_data().wave.store(wave, Ordering::Relaxed);
    }

    fn is_celebrating(&self) -> bool {
        self.get_raider_data()
            .is_celebrating
            .load(Ordering::Relaxed)
    }

    fn set_celebrating(&self, celebrating: bool) {
        self.get_raider_data()
            .is_celebrating
            .store(celebrating, Ordering::Relaxed);
        let entity = &self.get_mob_entity().living_entity.entity;
        entity.set_synced_data(tracked_data::pillager::IS_CELEBRATING, celebrating);
    }

    fn has_active_raid(&self) -> bool {
        self.get_raider_data().raid_id.load().is_some()
    }

    fn is_captain(&self) -> bool {
        self.is_patrol_leader()
            && is_ominous_banner(
                &self
                    .get_mob_entity()
                    .living_entity
                    .entity_equipment
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(&EquipmentSlot::HEAD),
            )
    }

    fn get_celebrate_sound(&self) -> Sound;

    /// Vanilla `applyRaidBuffs`, with the raid's `getEnchantOdds`: the raid itself is being
    /// ticked while it spawns a wave, so it cannot be looked up from here.
    fn apply_raid_buffs(&self, _wave: i32, _enchant_odds: f32, _is_captain: bool) {}

    fn write_raider_nbt(&self, nbt: &mut NbtCompound) {
        self.write_patrol_nbt(nbt);
        let data = self.get_raider_data();
        nbt.put_int("Wave", data.wave.load(Ordering::Relaxed));
        nbt.put_bool("CanJoinRaid", data.can_join_raid.load(Ordering::Relaxed));
        if let Some(raid_id) = data.raid_id.load() {
            nbt.put_int("RaidId", raid_id);
        }
    }

    fn read_raider_nbt(&self, nbt: &NbtCompound) {
        self.read_patrol_nbt(nbt);
        let data = self.get_raider_data();
        if let Some(wave) = nbt.get_int("Wave") {
            data.wave.store(wave, Ordering::Relaxed);
        }
        if let Some(can_join) = nbt.get_bool("CanJoinRaid") {
            data.can_join_raid.store(can_join, Ordering::Relaxed);
        }
        if let Some(raid_id) = nbt.get_int("RaidId") {
            data.raid_id.store(Some(raid_id));
        }
    }
}

/// Goal for raiders holding ground during patrols when spotting distant targets, alerting nearby raiders.
pub struct HoldGroundAttackGoal {
    hostile_radius_sqr: f64,
}

impl HoldGroundAttackGoal {
    #[must_use]
    pub fn new(hostile_radius: f32) -> Self {
        Self {
            hostile_radius_sqr: f64::from(hostile_radius * hostile_radius),
        }
    }
}

impl Goal for HoldGroundAttackGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let Some(raider) = mob.as_raider() else {
            return false;
        };
        if raider.has_active_raid() || !raider.is_patrolling() {
            return false;
        }
        let target = mob.get_mob_entity().get_target().clone();
        target.is_some()
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        let target = mob.get_mob_entity().get_target().clone();
        target.is_some()
    }

    fn start(&mut self, mob: &dyn Mob) {
        mob.get_mob_entity().steered().navigator().stop();

        let target = mob.get_mob_entity().get_target().clone();
        if let Some(target) = target {
            let entity = mob.get_entity();
            let world = entity.world.load();
            let bb = entity.bounding_box.load().expand(8.0, 8.0, 8.0);
            let nearby = world.get_entities_at_box(&bb);

            for cand in nearby {
                if cand.get_entity().entity_id != entity.entity_id
                    && let Some(cand_mob) = cand.get_mob()
                    && cand_mob.as_raider().is_some()
                {
                    cand_mob.get_mob_entity().set_target(Some(target.clone()));
                }
            }
        }
    }

    fn controls(&self) -> Controls {
        Controls::MOVE | Controls::LOOK
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let target = mob.get_mob_entity().get_target().clone();
        if let Some(target) = target {
            let mob_pos = mob.get_entity().pos.load();
            let target_pos = target.get_entity().pos.load();
            let dist_sq = mob_pos.squared_distance_to_vec(&target_pos);

            if dist_sq > self.hostile_radius_sqr {
                mob.get_mob_entity()
                    .look_control
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .look_at_entity_with_range(&target, 30.0, 30.0);
            }
        }
    }
}

/// Vanilla `Raider.ObtainRaidLeaderBannerGoal`: in a raid wave without a living leader, walks to
/// a dropped ominous banner and takes it.
#[derive(Default)]
pub struct ObtainRaidLeaderBannerGoal {
    /// Banners without a path, and the game time until which they are not tried again.
    unreachable_banners: HashMap<i32, i64>,
    path: Option<Path>,
    pursued: Option<Arc<dyn EntityBase>>,
}

impl ObtainRaidLeaderBannerGoal {
    const PICKUP_DISTANCE: f64 = 1.414;
    const RETRY_TICKS: i64 = 600;

    /// Vanilla `cannotPickUpBanner`.
    fn cannot_pick_up_banner(mob: &dyn Mob) -> bool {
        let Some(raider) = mob.as_raider() else {
            return true;
        };
        let Some(raid_id) = raider.get_raider_data().raid_id.load() else {
            return true;
        };
        if !raider.can_be_leader() {
            return true;
        }
        let living = &mob.get_mob_entity().living_entity;
        let world = living.entity.world.load();
        let leader = {
            let raids = world
                .raids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(raid) = raids
                .get(raid_id)
                .filter(|raid| raid.is_active() && !raid.is_over())
            else {
                return true;
            };
            raid.group_to_leader_map.get(&raider.get_wave()).copied()
        };
        if leader
            .and_then(|leader| world.get_entity_by_uuid(leader))
            .is_some_and(|leader| {
                leader.get_entity().is_alive()
                    && leader
                        .get_living_entity()
                        .is_some_and(|living| !living.is_dead_or_dying())
            })
        {
            return true;
        }
        let head = living
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&EquipmentSlot::HEAD);
        is_ominous_banner(&head)
    }

    /// Vanilla `Raider.ALLOWED_ITEMS`.
    fn is_allowed(item: &ItemEntity) -> bool {
        item.get_pickup_delay() == 0
            && item.get_entity().is_alive()
            && is_ominous_banner(
                &item
                    .get_item_stack()
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            )
    }
}

impl Goal for ObtainRaidLeaderBannerGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        if Self::cannot_pick_up_banner(mob) {
            return false;
        }
        let entity = mob.get_entity();
        let world = entity.world.load();
        let follow_range = mob
            .get_mob_entity()
            .living_entity
            .get_attribute_value(&Attributes::FOLLOW_RANGE);
        let area = entity
            .bounding_box
            .load()
            .expand(follow_range, 8.0, follow_range);
        let game_time = world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .world_age;
        let mut unreachable = HashMap::new();
        for candidate in world.get_entities_at_box(&area) {
            if !candidate.get_item_entity().is_some_and(Self::is_allowed) {
                continue;
            }
            let id = candidate.get_entity().entity_id;
            if let Some(&until) = self.unreachable_banners.get(&id)
                && game_time < until
            {
                unreachable.insert(id, until);
                continue;
            }
            let steered = mob.get_mob_entity().steered();
            let path = steered.navigator().create_path(
                &steered.mob_entity().living_entity,
                candidate.get_entity().pos.load(),
                1,
            );
            if let Some(path) = path
                && path.can_reach()
            {
                self.path = Some(path);
                self.pursued = Some(candidate);
                return true;
            }
            unreachable.insert(id, game_time + Self::RETRY_TICKS);
        }
        self.unreachable_banners = unreachable;
        false
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        self.pursued
            .as_ref()
            .is_some_and(|banner| !banner.get_entity().is_removed())
            && !mob.is_navigator_idle()
            && !Self::cannot_pick_up_banner(mob)
    }

    fn start(&mut self, mob: &dyn Mob) {
        let steered = mob.get_mob_entity().steered();
        steered.navigator().move_to_path(
            self.path.take(),
            f64::from(1.15f32),
            &steered.mob_entity().living_entity,
        );
    }

    fn stop(&mut self, _mob: &dyn Mob) {
        self.path = None;
        self.pursued = None;
    }

    fn tick(&mut self, mob: &dyn Mob) {
        if let Some(banner) = &self.pursued
            && let Some(item) = banner.get_item_entity()
            && banner
                .get_entity()
                .pos
                .load()
                .squared_distance_to_vec(&mob.get_entity().pos.load())
                < Self::PICKUP_DISTANCE * Self::PICKUP_DISTANCE
        {
            mob.pick_up_item(item);
        }
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }
}

/// Goal for raiders celebrating victory.
pub struct RaiderCelebrationGoal;

impl Goal for RaiderCelebrationGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let Some(raider) = mob.as_raider() else {
            return false;
        };
        let target = mob.get_mob_entity().get_target().clone();
        target.is_none() && raider.is_celebrating()
    }

    fn should_continue(&mut self, mob: &dyn Mob) -> bool {
        let Some(raider) = mob.as_raider() else {
            return false;
        };
        let target = mob.get_mob_entity().get_target().clone();
        target.is_none() && raider.is_celebrating()
    }

    fn start(&mut self, mob: &dyn Mob) {
        if let Some(raider) = mob.as_raider() {
            raider.set_celebrating(true);
        }
    }

    fn stop(&mut self, mob: &dyn Mob) {
        if let Some(raider) = mob.as_raider() {
            raider.set_celebrating(false);
        }
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let Some(raider) = mob.as_raider() else {
            return;
        };
        let entity = mob.get_entity();
        let pos = entity.pos.load();
        let world = entity.world.load();

        let r: f32 = rand::random();
        if r < 0.02 && !entity.silent.load(Ordering::Relaxed) {
            world.play_sound(
                raider.get_celebrate_sound(),
                pumpkin_data::sound::SoundCategory::Hostile,
                &pos,
            );
        }
    }
}

/// Goal for moving through village homes during active raids.
pub struct RaiderMoveThroughVillageGoal {
    speed_modifier: f64,
}

impl RaiderMoveThroughVillageGoal {
    #[must_use]
    pub const fn new(speed_modifier: f64) -> Self {
        Self { speed_modifier }
    }
}

impl Goal for RaiderMoveThroughVillageGoal {
    fn can_start(&mut self, mob: &dyn Mob) -> bool {
        let Some(raider) = mob.as_raider() else {
            return false;
        };
        if !raider.has_active_raid() {
            return false;
        }
        let target = mob.get_mob_entity().get_target().clone();
        target.is_none()
    }

    fn controls(&self) -> Controls {
        Controls::MOVE
    }

    fn tick(&mut self, mob: &dyn Mob) {
        let entity = mob.get_entity();
        let pos = entity.pos.load();
        let steered = mob.get_mob_entity().steered();
        let mut nav = steered.navigator();

        if nav.is_idle() {
            let dx: f64 = (rand::random::<f64>() - 0.5) * 32.0;
            let dz: f64 = (rand::random::<f64>() - 0.5) * 32.0;
            let dest = Vector3::new(pos.x + dx, pos.y, pos.z + dz);
            nav.set_progress(NavigatorGoal {
                current_progress: pos,
                destination: dest,
                speed: self.speed_modifier,
            });
        }
    }
}

pub use crate::entity::ai::goal::pathfind_to_raid::PathfindToRaidGoal;
