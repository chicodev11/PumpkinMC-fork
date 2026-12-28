use std::collections::HashSet;

use super::numbers::{provider_float, provider_int};
use super::slots::provide_slots;
use super::{
    DynamicLootCondition, DynamicLootEntry, DynamicLootEntryKind, DynamicLootFunction,
    DynamicLootPool, DynamicLootTable, Item, ItemStack, LootCondition, LootContextParameters,
    LootEntry, LootEntryKind, LootFunction, LootFunctionKind, LootNumberProvider, LootPool,
    LootTable, LootTableHandle, RandomGenerator, RandomImpl, Taggable, add_stew_effect,
    apply_bonus_formula, check_condition, check_dynamic_condition, get_loot_table, smelt,
};
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::DataComponentImpl;
use pumpkin_data::effect::StatusEffect;

#[derive(Clone, Copy)]
pub(super) enum Table<'a> {
    Static(&'a LootTable),
    Dynamic(&'a DynamicLootTable),
}

#[derive(Clone, Copy)]
enum Pool<'a> {
    Static(&'a LootPool),
    Dynamic(&'a DynamicLootPool),
}
#[derive(Clone, Copy)]
enum Entries<'a> {
    Static(&'a [LootEntry]),
    Dynamic(&'a [DynamicLootEntry]),
}
#[derive(Clone, Copy)]
enum Entry<'a> {
    Static(&'a LootEntry),
    Dynamic(&'a DynamicLootEntry),
}
#[derive(Clone, Copy)]
enum Functions<'a> {
    Static(&'a [LootFunction]),
    Dynamic(&'a [DynamicLootFunction]),
}
#[derive(Clone, Copy)]
enum Condition<'a> {
    Static(LootCondition),
    Dynamic(&'a DynamicLootCondition),
}

enum Kind<'a> {
    Item(&'a str),
    Dynamic(&'a str),
    Empty,
    Tag(&'a str, bool),
    Alternatives(Entries<'a>),
    Group(Entries<'a>),
    Sequence(Entries<'a>),
    Table(&'a str),
    InlineTable(Table<'a>),
    Items(&'a [String], bool),
    Tables(&'a [DynamicLootEntryKind], bool),
    Slots(&'a serde_json::Value),
}

impl<'a> Table<'a> {
    fn pools(self) -> impl Iterator<Item = Pool<'a>> {
        let (s, d): (&[_], &[_]) = match self {
            Self::Static(table) => (table.pools, &[]),
            Self::Dynamic(table) => (&[], &table.pools),
        };
        s.iter()
            .map(Pool::Static)
            .chain(d.iter().map(Pool::Dynamic))
    }
    fn functions(self) -> Functions<'a> {
        match self {
            Self::Static(table) => Functions::Static(table.functions),
            Self::Dynamic(table) => Functions::Dynamic(&table.functions),
        }
    }
    const fn identity(self) -> *const () {
        match self {
            Self::Static(table) => std::ptr::from_ref(table).cast(),
            Self::Dynamic(table) => std::ptr::from_ref(table).cast(),
        }
    }
}
impl<'a> Pool<'a> {
    fn entries(self) -> Entries<'a> {
        match self {
            Self::Static(pool) => Entries::Static(pool.entries),
            Self::Dynamic(pool) => Entries::Dynamic(&pool.entries),
        }
    }
    const fn condition(self) -> Condition<'a> {
        match self {
            Self::Static(pool) => Condition::Static(pool.condition),
            Self::Dynamic(pool) => Condition::Dynamic(&pool.condition),
        }
    }
    fn functions(self) -> Functions<'a> {
        match self {
            Self::Static(pool) => Functions::Static(pool.functions),
            Self::Dynamic(pool) => Functions::Dynamic(&pool.functions),
        }
    }
    const fn rolls(self) -> (LootNumberProvider, LootNumberProvider) {
        match self {
            Self::Static(pool) => (pool.rolls, pool.bonus_rolls),
            Self::Dynamic(pool) => (pool.rolls, pool.bonus_rolls),
        }
    }
}
impl<'a> Entries<'a> {
    fn iter(self) -> impl Iterator<Item = Entry<'a>> {
        let (s, d): (&[_], &[_]) = match self {
            Self::Static(entries) => (entries, &[]),
            Self::Dynamic(entries) => (&[], entries),
        };
        s.iter()
            .map(Entry::Static)
            .chain(d.iter().map(Entry::Dynamic))
    }
}
impl<'a> Entry<'a> {
    fn kind(self) -> Kind<'a> {
        match self {
            Self::Static(entry) => match &entry.kind {
                LootEntryKind::Item(name) => Kind::Item(name),
                LootEntryKind::Dynamic(name) => Kind::Dynamic(name),
                LootEntryKind::Empty => Kind::Empty,
                LootEntryKind::Tag { name, expand } => Kind::Tag(name, *expand),
                LootEntryKind::Alternatives(entries) => {
                    Kind::Alternatives(Entries::Static(entries))
                }
                LootEntryKind::Group(children) => Kind::Group(Entries::Static(children)),
                LootEntryKind::Sequence(children) => Kind::Sequence(Entries::Static(children)),
                LootEntryKind::Table(key) => Kind::Table(key),
                LootEntryKind::InlineTable(table) => Kind::InlineTable(Table::Static(table)),
            },
            Self::Dynamic(entry) => match &entry.kind {
                DynamicLootEntryKind::Item(name) => Kind::Item(name),
                DynamicLootEntryKind::Dynamic(name) => Kind::Dynamic(name),
                DynamicLootEntryKind::Empty => Kind::Empty,
                DynamicLootEntryKind::Tag { name, expand } => Kind::Tag(name, *expand),
                DynamicLootEntryKind::Alternatives(entries) => {
                    Kind::Alternatives(Entries::Dynamic(entries))
                }
                DynamicLootEntryKind::Group(children) => Kind::Group(Entries::Dynamic(children)),
                DynamicLootEntryKind::Sequence(children) => {
                    Kind::Sequence(Entries::Dynamic(children))
                }
                DynamicLootEntryKind::Table(key) => Kind::Table(key),
                DynamicLootEntryKind::InlineTable(table) => {
                    Kind::InlineTable(Table::Dynamic(table))
                }
                DynamicLootEntryKind::Items { names, expand } => Kind::Items(names, *expand),
                DynamicLootEntryKind::Tables { tables, expand } => Kind::Tables(tables, *expand),
                DynamicLootEntryKind::Slots(source) => Kind::Slots(source),
            },
        }
    }
    const fn condition(self) -> Condition<'a> {
        match self {
            Self::Static(entry) => Condition::Static(entry.condition),
            Self::Dynamic(entry) => Condition::Dynamic(&entry.condition),
        }
    }
    fn functions(self) -> Functions<'a> {
        match self {
            Self::Static(entry) => Functions::Static(entry.functions),
            Self::Dynamic(entry) => Functions::Dynamic(&entry.functions),
        }
    }
    fn weight(self, luck: f32) -> i32 {
        let (weight, quality) = match self {
            Self::Static(entry) => (entry.weight, entry.quality),
            Self::Dynamic(entry) => (entry.weight, entry.quality),
        };
        (weight as f32 + quality as f32 * luck).floor().max(0.0) as i32
    }
}
type FunctionItem<'a> = (
    &'a LootFunctionKind,
    Condition<'a>,
    Option<&'a str>,
    Option<&'a serde_json::Value>,
);

impl<'a> Functions<'a> {
    fn iter(self) -> impl Iterator<Item = FunctionItem<'a>> {
        let (s, d): (&[_], &[_]) = match self {
            Self::Static(functions) => (functions, &[]),
            Self::Dynamic(functions) => (&[], functions),
        };
        s.iter()
            .map(|function: &LootFunction| {
                (
                    &function.kind,
                    Condition::Static(function.condition),
                    function.enchantment,
                    function.json.map(|json| &**json),
                )
            })
            .chain(d.iter().map(|function: &DynamicLootFunction| {
                (
                    &function.kind,
                    Condition::Dynamic(&function.condition),
                    function.enchantment.as_deref(),
                    function.json.as_ref(),
                )
            }))
    }
    const fn is_empty(self) -> bool {
        match self {
            Self::Static(functions) => functions.is_empty(),
            Self::Dynamic(functions) => functions.is_empty(),
        }
    }
}

struct Candidate<'a> {
    entry: Entry<'a>,
    item: Option<&'static Item>,
    /// One table of an expanded table list.
    table: Option<&'a DynamicLootEntryKind>,
    parents: Vec<Functions<'a>>,
}
struct Stack {
    item: &'static Item,
    count: i32,
    patch: Vec<(DataComponent, Option<Box<dyn DataComponentImpl>>)>,
}

impl Stack {
    const fn one(item: &'static Item) -> Self {
        Self {
            item,
            count: 1,
            patch: Vec::new(),
        }
    }
}

fn item_by_name(name: &str) -> Option<&'static Item> {
    Item::from_registry_key(name.trim_start_matches("minecraft:"))
}

fn tag_items(tag: &str) -> impl Iterator<Item = &'static Item> {
    Item::get_tag_values(tag)
        .unwrap_or_default()
        .iter()
        .filter_map(|name| item_by_name(name))
}

pub(super) fn generate(
    table: Table<'_>,
    rng: &mut RandomGenerator,
    params: &LootContextParameters<'_>,
) -> Vec<ItemStack> {
    let has_silk_touch = params
        .tool
        .as_ref()
        .is_some_and(|tool| tool.get_enchantment_level(&pumpkin_data::Enchantment::SILK_TOUCH) > 0);
    let has_shears = params
        .tool
        .as_ref()
        .is_some_and(|tool| tool.item == &Item::SHEARS);
    let mut generator = Generator {
        params,
        rng,
        visited: HashSet::new(),
        has_silk_touch,
        has_shears,
    };
    let mut stacks = Vec::new();
    generator.table(table, &[], &mut stacks);
    let mut result = Vec::new();
    for stack in stacks {
        let mut template = ItemStack::new(1, stack.item);
        template.patch = stack.patch;
        // The limit counts a `max_stack_size` that a function set.
        let max_count = i32::from(template.get_max_stack_size()).max(1);
        let mut count = stack.count;
        while count > 0 {
            let split = count.min(max_count);
            let mut item_stack = template.clone();
            item_stack.item_count = split as u8;
            result.push(item_stack);
            count -= split;
        }
    }
    result
}

pub(super) mod component_functions;
pub(super) mod functions;

struct Generator<'a, 'b> {
    params: &'a LootContextParameters<'b>,
    rng: &'a mut RandomGenerator,
    visited: HashSet<*const ()>,
    has_silk_touch: bool,
    has_shears: bool,
}

fn chain<'a>(functions: Functions<'a>, outer: &[Functions<'a>]) -> Vec<Functions<'a>> {
    let mut chain = Vec::with_capacity(outer.len() + usize::from(!functions.is_empty()));
    if !functions.is_empty() {
        chain.push(functions);
    }
    chain.extend_from_slice(outer);
    chain
}

impl Generator<'_, '_> {
    fn test(&mut self, condition: Condition<'_>) -> bool {
        match condition {
            Condition::Static(condition) => check_condition(
                condition,
                self.has_silk_touch,
                self.has_shears,
                self.params,
                self.rng,
            ),
            Condition::Dynamic(condition) => check_dynamic_condition(
                condition,
                self.has_silk_touch,
                self.has_shears,
                self.params,
                self.rng,
            ),
        }
    }
    fn number_int(&mut self, provider: LootNumberProvider) -> i32 {
        provider_int(provider, self.params, self.rng)
    }
    fn number_float(&mut self, provider: LootNumberProvider) -> f32 {
        provider_float(provider, self.params, self.rng)
    }
    fn table(&mut self, table: Table<'_>, outer: &[Functions<'_>], output: &mut Vec<Stack>) {
        let identity = table.identity();
        if !self.visited.insert(identity) {
            tracing::warn!("Detected recursive loot table");
            return;
        }
        let chain = chain(table.functions(), outer);
        for pool in table.pools() {
            self.pool(pool, &chain, output);
        }
        self.visited.remove(&identity);
    }
    fn pool(&mut self, pool: Pool<'_>, outer: &[Functions<'_>], output: &mut Vec<Stack>) {
        if !self.test(pool.condition()) {
            return;
        }
        let functions = chain(pool.functions(), outer);
        let (rolls, bonus) = pool.rolls();
        let rolls = self
            .number_int(rolls)
            .saturating_add((self.number_float(bonus) * self.params.luck).floor() as i32);
        for _ in 0..rolls {
            let mut candidates = Vec::new();
            for entry in pool.entries().iter() {
                self.expand(entry, &mut Vec::new(), &mut candidates);
            }
            candidates.retain(|candidate| candidate.entry.weight(self.params.luck) > 0);
            let Some(total) = candidates.iter().try_fold(0i32, |sum, candidate| {
                sum.checked_add(candidate.entry.weight(self.params.luck))
            }) else {
                tracing::warn!("Loot pool weights overflow");
                continue;
            };
            if candidates.is_empty() || total <= 0 {
                continue;
            }
            let selected = if candidates.len() == 1 {
                0
            } else {
                let mut pick = self.rng.next_bounded_i32(total);
                let Some(index) = candidates.iter().position(|candidate| {
                    pick -= candidate.entry.weight(self.params.luck);
                    pick < 0
                }) else {
                    continue;
                };
                index
            };
            let candidate = &candidates[selected];
            let mut entry_functions = chain(candidate.entry.functions(), &[]);
            entry_functions.extend(candidate.parents.iter().rev().copied());
            entry_functions.extend_from_slice(&functions);
            self.create(candidate, &entry_functions, output);
        }
    }
    fn expand<'a>(
        &mut self,
        entry: Entry<'a>,
        parents: &mut Vec<Functions<'a>>,
        output: &mut Vec<Candidate<'a>>,
    ) -> bool {
        if !self.test(entry.condition()) {
            return false;
        }
        if let Kind::Alternatives(children) | Kind::Group(children) | Kind::Sequence(children) =
            entry.kind()
        {
            let has_functions = !entry.functions().is_empty();
            if has_functions {
                parents.push(entry.functions());
            }
            let result = match entry.kind() {
                Kind::Alternatives(_) => children
                    .iter()
                    .any(|child| self.expand(child, parents, output)),
                Kind::Sequence(_) => children
                    .iter()
                    .all(|child| self.expand(child, parents, output)),
                Kind::Group(_) => {
                    for child in children.iter() {
                        self.expand(child, parents, output);
                    }
                    true
                }
                _ => false,
            };
            if has_functions {
                parents.pop();
            }
            return result;
        }
        let mut push = |item, table| {
            output.push(Candidate {
                entry,
                item,
                table,
                parents: parents.clone(),
            });
        };
        match entry.kind() {
            Kind::Tag(name, true) => {
                for item in tag_items(name) {
                    push(Some(item), None);
                }
            }
            Kind::Items(names, true) => {
                for item in names.iter().filter_map(|name| item_by_name(name)) {
                    push(Some(item), None);
                }
            }
            Kind::Tables(tables, true) => {
                for table in tables {
                    push(None, Some(table));
                }
            }
            _ => push(None, None),
        }
        true
    }
    fn create(
        &mut self,
        candidate: &Candidate<'_>,
        functions: &[Functions<'_>],
        output: &mut Vec<Stack>,
    ) {
        if let Some(item) = candidate.item {
            self.emit(Stack::one(item), functions, output);
            return;
        }
        if let Some(table) = candidate.table {
            self.nested_table(table, functions, output);
            return;
        }
        match candidate.entry.kind() {
            Kind::Item(name) => {
                if let Some(item) = item_by_name(name) {
                    self.emit(Stack::one(item), functions, output);
                }
            }
            Kind::Dynamic(name) => {
                if matches!(name, "minecraft:sherds" | "sherds")
                    && let Some(world) = self.params.world
                    && let Some(pos) = self.params.position
                    && let Some(entity) =
                        world.get_block_entity(&pumpkin_util::math::position::BlockPos::floored_v(
                            pos,
                        ))
                    && let Some(pot) = entity
                        .as_any()
                        .downcast_ref::<crate::block::entities::decorated_pot::DecoratedPotBlockEntity>()
                {
                    let decorations = pot.get_decorations();
                    for side in [
                        decorations.left,
                        decorations.back,
                        decorations.front,
                        decorations.right,
                    ]
                    .into_iter()
                    .flatten()
                    {
                        self.emit(
                            Stack {
                                item: side.item,
                                count: i32::from(side.item_count),
                                patch: side.patch,
                            },
                            functions,
                            output,
                        );
                    }
                }
            }
            Kind::Tag(name, _) => {
                for item in tag_items(name) {
                    self.emit(Stack::one(item), functions, output);
                }
            }
            Kind::Items(names, _) => {
                for item in names.iter().filter_map(|name| item_by_name(name)) {
                    self.emit(Stack::one(item), functions, output);
                }
            }
            Kind::Slots(source) => {
                for item in provide_slots(source, None, self.params).item_copies() {
                    if item.is_empty() {
                        continue;
                    }
                    let stack = Stack {
                        item: item.item,
                        count: i32::from(item.item_count),
                        patch: item.patch,
                    };
                    self.emit(stack, functions, output);
                }
            }
            Kind::Table(key) => self.named_table(key, functions, output),
            Kind::Tables(tables, _) => {
                for table in tables {
                    self.nested_table(table, functions, output);
                }
            }
            Kind::InlineTable(table) => self.table(table, functions, output),
            Kind::Empty | Kind::Alternatives(_) | Kind::Group(_) | Kind::Sequence(_) => {}
        }
    }
    fn named_table(&mut self, key: &str, functions: &[Functions<'_>], output: &mut Vec<Stack>) {
        let handle = self
            .params
            .world
            .map_or_else(|| get_loot_table(key), |world| world.get_loot_table(key));
        match &handle {
            Some(LootTableHandle::Static(table, _)) => {
                self.table(Table::Static(table), functions, output);
            }
            Some(LootTableHandle::Dynamic(table)) => {
                self.table(Table::Dynamic(table), functions, output);
            }
            None => tracing::warn!("Unknown loot table {key}"),
        }
    }
    /// One table of a `loot_table` entry with a list.
    fn nested_table(
        &mut self,
        table: &DynamicLootEntryKind,
        functions: &[Functions<'_>],
        output: &mut Vec<Stack>,
    ) {
        match table {
            DynamicLootEntryKind::Table(key) => self.named_table(key, functions, output),
            DynamicLootEntryKind::InlineTable(table) => {
                self.table(Table::Dynamic(table), functions, output);
            }
            _ => {}
        }
    }
    /// Runs a JSON function on the full `ItemStack` the stack stands for.
    fn run_json_on(&mut self, stack: &mut Stack, json: &serde_json::Value) {
        let mut item = ItemStack::new(1, stack.item);
        item.patch = std::mem::take(&mut stack.patch);
        self.run_json(&mut item, &mut stack.count, json);
        stack.item = item.item;
        stack.patch = item.patch;
    }
    fn emit(&mut self, mut stack: Stack, functions: &[Functions<'_>], output: &mut Vec<Stack>) {
        for functions in functions {
            for (kind, condition, enchantment, json) in functions.iter() {
                if !self.test(condition) {
                    continue;
                }
                match kind.clone() {
                    LootFunctionKind::SetCount { count, add } => {
                        let count = self.number_int(count);
                        stack.count = if add {
                            stack.count.max(0).saturating_add(count)
                        } else {
                            count
                        };
                    }
                    LootFunctionKind::ApplyBonus(formula) => {
                        if self.params.tool.is_none() {
                            continue;
                        }
                        stack.count = apply_bonus_formula(
                            stack.count.max(0),
                            formula,
                            enchantment
                                .map_or(0, |name| super::tool_enchantment_level(self.params, name)),
                            self.rng,
                        );
                    }
                    LootFunctionKind::EnchantedCountIncrease { count, limit } => {
                        let level = enchantment.map_or(0, |name| {
                            super::attacker_enchantment_level(self.params, name)
                        });
                        if level > 0 {
                            let addition = (f64::from(level as f32 * self.number_float(count))
                                + 0.5)
                                .floor() as i32;
                            stack.count = stack.count.max(0).saturating_add(addition);
                            if limit > 0 {
                                stack.count = stack.count.min(limit);
                            }
                        }
                    }
                    LootFunctionKind::LimitCount { min, max } => {
                        let count = stack.count.max(0);
                        let min = min.map(|value| self.number_int(value));
                        let max = max.map(|value| self.number_int(value));
                        stack.count = match (min, max) {
                            (Some(min), Some(max)) => count.clamp(min, max.max(min)),
                            (Some(min), None) => count.max(min),
                            (None, Some(max)) => count.min(max),
                            (None, None) => count,
                        };
                    }
                    LootFunctionKind::ExplosionDecay => {
                        if let Some(radius) = self.params.explosion_radius {
                            stack.count = (0..stack.count.max(0))
                                .filter(|_| self.rng.next_f32() <= 1.0 / radius)
                                .count() as i32;
                        }
                    }
                    LootFunctionKind::FurnaceSmelt => {
                        if stack.count <= 0 {
                            continue;
                        }
                        let mut input = ItemStack::new(1, stack.item);
                        input.patch = std::mem::take(&mut stack.patch);
                        let use_input_count = json
                            .and_then(|json| json.get("use_input_count"))
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(true);
                        if let Some((result, count)) = smelt(&input, stack.count, use_input_count) {
                            stack.item = result.item;
                            stack.count = count;
                            stack.patch = result.patch;
                        } else {
                            stack.patch = input.patch;
                        }
                    }
                    LootFunctionKind::SetStewEffect(effects) => {
                        if stack.item != &Item::SUSPICIOUS_STEW || effects.is_empty() {
                            continue;
                        }
                        let entry =
                            &effects[self.rng.next_bounded_i32(effects.len() as i32) as usize];
                        let duration = self.number_int(entry.duration);
                        let Some(effect) = StatusEffect::from_minecraft_name(&entry.effect) else {
                            continue;
                        };
                        let mut template = ItemStack::new(1, stack.item);
                        template.patch = std::mem::take(&mut stack.patch);
                        add_stew_effect(&mut template, effect, duration);
                        stack.patch = template.patch;
                    }
                    LootFunctionKind::Json => {
                        if let Some(json) = json {
                            self.run_json_on(&mut stack, json);
                        }
                    }
                }
            }
        }
        output.push(stack);
    }
}

/// A loot context the caller drives step by step, sharing one random source: vanilla code
/// that evaluates loot pieces outside a table (villager trades, `VillagerTrade.getOffer`).
pub struct LootSession<'a, 'b>(Generator<'a, 'b>);

/// Runs `f` with a [`LootSession`] over `rng` and `params`.
pub fn with_session<T>(
    rng: &mut RandomGenerator,
    params: &LootContextParameters<'_>,
    f: impl FnOnce(&mut LootSession<'_, '_>) -> T,
) -> T {
    let has_silk_touch = params
        .tool
        .as_ref()
        .is_some_and(|tool| tool.get_enchantment_level(&pumpkin_data::Enchantment::SILK_TOUCH) > 0);
    let has_shears = params
        .tool
        .as_ref()
        .is_some_and(|tool| tool.item == &Item::SHEARS);
    f(&mut LootSession(Generator {
        params,
        rng,
        visited: HashSet::new(),
        has_silk_touch,
        has_shears,
    }))
}

impl LootSession<'_, '_> {
    /// `RandomSource.nextInt(bound)` of the context.
    pub fn next_int(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        self.0.rng.next_bounded_i32(bound)
    }

    /// Vanilla `ContextIntProvider.getInt` for a JSON provider (`None` when it does not parse).
    pub fn int(&mut self, provider: &serde_json::Value) -> Option<i32> {
        self.0.json_int(provider)
    }

    /// Vanilla `ContextFloatProvider.getFloat` for a JSON provider.
    pub fn float(&mut self, provider: &serde_json::Value) -> Option<f32> {
        self.0.json_number(provider)
    }

    /// Vanilla `LootItemCondition.test` for a JSON condition; one that does not parse fails.
    pub fn test(&mut self, condition: &serde_json::Value) -> bool {
        let Some(condition) =
            pumpkin_util::loot_table::parser::parse_condition_with_predicates(condition, &|name| {
                pumpkin_data::loot_table::get_loot_predicate(name).cloned()
            })
        else {
            return false;
        };
        self.0.test(Condition::Dynamic(&condition))
    }

    /// Vanilla `LootItemFunction.apply` for an item modifier: one function, a list of them, or
    /// the id of a datapack item modifier. The result may be empty (`discard`).
    pub fn modify(&mut self, stack: ItemStack, modifier: &serde_json::Value) -> ItemStack {
        let mut count = i32::from(stack.item_count);
        let mut stack = stack;
        self.0.apply_modifier(&mut stack, &mut count, modifier);
        if count <= 0 || stack.item == &Item::AIR {
            return ItemStack::EMPTY.clone();
        }
        stack.item_count = count.min(i32::from(u8::MAX)) as u8;
        stack
    }
}

impl Generator<'_, '_> {
    /// Vanilla `LootItemFunction.apply` through a `Holder<LootItemFunction>`: each function's
    /// own `conditions` are tested, lists run in order and a string names a datapack item
    /// modifier. `count` is the loot count beside `stack`; a discarded stack ends at 0.
    pub(super) fn apply_modifier(
        &mut self,
        stack: &mut ItemStack,
        count: &mut i32,
        modifier: &serde_json::Value,
    ) {
        let resolved;
        let modifier = if let Some(id) = modifier.as_str() {
            let Some(found) = self
                .params
                .world
                .and_then(|world| world.server.upgrade())
                .and_then(|server| server.datapack_manager.get_item_modifier(id))
            else {
                tracing::warn!("Unknown item modifier {id}");
                return;
            };
            resolved = found;
            &resolved
        } else {
            modifier
        };
        let table = serde_json::json!({ "pools": [], "functions": modifier });
        let Some(table) = pumpkin_util::loot_table::parser::parse_loot_table_with_predicates(
            &table.to_string(),
            &|name| pumpkin_data::loot_table::get_loot_predicate(name).cloned(),
        ) else {
            return;
        };
        let mut output = Vec::new();
        self.emit(
            Stack {
                item: stack.item,
                count: *count,
                patch: std::mem::take(&mut stack.patch),
            },
            &[Functions::Dynamic(&table.functions)],
            &mut output,
        );
        if let Some(result) = output.pop() {
            stack.item = result.item;
            stack.patch = result.patch;
            *count = result.count;
        } else {
            *stack = ItemStack::EMPTY.clone();
            *count = 0;
        }
    }
}
