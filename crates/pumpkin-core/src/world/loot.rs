use crate::{entity::EntityBase, world::World};
use pumpkin_data::BlockState;
use pumpkin_data::damage::DamageType;
use pumpkin_data::data_component_impl::EnchantmentsImpl;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::recipes::CookingRecipeKind;
use pumpkin_data::tag::Taggable;
pub use pumpkin_util::loot_table::{
    DynamicLootCondition, DynamicLootEntry, DynamicLootEntryKind, DynamicLootFunction,
    DynamicLootPool, DynamicLootTable, LootBonusFormula, LootCondition, LootEntityTarget,
    LootEntry, LootEntryKind, LootFunction, LootFunctionKind, LootNumberProvider, LootPool,
    LootTable,
};
use pumpkin_util::random::{RandomGenerator, RandomImpl, legacy_rand::LegacyRand};

mod generation;
pub use generation::{LootSession, with_session};
mod predicates;
pub mod slots;

#[derive(Default, Clone)]
pub struct LootContextParameters<'a> {
    pub world: Option<&'a World>,
    pub explosion_radius: Option<f32>,
    pub block_state: Option<&'static BlockState>,
    pub killed_by_player: Option<bool>,
    pub luck: f32,
    pub this_entity: Option<&'a dyn EntityBase>,
    pub killer_entity: Option<&'a dyn EntityBase>,
    pub direct_killer_entity: Option<&'a dyn EntityBase>,
    pub position: Option<pumpkin_util::math::vector3::Vector3<f64>>,
    /// The clocks' time where there is no world to ask (tests).
    pub world_time: Option<u64>,
    pub damage_type: Option<DamageType>,
    pub tool: Option<ItemStack>,
    pub is_raining: Option<bool>,
    pub is_thundering: Option<bool>,
    /// Whether the killed entity was on fire at death time.
    /// Computed from `Entity.fire_ticks > 0`.
    pub is_on_fire: Option<bool>,
    pub direct_attacker_weapon: Option<ItemStack>,
    pub enchantment_level: Option<i32>,
    /// Vanilla `ENCHANTMENT_ACTIVE`: whether a location-changed effect was already on.
    pub enchantment_active: Option<bool>,
    /// Vanilla `ADDITIONAL_COST_COMPONENT_ALLOWED` (villager trades): enchant functions with
    /// `include_additional_cost_component` record their extra price.
    pub additional_cost_allowed: bool,
    /// Vanilla `BLOCK_ENTITY`, the source of `copy_components`.
    pub block_entity: Option<std::sync::Arc<dyn crate::block::entities::BlockEntity>>,
}

fn enchantment_level_chance(
    base: f32,
    per_level_above_first: f32,
    params: &LootContextParameters<'_>,
) -> f32 {
    let level = params.enchantment_level.unwrap_or(0);
    per_level_above_first.mul_add((level - 1) as f32, base)
}

fn attacker_enchantment_level(params: &LootContextParameters<'_>, name: &str) -> i32 {
    let enchantment = pumpkin_data::Enchantment::from_name(name);
    let Some(enchantment) = enchantment else {
        return 0;
    };
    let entity_level = params
        .killer_entity
        .or(params.direct_killer_entity)
        .map_or(0, |entity| {
            crate::enchantment::helper::EnchantmentHelper::get_enchantment_level(
                enchantment,
                entity,
            )
        });
    let weapon_level = params
        .direct_attacker_weapon
        .as_ref()
        .filter(|weapon| !weapon.is_empty())
        .map_or(0, |weapon| weapon.get_enchantment_level(enchantment));
    entity_level.max(weapon_level)
}

fn tool_enchantment_level(params: &LootContextParameters<'_>, name: &str) -> i32 {
    pumpkin_data::Enchantment::from_name(name)
        .and_then(|enchantment| {
            params
                .tool
                .as_ref()
                .filter(|tool| !tool.is_empty())
                .map(|tool| tool.get_enchantment_level(enchantment))
        })
        .unwrap_or(0)
}

fn direct_attacker_weapon_has_enchantment(params: &LootContextParameters, tag: &str) -> bool {
    params
        .direct_attacker_weapon
        .as_ref()
        .and_then(|weapon| weapon.get_data_component::<EnchantmentsImpl>())
        .is_some_and(|enchantments| {
            enchantments
                .enchantment
                .iter()
                .any(|(enchantment, _)| enchantment.is_tagged_with(tag) == Some(true))
        })
}

