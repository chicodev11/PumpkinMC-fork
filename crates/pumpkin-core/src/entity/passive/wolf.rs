use crate::block::registry::SwingSource;
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, AtomicU8, Ordering},
};

use crossbeam::atomic::AtomicCell;

use pumpkin_data::BlockState;
use pumpkin_data::attributes::Attributes;
use pumpkin_data::biome::Biome;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{
    DataComponentImpl, EquipmentSlot, WolfCollarImpl, WolfSoundVariantImpl, WolfVariantImpl,
};
use pumpkin_data::dye_color::DyeColor;
use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::sound::Sound;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::wolf_sound_variant::WolfSoundVariant;
use pumpkin_data::wolf_variant::WolfVariant;
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use rand::RngExt;

use crate::entity::ai::pathfinder::node::PathType;
use crate::entity::crackiness::Crackiness;
use crate::entity::custom_sound::CustomSound;
use crate::entity::{
    Entity, EntityBase,
    ageable::AgeableMob,
    ai::behavior::{
        fleeing::{self, Flee},
        hunting::{self, Hunt},
        neutral::apply_targets,
    },
    ai::goal::{
        active_target::TargetCondition, beg::BegGoal, breed::BreedGoal,
        escape_danger::EscapeDangerGoal, follow_owner::FollowOwnerGoal,
        leap_at_target::LeapAtTargetGoal, look_around::RandomLookAroundGoal,
        look_at_entity::LookAtEntityGoal, melee_attack::MeleeAttackGoal,
        owner_hurt_by_target::OwnerHurtByTargetGoal, owner_hurt_target::OwnerHurtTargetGoal,
        revenge::RevengeGoal, sit_when_ordered_to::SitWhenOrderedToGoal, swim::SwimGoal,
        wander_around::WanderAroundGoal,
    },
    ai::target_match::TargetMatch,
    mob::{
        Mob, MobEntity,
        neutral::{NeutralData, NeutralMob},
        spawn::{EntitySpawnReason, SpawnGroupData},
    },
    passive::{
        animal::{Animal, get_mixed_color},
        llama::scares_wolves,
        tamable::{TamableAnimal, TamableData, is_untamed},
    },
    player::Player,
};
use crate::plugin::api::events::entity::entity_target::TargetReason;
use crate::world::World;

const WOLF_PREY: TargetMatch =
    TargetMatch::AnyOf(&[&EntityType::SHEEP, &EntityType::RABBIT, &EntityType::FOX]);

const WOLF_FLEES: &[Flee] = &[Flee::new(3, TargetMatch::LLAMA_LIKE, 24.0, 1.5, 1.5)
    .when(is_untamed)
    .confirmed_by(scares_wolves)
    .dropping_target()];

const WOLF_HUNTS: &[Hunt] = &[
    Hunt::new(5, WOLF_PREY, false).when(TargetCondition::Untamed),
    hunting::baby_turtles(6, false).when(TargetCondition::Untamed),
    Hunt::new(7, TargetMatch::SKELETON_LIKE, false),
];

pub struct WolfEntity {
    pub mob_entity: MobEntity,
    pub variant: AtomicU8,
    pub sound_variant: AtomicU8,
    pub collar_color: AtomicU8,
    pub tamable_data: TamableData,
    pub ageable_data: crate::entity::ageable::AgeableData,
    pub neutral_data: NeutralData,
    /// Vanilla `Wolf.isWet`.
    is_wet: AtomicBool,
    /// Vanilla `Wolf.isShaking`.
    is_shaking: AtomicBool,
    /// Vanilla `Wolf.shakeAnim` (`shakeAnimO` is the value before this tick's step).
    shake_anim: AtomicCell<f32>,
}