fn smelt(item: &'static Item, count: i32) -> (&'static Item, i32) {
    // Vanilla `SmeltItemFunction` asks the recipe manager, so datapack and plugin smelting
    // recipes count too.
    let result = pumpkin_inventory::cooking::find_cooking_recipe(
        &pumpkin_data::item_stack::ItemStack::new(1, item),
        CookingRecipeKind::Smelting,
    )
    .map(|recipe| (recipe.result.item, recipe.result.item_count));
    let Some((result, multiplier)) = result else {
        tracing::warn!(
            "Couldn't smelt {} because there is no smelting recipe",
            item.registry_key
        );
        return (item, count);
    };
    let max = pumpkin_data::item_stack::ItemStack::new(1, result).get_max_stack_size();
    (
        result,
        count
            .saturating_mul(i32::from(multiplier))
            .min(i32::from(max)),
    )
}

fn weather_matches(
    params: &LootContextParameters<'_>,
    raining: Option<bool>,
    thundering: Option<bool>,
) -> bool {
    raining.is_none_or(|value| {
        params
            .is_raining
            .or_else(|| params.world.map(World::is_raining))
            .unwrap_or(false)
            == value
    }) && thundering.is_none_or(|value| {
        params
            .is_thundering
            .or_else(|| params.world.map(World::is_thunderstorm))
            .unwrap_or(false)
            == value
    })
}

#[allow(clippy::too_many_lines)]
fn check_dynamic_condition(
    cond: &DynamicLootCondition,
    has_silk_touch: bool,
    has_shears: bool,
    params: &LootContextParameters,
    rng: &mut RandomGenerator,
) -> bool {
    match cond {
        DynamicLootCondition::None => true,
        DynamicLootCondition::Never => false,
        DynamicLootCondition::LocationCheck { offset, predicate } => {
            predicates::matches_location(*offset, predicate, params)
        }
        DynamicLootCondition::MatchBlock(predicate) => predicates::matches_block(predicate, params),
        DynamicLootCondition::MatchTool(predicate) => predicates::matches_tool(predicate, params),
        DynamicLootCondition::WeatherCheck {
            raining,
            thundering,
        } => weather_matches(params, *raining, *thundering),
        DynamicLootCondition::EntityProperties { target, predicate } => {
            predicates::matches_entity(*target, predicate, params)
        }
        DynamicLootCondition::EnchantmentActiveCheck { active } => {
            params.enchantment_active == Some(*active)
        }
        DynamicLootCondition::DamageSourceTag { tag, expected } => params
            .damage_type
            .is_some_and(|damage| damage.is_tagged_with(tag) == Some(*expected)),
        DynamicLootCondition::SilkTouch => has_silk_touch,
        DynamicLootCondition::NoSilkTouch => !has_silk_touch,
        DynamicLootCondition::Shears => has_shears,
        DynamicLootCondition::SilkTouchOrShears => has_silk_touch || has_shears,
        DynamicLootCondition::NoSilkTouchOrShears => !has_silk_touch && !has_shears,
        DynamicLootCondition::KilledByPlayer => params.killed_by_player.unwrap_or(false),
        DynamicLootCondition::SurvivesExplosion => params
            .explosion_radius
            .is_none_or(|radius| radius <= 1.0 || rng.next_f32() <= 1.0 / radius),
        DynamicLootCondition::RandomChance { chance } => rng.next_f32() < *chance,
        DynamicLootCondition::RandomChanceNumber { chance } => {
            // `ContextFloatProvider.getFloat` first, then `nextFloat`.
            let chance = match *chance {
                LootNumberProvider::Constant(value) => value as f32,
                LootNumberProvider::Uniform { min, max } => {
                    let (min, max) = (min as f32, max as f32);
                    if min >= max {
                        min
                    } else {
                        min + rng.next_f32() * (max - min)
                    }
                }
                LootNumberProvider::Binomial { n, probability } => {
                    (0..n).filter(|_| rng.next_f32() < probability).count() as f32
                }
            };
            rng.next_f32() < chance
        }
        DynamicLootCondition::RandomChanceWithEnchantmentLevel {
            base,
            per_level_above_first,
        } => rng.next_f32() < enchantment_level_chance(*base, *per_level_above_first, params),
        DynamicLootCondition::RandomChanceWithEnchantedBonus {
            enchantment,
            unenchanted_chance,
            enchanted_chance_base,
            enchanted_chance_per_level_above_first,
        } => {
            let level = attacker_enchantment_level(params, enchantment);
            let chance = if level > 0 {
                enchanted_chance_base + enchanted_chance_per_level_above_first * (level - 1) as f32
            } else {
                *unenchanted_chance
            };
            rng.next_f32() < chance
        }
        DynamicLootCondition::RandomChanceWithLooting {
            chance,
            looting_multiplier,
        } => {
            let level = attacker_enchantment_level(params, "minecraft:looting");
            let chance = *chance + (level as f32) * (*looting_multiplier);
            rng.next_f32() < chance
        }
        DynamicLootCondition::TableBonus {
            enchantment,
            chances,
        } => {
            let index = (tool_enchantment_level(params, enchantment).max(0) as usize)
                .min(chances.len().saturating_sub(1));
            chances
                .get(index)
                .is_some_and(|chance| rng.next_f32() < *chance)
        }
        DynamicLootCondition::AllOf(conditions) => conditions
            .iter()
            .all(|c| check_dynamic_condition(c, has_silk_touch, has_shears, params, rng)),
        DynamicLootCondition::AnyOf(conditions) => conditions
            .iter()
            .any(|c| check_dynamic_condition(c, has_silk_touch, has_shears, params, rng)),
        DynamicLootCondition::Inverted(cond) => {
            !check_dynamic_condition(cond, has_silk_touch, has_shears, params, rng)
        }
        DynamicLootCondition::EntityOnFire => params.is_on_fire.unwrap_or_else(|| {
            params
                .this_entity
                .is_some_and(|entity| entity.get_entity().is_on_fire())
        }),
        DynamicLootCondition::DirectAttackerWeaponEnchantment(tag) => {
            direct_attacker_weapon_has_enchantment(params, tag)
        }
        DynamicLootCondition::DamageSourceProperties(predicate) => {
            predicates::matches_damage_source(predicate, params)
        }
        DynamicLootCondition::TimeCheck {
            clock,
            value,
            period,
        } => predicates::matches_time(clock, value, *period, params),
        DynamicLootCondition::ValueCheck { value, range } => {
            predicates::matches_value(*value, range, params, rng)
        }
        DynamicLootCondition::IntValueCheck { value, range } => {
            predicates::matches_int_value(*value, range, rng)
        }
        DynamicLootCondition::EntityScores { entity, scores } => {
            predicates::matches_scores(entity, scores, params)
        }
        DynamicLootCondition::EnvironmentAttributeCheck { attribute, value } => {
            predicates::matches_environment_attribute(attribute, value, params)
        }
        DynamicLootCondition::Reference(name) => evaluate_predicate(name, params),
    }
}

fn check_condition(
    cond: LootCondition,
    has_silk_touch: bool,
    has_shears: bool,
    params: &LootContextParameters,
    rng: &mut RandomGenerator,
) -> bool {
    match cond {
        LootCondition::None => true,
        LootCondition::Never => false,
        LootCondition::LocationCheck { offset, predicate } => {
            predicates::matches_location(offset, predicate, params)
        }
        LootCondition::MatchBlock(predicate) => predicates::matches_block(predicate, params),
        LootCondition::MatchTool(predicate) => predicates::matches_tool(predicate, params),
        LootCondition::WeatherCheck {
            raining,
            thundering,
        } => weather_matches(params, raining, thundering),
        LootCondition::EntityProperties { target, predicate } => {
            predicates::matches_entity(target, predicate, params)
        }
        LootCondition::EnchantmentActiveCheck { active } => {
            params.enchantment_active == Some(active)
        }
        LootCondition::DamageSourceTag { tag, expected } => params
            .damage_type
            .is_some_and(|damage| damage.is_tagged_with(tag) == Some(expected)),
        LootCondition::Inverted(condition) => {
            !check_condition(*condition, has_silk_touch, has_shears, params, rng)
        }
        LootCondition::SilkTouch => has_silk_touch,
        LootCondition::NoSilkTouch => !has_silk_touch,
        LootCondition::Shears => has_shears,
        LootCondition::SilkTouchOrShears => has_silk_touch || has_shears,
        LootCondition::NoSilkTouchOrShears => !has_silk_touch && !has_shears,
        LootCondition::KilledByPlayer => params.killed_by_player.unwrap_or(false),
        LootCondition::SurvivesExplosion => params
            .explosion_radius
            .is_none_or(|radius| radius <= 1.0 || rng.next_f32() <= 1.0 / radius),
        LootCondition::RandomChance { chance } => rng.next_f32() < chance,
        LootCondition::RandomChanceWithEnchantmentLevel {
            base,
            per_level_above_first,
        } => rng.next_f32() < enchantment_level_chance(base, per_level_above_first, params),
        LootCondition::RandomChanceWithEnchantedBonus {
            enchantment,
            unenchanted_chance,
            enchanted_chance_base,
            enchanted_chance_per_level_above_first,
        } => {
            let level = attacker_enchantment_level(params, enchantment);
            let chance = if level > 0 {
                enchanted_chance_base + enchanted_chance_per_level_above_first * (level - 1) as f32
            } else {
                unenchanted_chance
            };
            rng.next_f32() < chance
        }
        LootCondition::RandomChanceWithLooting {
            chance,
            looting_multiplier,
        } => {
            let level = attacker_enchantment_level(params, "minecraft:looting");
            let chance = chance + (level as f32) * looting_multiplier;
            rng.next_f32() < chance
        }
        LootCondition::TableBonus {
            enchantment,
            chances,
        } => {
            let index = (tool_enchantment_level(params, enchantment).max(0) as usize)
                .min(chances.len().saturating_sub(1));
            chances
                .get(index)
                .is_some_and(|chance| rng.next_f32() < *chance)
        }
        LootCondition::AllOf(conditions) => conditions
            .iter()
            .all(|c| check_condition(*c, has_silk_touch, has_shears, params, rng)),
        LootCondition::AnyOf(conditions) => conditions
            .iter()
            .any(|c| check_condition(*c, has_silk_touch, has_shears, params, rng)),
        LootCondition::EntityOnFire => params.is_on_fire.unwrap_or_else(|| {
            params
                .this_entity
                .is_some_and(|entity| entity.get_entity().is_on_fire())
        }),
        LootCondition::DirectAttackerWeaponEnchantment(tag) => {
            direct_attacker_weapon_has_enchantment(params, tag)
        }
        LootCondition::DamageSourceProperties(predicate) => {
            predicates::matches_damage_source(predicate, params)
        }
        LootCondition::TimeCheck {
            clock,
            value,
            period,
        } => predicates::matches_time(clock, value, period, params),
        LootCondition::ValueCheck { value, range } => {
            predicates::matches_value(value, range, params, rng)
        }
        LootCondition::Reference(name) => evaluate_predicate(name, params),
    }
}