impl WolfEntity {
    pub fn new(entity: Entity) -> Arc<Self> {
        let mob_entity = MobEntity::new(entity);
        let wolf = Self {
            mob_entity,
            variant: AtomicU8::new(WolfVariant::Pale.id()),
            sound_variant: AtomicU8::new(WolfSoundVariant::Classic as u8),
            collar_color: AtomicU8::new(14), // Default to red
            tamable_data: TamableData::default(),
            ageable_data: crate::entity::ageable::AgeableData::default(),
            neutral_data: NeutralData::default(),
            is_wet: AtomicBool::new(false),
            is_shaking: AtomicBool::new(false),
            shake_anim: AtomicCell::new(0.0),
        };
        let mob_arc = Arc::new(wolf);
        let mob_weak: Weak<dyn Mob> = {
            let mob_arc: Arc<dyn Mob> = mob_arc.clone();
            Arc::downgrade(&mob_arc)
        };

        // Vanilla `Wolf` constructor: powder snow, and standing on it, are impassable.
        let mut navigator = mob_arc
            .mob_entity
            .navigator
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        navigator.set_pathfinding_malus(PathType::PowderSnow, -1.0);
        navigator.set_pathfinding_malus(PathType::DangerPowderSnow, -1.0);
        drop(navigator);

        {
            let goal_selector = &mob_arc.mob_entity.goals_selector;

            // Goal selector (matching Vanilla registerGoals):
            // 1: SwimGoal (FloatGoal)
            goal_selector.add_goal(1, Box::new(SwimGoal::default()));
            // 1: EscapeDangerGoal (TamableAnimalPanicGoal)
            goal_selector.add_goal(
                1,
                EscapeDangerGoal::tamable(1.5)
                    .with_panic_tag(|_| &tag::DamageType::MINECRAFT_PANIC_ENVIRONMENTAL_CAUSES),
            );
            // 2: SitWhenOrderedToGoal
            goal_selector.add_goal(2, Box::new(SitWhenOrderedToGoal::new()));
            // 3: WolfAvoidEntityGoal (Llama)
            fleeing::apply(goal_selector, WOLF_FLEES);
            // 4: LeapAtTargetGoal
            goal_selector.add_goal(4, Box::new(LeapAtTargetGoal::new(0.4)));
            // 5: MeleeAttackGoal
            goal_selector.add_goal(5, Box::new(MeleeAttackGoal::new(1.0, true)));
            // 6: FollowOwnerGoal
            goal_selector.add_goal(6, FollowOwnerGoal::new(1.0, 10.0, 2.0));
            // 7: BreedGoal
            goal_selector.add_goal(7, BreedGoal::new(1.0));
            // 8: WaterAvoidingRandomStrollGoal
            goal_selector.add_goal(8, Box::new(WanderAroundGoal::water_avoiding(1.0)));
            // 9: BegGoal
            goal_selector.add_goal(9, BegGoal::new(8.0));
            // 10: LookAtPlayer & RandomLookAround
            goal_selector.add_goal(
                10,
                LookAtEntityGoal::with_default(mob_weak, &EntityType::PLAYER, 8.0),
            );
            goal_selector.add_goal(10, Box::new(RandomLookAroundGoal::default()));
        };

        {
            let target_selector = &mob_arc.mob_entity.target_selector;

            // Target selector (matching Vanilla registerGoals):
            // 1: OwnerHurtByTargetGoal
            target_selector.add_goal(1, OwnerHurtByTargetGoal::new());
            // 2: OwnerHurtTargetGoal
            target_selector.add_goal(2, OwnerHurtTargetGoal::new());
            // 3: HurtByTargetGoal (RevengeGoal)
            target_selector.add_goal(3, Box::new(RevengeGoal::new(true).alerting_others()));
            // 4: NearestAttackableTarget (Player, angry only), 8: ResetUniversalAnger
            apply_targets(target_selector, &mob_arc.mob_entity, 4, 8, true);
            // 5, 6: NonTameRandomTarget (prey, baby turtle), 7: NearestAttackableTarget (AbstractSkeleton)
            hunting::apply(target_selector, &mob_arc.mob_entity, WOLF_HUNTS);
        };

        mob_arc
    }

    fn stop_and_forget_target(&self) {
        self.mob_entity
            .navigator
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .stop();
        self.set_mob_target(None, TargetReason::ForgotTarget);
    }

    pub fn get_tame_flags(&self) -> u8 {
        let mut flags = 0u8;
        if self.is_in_sitting_pose() {
            flags |= 0x01;
        }
        if self.is_tame() {
            flags |= 0x04;
        }
        flags
    }
}