/// Tests the requirements of an enchantment effect, vanilla's or a datapack's.
pub(crate) fn test_enchantment_condition(
    condition: pumpkin_data::enchantment_loader::EnchantmentCondition,
    params: &LootContextParameters<'_>,
) -> bool {
    use pumpkin_data::enchantment_loader::EnchantmentCondition;
    match condition {
        EnchantmentCondition::BuiltIn(condition) => test_loot_condition(condition, params),
        EnchantmentCondition::Loaded(condition) => {
            let has_silk_touch = params.tool.as_ref().is_some_and(|tool| {
                tool.get_enchantment_level(&pumpkin_data::Enchantment::SILK_TOUCH) > 0
            });
            let has_shears = params
                .tool
                .as_ref()
                .is_some_and(|tool| tool.item.id == pumpkin_data::item::Item::SHEARS.id);
            let mut rng = RandomGenerator::Xoroshiro(
                pumpkin_util::random::xoroshiro128::Xoroshiro::from_seed(rand::random()),
            );
            check_dynamic_condition(condition, has_silk_touch, has_shears, params, &mut rng)
        }
    }
}

pub(crate) fn test_loot_condition(
    condition: LootCondition,
    params: &LootContextParameters<'_>,
) -> bool {
    let has_silk_touch = params
        .tool
        .as_ref()
        .is_some_and(|tool| tool.get_enchantment_level(&pumpkin_data::Enchantment::SILK_TOUCH) > 0);
    let has_shears = params
        .tool
        .as_ref()
        .is_some_and(|tool| tool.item.id == pumpkin_data::item::Item::SHEARS.id);
    let mut rng = RandomGenerator::Xoroshiro(
        pumpkin_util::random::xoroshiro128::Xoroshiro::from_seed(rand::random()),
    );
    check_condition(condition, has_silk_touch, has_shears, params, &mut rng)
}

fn apply_bonus_formula(
    base_count: i32,
    bonus: LootBonusFormula,
    fortune_level: i32,
    rng: &mut RandomGenerator,
) -> i32 {
    match bonus {
        LootBonusFormula::OreDrops => {
            if fortune_level > 0 {
                let bonus = (rng.next_bounded_i32(fortune_level + 2) - 1).max(0);
                base_count * (bonus + 1)
            } else {
                base_count
            }
        }
        LootBonusFormula::UniformBonusCount(bonus_multiplier) => {
            let bound = fortune_level
                .saturating_mul(bonus_multiplier)
                .saturating_add(1);
            if bound > 0 {
                base_count.saturating_add(rng.next_bounded_i32(bound))
            } else {
                base_count
            }
        }
        LootBonusFormula::BinomialWithBonusCount { extra, probability } => {
            let n = fortune_level + extra;
            let mut bonus_count = 0;
            for _ in 0..n {
                if rng.next_f32() < probability {
                    bonus_count += 1;
                }
            }
            base_count + bonus_count
        }
    }
}

#[must_use]
pub fn generate_loot(table: &LootTable, seed: i64) -> Vec<ItemStack> {
    generate_loot_with_context(table, seed, &LootContextParameters::default())
}
#[must_use]
pub fn generate_loot_with_context(
    table: &LootTable,
    seed: i64,
    params: &LootContextParameters<'_>,
) -> Vec<ItemStack> {
    LootRng::new(None, seed, params.world)
        .with(|rng| generation::generate(generation::Table::Static(table), rng, params))
}
pub use generate_loot as generate_chest_loot;
#[must_use]
pub fn generate_dynamic_loot(table: &DynamicLootTable, seed: i64) -> Vec<ItemStack> {
    generate_dynamic_loot_with_context(table, seed, &LootContextParameters::default())
}
#[must_use]
pub fn generate_dynamic_loot_with_context(
    table: &DynamicLootTable,
    seed: i64,
    params: &LootContextParameters<'_>,
) -> Vec<ItemStack> {
    LootRng::new(table.random_sequence.as_deref(), seed, params.world)
        .with(|rng| generation::generate(generation::Table::Dynamic(table), rng, params))
}

/// The random source of one loot roll, vanilla `LootContext.random`.
pub enum LootRng {
    /// `RandomSource.create(seed)` for a non-zero seed, else a fresh level-style random.
    Owned(RandomGenerator),
    /// The server's `RandomSequences` entry for the table's `random_sequence`.
    Sequence {
        server: std::sync::Arc<crate::server::Server>,
        key: String,
        world_seed: i64,
    },
}

impl LootRng {
    /// Vanilla `LootContext.Builder.withOptionalRandomSeed(seed).create(randomSequence)`: a
    /// non-zero seed wins, then the table's random sequence, then the level random.
    #[must_use]
    pub fn new(random_sequence: Option<&str>, seed: i64, world: Option<&World>) -> Self {
        if seed != 0 {
            return Self::Owned(RandomGenerator::Legacy(LegacyRand::from_seed(seed as u64)));
        }
        if let Some(key) = random_sequence
            && let Some(server) = world.and_then(|world| world.server.upgrade())
        {
            let world_seed = server.level_info.load().world_gen_settings.seed;
            return Self::Sequence {
                server,
                key: key.to_string(),
                world_seed,
            };
        }
        Self::Owned(RandomGenerator::Legacy(LegacyRand::from_seed(
            rand::random(),
        )))
    }

    /// Runs `f` with the random source; a sequence stays locked for the call.
    pub fn with<T>(&mut self, f: impl FnOnce(&mut RandomGenerator) -> T) -> T {
        match self {
            Self::Owned(rng) => f(rng),
            Self::Sequence {
                server,
                key,
                world_seed,
            } => {
                let mut sequences = server
                    .random_sequences
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                f(sequences.get_or_create_key(key, *world_seed).random())
            }
        }
    }
}

/// Generated loot and the random source that rolled it, which vanilla `LootTable.fill` keeps
/// using to place the items.
pub struct LootRoll {
    pub items: Vec<ItemStack>,
    pub rng: LootRng,
}

impl From<Vec<ItemStack>> for LootRoll {
    fn from(items: Vec<ItemStack>) -> Self {
        Self {
            items,
            rng: LootRng::new(None, 0, None),
        }
    }
}

/// Vanilla `LootTable.getRandomItems(LootContext)`, keeping the context random for placement.
#[must_use]
pub fn roll_loot(handle: &LootTableHandle, seed: i64, params: &LootContextParameters) -> LootRoll {
    let mut rng = LootRng::new(handle.random_sequence(), seed, params.world);
    let table = match handle {
        LootTableHandle::Static(table, _) => generation::Table::Static(table),
        LootTableHandle::Dynamic(table) => generation::Table::Dynamic(table),
    };
    let items = rng.with(|rng| generation::generate(table, rng, params));
    LootRoll { items, rng }
}

/// A handle to either a compile-time static loot table or a datapack dynamic loot table.
#[derive(Clone, Debug)]
pub enum LootTableHandle {
    /// A vanilla table and its `random_sequence` (the table id for every vanilla table).
    Static(&'static LootTable, Option<Box<str>>),
    Dynamic(std::sync::Arc<DynamicLootTable>),
}

impl From<&'static LootTable> for LootTableHandle {
    fn from(t: &'static LootTable) -> Self {
        Self::Static(t, None)
    }
}