fn random_sound_variant(random: &mut impl rand::Rng) -> WolfSoundVariant {
    WolfSoundVariant::ALL[random.random_range(0..WolfSoundVariant::ALL.len())]
}

/// The variant whose spawn condition matches the biome, as in the `wolf_variant` data.
fn variant_for_biome(biome: &'static Biome) -> WolfVariant {
    if biome == &Biome::SNOWY_TAIGA {
        WolfVariant::Ashen
    } else if biome == &Biome::OLD_GROWTH_PINE_TAIGA {
        WolfVariant::Black
    } else if biome == &Biome::OLD_GROWTH_SPRUCE_TAIGA {
        WolfVariant::Chestnut
    } else if biome == &Biome::GROVE {
        WolfVariant::Snowy
    } else if biome == &Biome::FOREST {
        WolfVariant::Woods
    } else if biome.has_tag(&tag::WorldgenBiome::MINECRAFT_IS_JUNGLE) {
        WolfVariant::Rusty
    } else if biome.has_tag(&tag::WorldgenBiome::MINECRAFT_IS_SAVANNA) {
        WolfVariant::Spotted
    } else if biome.has_tag(&tag::WorldgenBiome::MINECRAFT_IS_BADLANDS) {
        WolfVariant::Striped
    } else {
        WolfVariant::Pale
    }
}

impl AgeableMob for WolfEntity {
    fn get_ageable_data(&self) -> &crate::entity::ageable::AgeableData {
        &self.ageable_data
    }
}

impl Animal for WolfEntity {
    fn is_food(&self, item_stack: &ItemStack) -> bool {
        let item = item_stack.get_item();
        item.has_tag(&tag::Item::MINECRAFT_WOLF_FOOD)
    }

    fn can_mate(&self, partner: &dyn EntityBase) -> bool {
        self.is_tame()
            && partner
                .cast_any()
                .downcast_ref::<Self>()
                .is_some_and(|wolf| wolf.is_tame() && !wolf.is_in_sitting_pose())
    }

    fn get_breed_offspring(&self, partner: &dyn EntityBase) -> Arc<dyn EntityBase> {
        let entity = self.get_entity();
        let world = entity.world.load_full();
        let baby = Self::new(Entity::new(
            world.clone(),
            entity.pos.load(),
            &EntityType::WOLF,
        ));
        if let Some(partner) = partner.cast_any().downcast_ref::<Self>() {
            let parent = if self.get_random().random::<bool>() {
                self
            } else {
                partner
            };
            baby.set_variant_id(parent.variant.load(Ordering::Relaxed));
            if self.is_tame() {
                baby.set_owner(self.get_owner());
                baby.set_tame(true);
                let color = get_mixed_color(
                    &world,
                    DyeColor::from(self.get_collar_color()),
                    DyeColor::from(partner.get_collar_color()),
                );
                baby.set_collar_color(color.id());
            }
            baby.set_sound_variant(random_sound_variant(&mut self.get_random()));
        }
        baby
    }
}

impl TamableAnimal for WolfEntity {
    fn get_tamable_data(&self) -> &TamableData {
        &self.tamable_data
    }

    /// Vanilla `Wolf.applyTamingSideEffects`: a tame wolf has 40 max health (healed to full),
    /// a wild one 8.
    fn apply_taming_side_effects(&self) {
        let living = &self.mob_entity.living_entity;
        if self.is_tame() {
            living.set_attribute_base(&Attributes::MAX_HEALTH, 40.0);
            living.set_health(40.0);
        } else {
            living.set_attribute_base(&Attributes::MAX_HEALTH, 8.0);
        }
    }
}

impl NeutralMob for WolfEntity {
    fn get_neutral_data(&self) -> &NeutralData {
        &self.neutral_data
    }

    fn anger_end_time_data(&self) -> Option<pumpkin_data::tracked_data::TrackedData> {
        Some(pumpkin_data::tracked_data::wolf::DATA_ANGER_END_TIME)
    }
}