impl From<std::sync::Arc<DynamicLootTable>> for LootTableHandle {
    fn from(t: std::sync::Arc<DynamicLootTable>) -> Self {
        Self::Dynamic(t)
    }
}

impl LootTableHandle {
    /// A vanilla table looked up by `key`: its `random_sequence` is the table id.
    #[must_use]
    pub fn vanilla(table: &'static LootTable, key: &str) -> Self {
        let key = if key.contains(':') {
            key.into()
        } else {
            format!("minecraft:{key}").into_boxed_str()
        };
        Self::Static(table, Some(key))
    }

    /// Vanilla `LootTable.randomSequence`.
    #[must_use]
    pub fn random_sequence(&self) -> Option<&str> {
        match self {
            Self::Static(_, sequence) => sequence.as_deref(),
            Self::Dynamic(table) => table.random_sequence.as_deref(),
        }
    }

    #[must_use]
    pub fn generate_loot(&self, seed: i64) -> Vec<ItemStack> {
        self.generate_loot_with_context(seed, &LootContextParameters::default())
    }

    #[must_use]
    pub fn generate_loot_with_context(
        &self,
        seed: i64,
        params: &LootContextParameters,
    ) -> Vec<ItemStack> {
        generate_loot_from_handle(self, seed, params)
    }
}

thread_local! {
    static ACTIVE_PREDICATES: std::cell::RefCell<std::collections::HashSet<String>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}

struct PredicateGuard(String);

impl Drop for PredicateGuard {
    fn drop(&mut self) {
        ACTIVE_PREDICATES.with(|set| {
            set.borrow_mut().remove(&self.0);
        });
    }
}

#[must_use]
pub fn evaluate_predicate(predicate_name: &str, params: &LootContextParameters<'_>) -> bool {
    try_evaluate_predicate(predicate_name, params).unwrap_or(false)
}

/// Tests the named predicate; `None` when there is no such predicate.
#[must_use]
pub fn try_evaluate_predicate(
    predicate_name: &str,
    params: &LootContextParameters<'_>,
) -> Option<bool> {
    let full_key = if predicate_name.contains(':') {
        predicate_name.to_string()
    } else {
        format!("minecraft:{predicate_name}")
    };
    let inserted = ACTIVE_PREDICATES.with(|set| set.borrow_mut().insert(full_key.clone()));
    if !inserted {
        tracing::warn!("Recursive loot predicate evaluation detected for '{full_key}'");
        return Some(false);
    }
    let _guard = PredicateGuard(full_key.clone());

    if let Some(world) = params.world
        && let Some(server) = world.server.upgrade()
        && let Some(val) = server
            .datapack_manager
            .get_predicate(&full_key)
            .or_else(|| server.datapack_manager.get_predicate(predicate_name))
    {
        return Some(evaluate_predicate_value(&val, params));
    }
    pumpkin_data::loot_table::get_loot_predicate(&full_key)
        .or_else(|| pumpkin_data::loot_table::get_loot_predicate(predicate_name))
        .map(|val| evaluate_predicate_value(val, params))
}

#[must_use]
pub fn evaluate_predicate_value(
    value: &serde_json::Value,
    params: &LootContextParameters<'_>,
) -> bool {
    pumpkin_util::loot_table::parser::parse_condition_with_predicates(value, &|name| {
        pumpkin_data::loot_table::get_loot_predicate(name).cloned()
    })
    .map_or_else(
        || {
            if value.is_object() && params.this_entity.is_some() {
                predicates::matches_entity(LootEntityTarget::This, value, params)
            } else {
                false
            }
        },
        |cond| {
            let has_silk_touch = params.tool.as_ref().is_some_and(|tool| {
                tool.get_enchantment_level(&pumpkin_data::Enchantment::SILK_TOUCH) > 0
            });
            let has_shears = params
                .tool
                .as_ref()
                .is_some_and(|tool| tool.item.id == pumpkin_data::item::Item::SHEARS.id);
            let mut rng = RandomGenerator::Legacy(LegacyRand::from_seed(rand::random()));
            check_dynamic_condition(&cond, has_silk_touch, has_shears, params, &mut rng)
        },
    )
}

/// Whether `stack` matches a vanilla `ItemPredicate` given as JSON.
#[must_use]
pub fn item_predicate_matches(stack: &ItemStack, predicate: &serde_json::Value) -> bool {
    predicates::item_matches(stack, predicate)
}