impl Mob for WolfEntity {
    fn finalize_spawn(
        &self,
        world: &Arc<World>,
        _reason: EntitySpawnReason,
        group_data: Option<SpawnGroupData>,
    ) -> Option<SpawnGroupData> {
        let (variant, group_size) = match group_data {
            Some(SpawnGroupData::Wolf {
                variant,
                group_size,
            }) => (variant, group_size),
            _ => {
                let biome = world.get_biome(&self.get_entity().block_pos.load());
                (variant_for_biome(biome).id(), 0)
            }
        };
        self.set_variant_id(variant);
        self.set_sound_variant(random_sound_variant(&mut self.get_random()));
        let group_size = match self.finalize_spawn_super(Some(SpawnGroupData::Ageable {
            group_size,
            should_spawn_baby: false,
            baby_spawn_chance: 0.0,
        })) {
            Some(SpawnGroupData::Ageable { group_size, .. }) => group_size,
            _ => group_size + 1,
        };
        Some(SpawnGroupData::Wolf {
            variant,
            group_size,
        })
    }

    fn mob_get_component(&self, component: DataComponent) -> Option<Box<dyn DataComponentImpl>> {
        match component {
            DataComponent::WolfVariant => Some(Box::new(WolfVariantImpl {
                value: self.variant_name().into(),
            })),
            DataComponent::WolfSoundVariant => Some(Box::new(WolfSoundVariantImpl {
                value: self.sound_variant_name().into(),
            })),
            DataComponent::WolfCollar => Some(Box::new(WolfCollarImpl {
                value: DyeColor::from(self.get_collar_color()).name().into(),
            })),
            _ => None,
        }
    }

    /// Vanilla `Wolf.getMaxHeadXRot`.
    fn get_max_look_pitch_change(&self) -> f32 {
        if self.is_in_sitting_pose() {
            20.0
        } else {
            40.0
        }
    }

    /// Vanilla `Wolf.aiStep`: a wet wolf standing still on the ground starts shaking.
    fn mob_ai_step(&self) {
        let entity = &self.mob_entity.living_entity.entity;
        if self.is_wet.load(Ordering::Relaxed)
            && !self.is_shaking.load(Ordering::Relaxed)
            && self.mob_entity.steered().navigator().is_done()
            && entity.on_ground.load(Ordering::Relaxed)
        {
            self.is_shaking.store(true, Ordering::Relaxed);
            self.shake_anim.store(0.0);
            entity.world.load().broadcast_entity_event(
                entity,
                pumpkin_data::entity::EntityStatus::ShakeWetness,
                pumpkin_protocol::bedrock::server::actor_event::ActorEventID::None,
            );
        }
    }

    /// Vanilla `Wolf.tick` after `super.tick`: water or rain makes it wet (and stops a
    /// shake); a shake plays its sound on the first step and dries the wolf after 2.0.
    fn post_tick(&self) {
        let entity = &self.mob_entity.living_entity.entity;
        if !self.mob_entity.living_entity.is_alive() {
            return;
        }
        if entity.is_in_water_or_rain() {
            self.is_wet.store(true, Ordering::Relaxed);
            if self.is_shaking.load(Ordering::Relaxed) {
                entity.world.load().broadcast_entity_event(
                    entity,
                    pumpkin_data::entity::EntityStatus::CancelShakeWetness,
                    pumpkin_protocol::bedrock::server::actor_event::ActorEventID::None,
                );
                // `cancelShake`
                self.is_shaking.store(false, Ordering::Relaxed);
                self.shake_anim.store(0.0);
            }
        } else if self.is_shaking.load(Ordering::Relaxed) {
            let shake_anim = self.shake_anim.load();
            if shake_anim == 0.0 {
                let mut rng = self.get_random();
                let pitch = (rng.random::<f32>() - rng.random::<f32>()).mul_add(0.2, 1.0);
                self.play_entity_sound(
                    pumpkin_data::sound::Sound::EntityWolfShake,
                    self.sound_volume(),
                    pitch,
                );
                entity.emit_own_game_event(self, pumpkin_data::game_event::GameEvent::EntityAction);
            }
            // `shakeAnimO` is the value before the step; the splash particles are client side.
            self.shake_anim.store(shake_anim + 0.05);
            if shake_anim >= 2.0 {
                self.is_wet.store(false, Ordering::Relaxed);
                self.is_shaking.store(false, Ordering::Relaxed);
                self.shake_anim.store(0.0);
            }
        }
    }

    /// Vanilla `Wolf.die`: a dying wolf is dry and still.
    fn on_die(&self, _source: Option<&dyn EntityBase>) {
        self.is_wet.store(false, Ordering::Relaxed);
        self.is_shaking.store(false, Ordering::Relaxed);
        self.shake_anim.store(0.0);
    }

    /// Vanilla `getAmbientSound`: growls when angry, otherwise a 1 in 3 chance of a whine
    /// (hurt and tame) or a pant.
    fn get_ambient_sound(&self) -> Option<pumpkin_data::sound::Sound> {
        let set = pumpkin_data::wolf_sound_variant::WolfSoundVariant::from_id(
            self.sound_variant.load(Ordering::Relaxed),
        )
        .unwrap_or(pumpkin_data::wolf_sound_variant::WolfSoundVariant::Classic);
        let baby = self.is_baby();
        if self.is_angry() {
            return Some(set.growl_sound(baby));
        }
        if self.get_random().random_range(0..3) == 0 {
            let hurt = self.mob_entity.living_entity.health.load() < 20.0;
            return Some(if self.is_tame() && hurt {
                set.whine_sound(baby)
            } else {
                set.pant_sound(baby)
            });
        }
        Some(set.ambient_sound(baby))
    }

    fn can_be_leashed(&self) -> bool {
        !self.is_angry()
    }

    fn on_damage(&self, _damage_type: DamageType, _source: Option<&dyn EntityBase>) {
        self.order_to_sit(false);
    }

    fn can_shear_equipment(&self, player: &Player) -> bool {
        self.is_owned_by(&player.gameprofile.id)
    }

    fn mob_play_step_sound(&self, _pos: &BlockPos, _state: &BlockState) {
        let sound_variant = WolfSoundVariant::from_id(self.sound_variant.load(Ordering::Relaxed))
            .unwrap_or_default();
        self.play_entity_sound(sound_variant.step_sound(self.is_baby()), 0.15, 1.0);
    }

    fn as_ageable(&self) -> Option<&dyn AgeableMob> {
        Some(self)
    }

    fn as_animal(&self) -> Option<&dyn Animal> {
        Some(self)
    }

    fn as_tamable(&self) -> Option<&dyn TamableAnimal> {
        Some(self)
    }

    fn as_neutral(&self) -> Option<&dyn NeutralMob> {
        Some(self)
    }

    fn mob_metadata(&self) -> Option<crate::entity::mob::MobMetadata> {
        let mut meta = crate::entity::mob::MobMetadata::new();
        if self.is_baby() {
            meta = meta.baby(true);
        }
        if self.is_tame() {
            meta = meta.tamed(true);
        }
        if self.is_in_sitting_pose() {
            meta = meta.sitting(true);
        }
        if self.is_angry() {
            meta = meta.angry(true);
        }
        meta = meta.collar_color(
            pumpkin_data::tracked_data::wolf::COLLAR_COLOR,
            pumpkin_data::dye_color::DyeColor::from(self.collar_color.load(Ordering::Relaxed)),
        );
        Some(meta)
    }

    fn can_attack_with_owner(&self, target: &dyn EntityBase, owner: &dyn EntityBase) -> bool {
        let target_entity = target.get_entity();
        let target_type = target_entity.entity_type;
        if *target_type == EntityType::CREEPER
            || *target_type == EntityType::GHAST
            || *target_type == EntityType::ARMOR_STAND
        {
            return false;
        }

        if *target_type == EntityType::WOLF {
            if let Some(target_mob) = target.get_mob()
                && let Some(tamable) = target_mob.as_tamable()
                && tamable.is_tame()
                && let Some(target_owner) = tamable.get_owner()
                && let Some(owner_player) = owner.get_player()
                && target_owner == owner_player.gameprofile.id
            {
                return false;
            }
            return true;
        }

        if *target_type == EntityType::PLAYER {
            if let Some(owner_player) = owner.get_player()
                && let Some(target_player) = target.get_player()
            {
                if owner_player.gameprofile.id == target_player.gameprofile.id {
                    return false;
                }
                let world = target_player.world();
                if !world.level_info.load().game_rules.pvp || !owner.do_teams_allow_damage(target) {
                    return false;
                }
            }
            return true;
        }

        !target.get_mob().is_some_and(Mob::is_tamed)
    }