/// Whether a damage matches a vanilla `DamageSourcePredicate` given as JSON, seen from
/// `origin` (vanilla `DamageSourcePredicate.matches(level, position, source)`).
#[must_use]
pub fn damage_source_predicate_matches(
    predicate: &serde_json::Value,
    world: &World,
    origin: pumpkin_util::math::vector3::Vector3<f64>,
    damage_type: DamageType,
    direct: Option<&dyn EntityBase>,
    attacker: Option<&dyn EntityBase>,
) -> bool {
    predicates::matches_damage_source(
        predicate,
        &LootContextParameters {
            world: Some(world),
            position: Some(origin),
            damage_type: Some(damage_type),
            killer_entity: attacker,
            direct_killer_entity: direct,
            ..Default::default()
        },
    )
}

/// Vanilla `EntityPredicate.matches(level, position, entity)`: a missing entity never matches.
#[must_use]
pub fn entity_predicate_matches(
    predicate: &serde_json::Value,
    entity: Option<&dyn EntityBase>,
    world: &World,
    origin: pumpkin_util::math::vector3::Vector3<f64>,
) -> bool {
    predicates::matches_entity(
        LootEntityTarget::This,
        predicate,
        &LootContextParameters {
            world: Some(world),
            this_entity: entity,
            position: Some(origin),
            is_raining: Some(world.is_raining()),
            is_thundering: Some(world.is_thundering()),
            ..Default::default()
        },
    )
}

/// Vanilla `state.is(blocks) && StatePropertiesPredicate.matches(state)` for the optional
/// `blocks` holder set and `state` properties of a trigger.
#[must_use]
pub fn block_state_matches(
    state: &'static BlockState,
    blocks: Option<&serde_json::Value>,
    properties: Option<&serde_json::Value>,
) -> bool {
    let mut predicate = serde_json::Map::new();
    if let Some(blocks) = blocks {
        predicate.insert("blocks".to_owned(), blocks.clone());
    }
    if let Some(properties) = properties {
        predicate.insert("state".to_owned(), properties.clone());
    }
    predicates::matches_block(
        &serde_json::Value::Object(predicate),
        &LootContextParameters {
            block_state: Some(state),
            ..Default::default()
        },
    )
}

/// Whether `position` in `world` matches a vanilla `LocationPredicate` given as JSON.
#[must_use]
pub fn location_predicate_matches(
    world: &World,
    position: pumpkin_util::math::vector3::Vector3<f64>,
    predicate: &serde_json::Value,
) -> bool {
    predicates::matches_location(
        [0, 0, 0],
        predicate,
        &LootContextParameters {
            world: Some(world),
            position: Some(position),
            ..Default::default()
        },
    )
}

#[must_use]
pub fn get_loot_table(key: &str) -> Option<LootTableHandle> {
    let full_key = if key.contains(':') {
        key.to_string()
    } else {
        format!("minecraft:{key}")
    };
    pumpkin_data::loot_table::get_loot_table(key)
        .or_else(|| pumpkin_data::loot_table::get_loot_table(&full_key))
        .map(|table| LootTableHandle::vanilla(table, &full_key))
}

#[must_use]
pub fn generate_loot_from_handle(
    handle: &LootTableHandle,
    seed: i64,
    params: &LootContextParameters,
) -> Vec<ItemStack> {
    roll_loot(handle, seed, params).items
}

/// Places loot into empty slots of `slots`. Occupied slots stay.
pub fn place_items_in_slots(slots: &mut [ItemStack], roll: LootRoll) {
    let empty_slots = slots
        .iter()
        .enumerate()
        .filter(|(_, stack)| stack.is_empty())
        .map(|(slot, _)| slot)
        .collect();
    place_items(empty_slots, roll, |slot, item| {
        slots[slot] = item;
    });
}

/// Vanilla `RandomizableContainer.unpackLootTable` lock protocol for concurrent containers.
///
/// Takes the pending loot-table key so another unpack cannot run, runs `generate` with neither
/// chest lock held, then places into still-empty slots so concurrent inserts stay. Like vanilla
/// `LootTable.fill`, the slots are shuffled with the random source that rolled the loot.
pub fn unpack_loot_into_slots<const N: usize>(
    loot_table: &std::sync::Mutex<Option<String>>,
    seed: i64,
    items: &std::sync::RwLock<[ItemStack; N]>,
    generate: impl FnOnce(String, i64) -> LootRoll,
) -> Option<String> {
    let key = {
        let mut loot = loot_table
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loot.take()?
    };
    let roll = generate(key.clone(), seed);
    let mut slots = items
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    place_items_in_slots(&mut *slots, roll);
    Some(key)
}

fn place_items_in_chest(
    inventory: &std::sync::Arc<dyn pumpkin_inventory::Inventory>,
    roll: LootRoll,
) {
    let empty_slots = (0..inventory.size())
        .filter(|&slot| inventory.get_stack(slot).is_empty())
        .collect();
    place_items(empty_slots, roll, |slot, item| {
        inventory.set_stack(slot, item);
    });
}

/// Vanilla `LootTable.fill` placement: shuffled empty slots, split stacks, last slot first.
fn place_items(mut empty_slots: Vec<usize>, roll: LootRoll, mut set: impl FnMut(usize, ItemStack)) {
    let LootRoll {
        items: mut items_to_place,
        mut rng,
    } = roll;
    rng.with(|rng| {
        // Vanilla `getAvailableSlots`: `Util.shuffle` of the empty slots.
        for i in (1..empty_slots.len()).rev() {
            let j = rng.next_bounded_i32((i + 1) as i32) as usize;
            empty_slots.swap(i, j);
        }
        shuffle_and_split_items(&mut items_to_place, empty_slots.len(), rng);
    });

    for item in items_to_place {
        let Some(slot) = empty_slots.pop() else {
            tracing::warn!("Tried to over-fill a container");
            return;
        };
        set(slot, item);
    }
}

pub fn fill_chest_inventory_handle(
    inventory: &std::sync::Arc<dyn pumpkin_inventory::Inventory>,
    handle: &LootTableHandle,
    seed: i64,
    params: &LootContextParameters<'_>,
) {
    place_items_in_chest(inventory, roll_loot(handle, seed, params));
}

pub fn fill_chest_inventory(
    inventory: &std::sync::Arc<dyn pumpkin_inventory::Inventory>,
    table: &LootTable,
    seed: i64,
) {
    let mut rng = LootRng::new(None, seed, None);
    let items = rng.with(|rng| {
        generation::generate(
            generation::Table::Static(table),
            rng,
            &LootContextParameters::default(),
        )
    });
    place_items_in_chest(inventory, LootRoll { items, rng });
}

/// Vanilla `Mth.nextInt`, which draws nothing for a range of one number.
fn next_int(rng: &mut RandomGenerator, min: i32, max: i32) -> i32 {
    if min >= max {
        min
    } else {
        min + rng.next_bounded_i32(max - min + 1)
    }
}

/// Vanilla `LootTable.shuffleAndSplitItems`, which keeps the order of what is left in both lists.
fn shuffle_and_split_items(
    result: &mut Vec<ItemStack>,
    available_slots: usize,
    rng: &mut RandomGenerator,
) {
    let mut splittable: Vec<ItemStack> = Vec::new();
    let mut i = 0;
    while i < result.len() {
        if result[i].is_empty() {
            result.remove(i);
        } else if result[i].item_count > 1 {
            splittable.push(result.remove(i));
        } else {
            i += 1;
        }
    }

    while available_slots > result.len() + splittable.len() && !splittable.is_empty() {
        let idx = next_int(rng, 0, splittable.len() as i32 - 1) as usize;
        let mut stack = splittable.remove(idx);

        let count = stack.item_count as i32;
        let split_off = next_int(rng, 1, count / 2);
        stack.item_count = (count - split_off) as u8;
        let mut copy = stack.clone();
        copy.item_count = split_off as u8;

        if stack.item_count > 1 && rng.next_bool() {
            splittable.push(stack);
        } else {
            result.push(stack);
        }
        if copy.item_count > 1 && rng.next_bool() {
            splittable.push(copy);
        } else {
            result.push(copy);
        }
    }

    result.extend(splittable);

    let n = result.len();
    for i in (1..n).rev() {
        let j = rng.next_bounded_i32((i + 1) as i32) as usize;
        result.swap(i, j);
    }
}

pub(crate) fn add_stew_effect(
    stack: &mut ItemStack,
    effect: &pumpkin_data::effect::StatusEffect,
    duration: i32,
) {
    use pumpkin_data::data_component_impl::{SuspiciousStewEffect, SuspiciousStewEffectsImpl};
    let duration = if effect.instantaneous {
        duration
    } else {
        duration * 20
    };
    if let Some(effects) = stack.get_data_component_mut::<SuspiciousStewEffectsImpl>() {
        effects.effects.to_mut().push(SuspiciousStewEffect {
            effect: effect.minecraft_name.into(),
            duration,
        });
    }
}

#[cfg(test)]
mod tests;