    fn mob_write_nbt(&self, nbt: &mut NbtCompound) {
        nbt.put_string("variant", self.variant_name());
        nbt.put_string("sound_variant", self.sound_variant_name());
        nbt.put_byte(
            "CollarColor",
            self.collar_color.load(Ordering::Relaxed) as i8,
        );
    }

    fn mob_read_nbt(&self, nbt: &NbtCompound) {
        if let Some(variant_str) = nbt.get_string("variant")
            && let Some(id) =
                self.resolve_dynamic_raw_id("minecraft:wolf_variant", variant_str, |n| {
                    WolfVariant::from_name(n).map(|v| u32::from(v.id()))
                })
        {
            self.set_variant_id(id as u8);
        }
        if let Some(sound_str) = nbt.get_string("sound_variant")
            && let Some(id) =
                self.resolve_dynamic_raw_id("minecraft:wolf_sound_variant", sound_str, |n| {
                    WolfSoundVariant::from_name(n).map(|v| v as u32)
                })
        {
            self.set_sound_variant_id(id as u8);
        }
        if let Some(collar) = nbt.get_byte("CollarColor") {
            self.collar_color.store(collar as u8, Ordering::Relaxed);
        } else if let Some(collar_int) = nbt.get_int("CollarColor") {
            self.collar_color.store(collar_int as u8, Ordering::Relaxed);
        }
    }

    fn get_mob_entity(&self) -> &MobEntity {
        &self.mob_entity
    }

    fn as_custom_sound(&self) -> Option<&dyn CustomSound> {
        Some(self)
    }

    fn mob_set_variant_name(&self, name: &str) {
        if let Some(id) = self.resolve_dynamic_raw_id("minecraft:wolf_variant", name, |n| {
            WolfVariant::from_name(n).map(|v| u32::from(v.id()))
        }) {
            self.set_variant_id(id as u8);
        }
    }

    fn mob_set_sound_variant_name(&self, name: &str) {
        if let Some(id) = self.resolve_dynamic_raw_id("minecraft:wolf_sound_variant", name, |n| {
            WolfSoundVariant::from_name(n).map(|v| v as u32)
        }) {
            self.set_sound_variant_id(id as u8);
        }
    }

    fn mob_init_data_tracker(&self) {
        let entity = self.get_entity();
        let is_baby = entity.age.load(Ordering::Relaxed) < 0;
        if is_baby {
            entity.set_synced_data(pumpkin_data::tracked_data::wolf::BABY_ID, true);
        }
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::TAMEABLE_FLAGS,
            self.get_tame_flags(),
        );
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::COLLAR_COLOR,
            VarInt(self.collar_color.load(Ordering::Relaxed) as i32),
        );
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::WOLF_VARIANT_ID,
            VarInt(self.variant.load(Ordering::Relaxed) as i32),
        );
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::DATA_SOUND_VARIANT_ID,
            VarInt(self.sound_variant.load(Ordering::Relaxed) as i32),
        );
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::OWNER_UUID,
            self.get_owner(),
        );
    }

    /// Vanilla `Wolf.actuallyHurt`: wolf armor takes the whole hit and may crack.
    fn mob_actually_hurt(&self, damage_type: DamageType, amount: f32) -> bool {
        if !self.can_armor_absorb(damage_type) {
            return false;
        }
        let armor = self.body_armor_item();
        let damage = armor.get_damage();
        let max_damage = armor.get_max_damage().unwrap_or(0);
        let living = &self.mob_entity.living_entity;
        let world = living.entity.world.load();
        living.damage_equipped_item(&world, &EquipmentSlot::BODY, amount.ceil() as i32);
        if Crackiness::WOLF_ARMOR.by_damage(damage, max_damage)
            != Crackiness::WOLF_ARMOR.by_damage_of(&self.body_armor_item())
        {
            self.play_wolf_sound(Sound::ItemWolfArmorCrack);
            let pos = living.entity.pos.load();
            world.spawn_item_particle(
                Vector3::new(pos.x, pos.y + 1.0, pos.z),
                Vector3::new(0.2, 0.1, 0.2),
                0.1,
                20,
                &ItemStack::new(1, &Item::ARMADILLO_SCUTE),
            );
        }
        true
    }

    fn mob_interact(&self, player: &Arc<Player>, item_stack: &mut ItemStack) -> bool {
        let item = item_stack.get_item();
        if self.is_tame() {
            if self.is_food(item_stack)
                && self.mob_entity.living_entity.health.load()
                    < self.mob_entity.living_entity.get_max_health()
            {
                self.feed(player, item_stack, 2.0, 2.0);
                return true;
            }

            let owned = self.is_owned_by(&player.gameprofile.id);
            if owned
                && item_stack
                    .item
                    .has_tag(&tag::Item::MINECRAFT_WOLF_COLLAR_DYES)
                && let Some(dye) =
                    item_stack.get_data_component::<pumpkin_data::data_component_impl::DyeImpl>()
                && dye.color.id() != self.get_collar_color()
            {
                let entity = self.get_entity();
                entity.world.load().play_sound_expect(
                    player,
                    Sound::ItemDyeUse,
                    pumpkin_data::sound::SoundCategory::Players,
                    &entity.pos.load(),
                );
                self.set_collar_color(dye.color.id());
                item_stack.decrement_unless_creative(player.gamemode.load(), 1);
                return true;
            }

            if self.is_equippable_in_slot(item_stack, &EquipmentSlot::BODY)
                && !self.is_wearing_body_armor()
                && owned
                && !self.is_baby()
            {
                self.mob_entity.set_item_slot_and_drop_when_killed(
                    &EquipmentSlot::BODY,
                    item_stack.copy_with_count(1),
                );
                item_stack.decrement_unless_creative(player.gamemode.load(), 1);
                return true;
            }

            if self.is_in_sitting_pose() && self.is_wearing_body_armor() && owned {
                let mut armor = self.body_armor_item();
                if armor.get_damage() > 0 && armor.is_valid_repair_item(item_stack) {
                    // `shrink`, so creative players use up the item too.
                    let _ = item_stack.split(1);
                    self.play_wolf_sound(Sound::ItemWolfArmorRepair);
                    let repaired = (armor.get_max_damage().unwrap_or(0) as f32 * 0.125) as i32;
                    armor.set_damage(0.max(armor.get_damage() - repaired));
                    self.mob_entity.set_item_slot(&EquipmentSlot::BODY, armor);
                    return true;
                }
            }

            if owned {
                // Shearing the armor is `Mob.attemptToShearEquipment`, which triggers
                // `PLAYER_SHEARED_EQUIPMENT` itself.
                let parent_interaction = self.animal_interact(player, item_stack);
                if !parent_interaction {
                    if self.order_to_sit(!self.is_ordered_to_sit()) {
                        self.stop_and_forget_target();
                    }
                    // `SUCCESS.withoutItem()`
                    player
                        .interaction_without_item
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    return true;
                }
                return parent_interaction;
            }
        } else if item == &Item::BONE && !self.is_angry() {
            player.interaction_swing.store(SwingSource::ServerOnly);
            item_stack.decrement_unless_creative(player.gamemode.load(), 1);
            let mut rng = rand::rng();
            if rng.random_range(0..3) == 0 && self.approve_taming(player) {
                TamableAnimal::tame(self, player.gameprofile.id);
                self.stop_and_forget_target();
                self.set_ordered_to_sit(true);
                self.mob_entity
                    .living_entity
                    .entity
                    .world
                    .load()
                    .send_entity_status(
                    &self.mob_entity.living_entity.entity,
                    pumpkin_data::entity::EntityStatus::TamingSucceeded,
                    pumpkin_protocol::bedrock::server::actor_event::ActorEventID::TamingSucceeded,
                );
            } else {
                self.mob_entity
                    .living_entity
                    .entity
                    .world
                    .load()
                    .send_entity_status(
                        &self.mob_entity.living_entity.entity,
                        pumpkin_data::entity::EntityStatus::TamingFailed,
                        pumpkin_protocol::bedrock::server::actor_event::ActorEventID::TamingFailed,
                    );
            }
            return true;
        }

        self.animal_interact(player, item_stack)
    }
}

impl CustomSound for WolfEntity {
    fn sound_volume(&self) -> f32 {
        0.4
    }

    fn death_sound(&self) -> Option<pumpkin_data::sound::Sound> {
        let is_baby = self.is_baby();
        let sound_variant = WolfSoundVariant::from_id(self.sound_variant.load(Ordering::Relaxed))
            .unwrap_or_default();
        Some(sound_variant.death_sound(is_baby))
    }

    fn hurt_sound(&self) -> Option<pumpkin_data::sound::Sound> {
        let is_baby = self.is_baby();
        let sound_variant = WolfSoundVariant::from_id(self.sound_variant.load(Ordering::Relaxed))
            .unwrap_or_default();
        Some(sound_variant.hurt_sound(is_baby))
    }
    /// Vanilla `Wolf.getHurtSound`: armor that takes the hit makes its own sound.
    fn hurt_sound_for(&self, damage_type: &DamageType) -> Option<pumpkin_data::sound::Sound> {
        if self.can_armor_absorb(*damage_type) {
            return Some(Sound::ItemWolfArmorDamage);
        }
        self.hurt_sound()
    }
}

impl WolfEntity {
    fn variant_name(&self) -> String {
        let variant_id = u32::from(self.variant.load(Ordering::Relaxed));
        self.resolve_dynamic_entry_id("minecraft:wolf_variant", variant_id, |id| {
            WolfVariant::all()
                .get(id as usize)
                .map_or("minecraft:pale", WolfVariant::asset_id)
                .to_string()
        })
    }

    fn sound_variant_name(&self) -> String {
        let sound_variant_id = u32::from(self.sound_variant.load(Ordering::Relaxed));
        self.resolve_dynamic_entry_id("minecraft:wolf_sound_variant", sound_variant_id, |id| {
            let sound_variant = WolfSoundVariant::from_id(id as u8).unwrap_or_default();
            format!("minecraft:{}", sound_variant.to_name())
        })
    }

    fn body_armor_item(&self) -> ItemStack {
        self.mob_entity
            .living_entity
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&EquipmentSlot::BODY)
    }

    fn is_wearing_body_armor(&self) -> bool {
        !self.body_armor_item().is_empty()
    }

    /// Vanilla `Wolf.canArmorAbsorb`.
    fn can_armor_absorb(&self, damage_type: DamageType) -> bool {
        self.body_armor_item().item == &Item::WOLF_ARMOR
            && !damage_type.has_tag(&tag::DamageType::MINECRAFT_BYPASSES_WOLF_ARMOR)
    }

    /// Vanilla `Entity.playSound(SoundEvent)`.
    fn play_wolf_sound(&self, sound: Sound) {
        let entity = &self.mob_entity.living_entity.entity;
        if !entity.is_silent() {
            entity.play_sound(sound);
        }
    }

    pub fn get_collar_color(&self) -> u8 {
        self.collar_color.load(Ordering::Relaxed)
    }

    pub fn set_collar_color(&self, color: u8) {
        self.collar_color.store(color, Ordering::Relaxed);
        let entity = self.get_entity();
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::COLLAR_COLOR,
            VarInt(color as i32),
        );
    }

    pub fn set_variant(&self, variant: WolfVariant) {
        self.set_variant_id(variant.id());
    }

    pub fn set_variant_id(&self, raw_id: u8) {
        self.variant.store(raw_id, Ordering::Relaxed);
        let entity = self.get_entity();
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::WOLF_VARIANT_ID,
            VarInt(i32::from(raw_id)),
        );
    }

    pub fn set_sound_variant(&self, sound_variant: WolfSoundVariant) {
        self.set_sound_variant_id(sound_variant as u8);
    }

    pub fn set_sound_variant_id(&self, raw_id: u8) {
        self.sound_variant.store(raw_id, Ordering::Relaxed);
        let entity = self.get_entity();
        entity.set_synced_data(
            pumpkin_data::tracked_data::wolf::DATA_SOUND_VARIANT_ID,
            VarInt(i32::from(raw_id)),
        );
    }
}
