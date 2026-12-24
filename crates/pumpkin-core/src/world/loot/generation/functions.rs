//! The loot functions the evaluator reads from their JSON (`LootFunctionKind::Json`).

use std::borrow::Cow;

use pumpkin_data::{
    Enchantment,
    data_component::DataComponent,
    data_component_impl::{
        AdditionalTradeCostImpl, BlockStateImpl, CustomNameImpl, DyedColorImpl, EnchantableImpl,
        EnchantmentsImpl, InstrumentImpl, ItemNameImpl, OminousBottleAmplifierImpl,
        PotionContentsImpl, StoredEnchantmentsImpl, read_data,
    },
    item::Item,
    item_stack::ItemStack,
    tag::{RegistryKey, get_tag_values},
};
use pumpkin_util::{
    loot_table::{LootNumberProvider, parser::provider},
    random::RandomImpl,
    text::TextComponent,
};
use serde_json::Value;

use super::Generator;
use crate::world::loot::predicates::item_matches;
use pumpkin_command::component_predicate::json_to_nbt;

type Levels = Vec<(&'static Enchantment, i32)>;

fn kind(function: &Value) -> &str {
    function
        .get("type")
        .or_else(|| function.get("function"))
        .and_then(Value::as_str)
        .map_or("", |name| name.trim_start_matches("minecraft:"))
}

fn number(function: &Value, field: &str) -> Option<LootNumberProvider> {
    provider(function.get(field)?)
}

/// Vanilla `Mth.nextInt(random, min, max)`: no draw when `min >= max`.
fn next_int(rng: &mut impl RandomImpl, min: i32, max: i32) -> i32 {
    if min >= max {
        min
    } else {
        rng.next_bounded_i32(max - min + 1) + min
    }
}

/// A registry `HolderSet` in its JSON forms (`#tag`, one id, or a list), as names in order.
fn holder_names(value: &Value, registry: RegistryKey) -> Vec<&str> {
    match value {
        Value::String(name) => name.strip_prefix('#').map_or_else(
            || vec![name.as_str()],
            |tag| get_tag_values(registry, tag).unwrap_or_default().to_vec(),
        ),
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The enchantments `options` names, or the whole registry in its order when it is absent.
fn enchantment_options(options: Option<&Value>) -> Vec<&'static Enchantment> {
    options.map_or_else(
        || Enchantment::all().copied().collect(),
        |options| {
            holder_names(options, RegistryKey::Enchantment)
                .into_iter()
                .filter_map(Enchantment::from_name)
                .collect()
        },
    )
}

/// Vanilla `EnchantmentHelper.updateEnchantments`: an enchanted book keeps its enchantments in
/// `stored_enchantments`.
fn update_enchantments(stack: &mut ItemStack, update: impl FnOnce(&mut Levels)) {
    let stored = stack.item == &Item::ENCHANTED_BOOK;
    let mut enchantments = if stored {
        stack
            .get_data_component::<StoredEnchantmentsImpl>()
            .map(|component| component.enchantment.to_vec())
    } else {
        stack
            .get_data_component::<EnchantmentsImpl>()
            .map(|component| component.enchantment.to_vec())
    }
    .unwrap_or_default();
    update(&mut enchantments);
    let id = if stored {
        DataComponent::StoredEnchantments
    } else {
        DataComponent::Enchantments
    };
    if enchantments.is_empty() {
        // The prototype's own (empty) value: no patch entry.
        stack.patch.retain(|(patched, _)| *patched != id);
    } else if stored {
        stack.set_data_component(StoredEnchantmentsImpl {
            enchantment: Cow::Owned(enchantments),
        });
    } else {
        stack.set_data_component(EnchantmentsImpl {
            enchantment: Cow::Owned(enchantments),
        });
    }
}

/// Vanilla `ItemEnchantments.Mutable.upgrade`.
fn upgrade(enchantments: &mut Levels, enchantment: &'static Enchantment, level: i32) {
    if level <= 0 {
        return;
    }
    let level = level.min(255);
    if let Some((_, old)) = enchantments.iter_mut().find(|(e, _)| *e == enchantment) {
        *old = (*old).max(level);
    } else {
        enchantments.push((enchantment, level));
    }
}

/// Vanilla `ItemEnchantments.Mutable.set`.
fn set_level(enchantments: &mut Levels, enchantment: &'static Enchantment, level: i32) {
    if level <= 0 {
        enchantments.retain(|(e, _)| *e != enchantment);
    } else if let Some((_, old)) = enchantments.iter_mut().find(|(e, _)| *e == enchantment) {
        *old = level.min(255);
    } else {
        enchantments.push((enchantment, level.min(255)));
    }
}

/// Vanilla `WeightedRandom.getRandomItem`: no draw when the total weight is 0.
fn weighted(rng: &mut impl RandomImpl, list: &Levels) -> Option<(&'static Enchantment, i32)> {
    let total: i32 = list.iter().map(|(enchantment, _)| enchantment.weight).sum();
    if total <= 0 {
        return None;
    }
    let mut selected = rng.next_bounded_i32(total);
    for &(enchantment, level) in list {
        selected -= enchantment.weight;
        if selected < 0 {
            return Some((enchantment, level));
        }
    }
    None
}

/// Vanilla `EnchantmentHelper.selectEnchantment`.
pub(super) fn select_enchantment(
    rng: &mut impl RandomImpl,
    stack: &ItemStack,
    cost: i32,
    source: &[&'static Enchantment],
) -> Levels {
    let mut result = Vec::new();
    let Some(enchantable) = stack.get_data_component::<EnchantableImpl>() else {
        return result;
    };
    let value = enchantable.value;
    let mut cost =
        cost + 1 + rng.next_bounded_i32(value / 4 + 1) + rng.next_bounded_i32(value / 4 + 1);
    let spread = (rng.next_f32() + rng.next_f32() - 1.0) * 0.15;
    cost = (cost as f32 + cost as f32 * spread)
        .round()
        .clamp(1.0, i32::MAX as f32) as i32;
    // `getAvailableEnchantmentResults`: primary items, or any enchantment for a book.
    let is_book = stack.item == &Item::BOOK;
    let mut available: Levels = Vec::new();
    for &enchantment in source {
        if !(is_book || enchantment.is_primary_item(stack.item)) {
            continue;
        }
        for level in (1..=enchantment.max_level).rev() {
            if cost >= enchantment.min_cost.calculate(level)
                && cost <= enchantment.max_cost.calculate(level)
            {
                available.push((enchantment, level));
                break;
            }
        }
    }
    if available.is_empty() {
        return result;
    }
    result.extend(weighted(rng, &available));
    while rng.next_bounded_i32(50) <= cost {
        // `filterCompatibleEnchantments` with the last pick.
        if let Some(&(last, _)) = result.last() {
            available.retain(|(enchantment, _)| last.are_compatible(enchantment));
        }
        if available.is_empty() {
            break;
        }
        result.extend(weighted(rng, &available));
        cost /= 2;
    }
    result
}

impl Generator<'_, '_> {
    /// Runs one JSON function on `stack` (with its loot count in `count`). Its `conditions`
    /// were tested by the caller.
    pub(super) fn run_json(&mut self, stack: &mut ItemStack, count: &mut i32, function: &Value) {
        match kind(function) {
            "enchant_randomly" => self.enchant_randomly(stack, count, function),
            "enchant_with_levels" => self.enchant_with_levels(stack, count, function),
            "set_enchantments" => self.set_enchantments(stack, function),
            "set_damage" => self.set_damage(stack, function),
            "set_potion" => set_potion(stack, function),
            "set_ominous_bottle_amplifier" => {
                // Vanilla `SetOminousBottleAmplifierFunction.run`.
                if let Some(amplifier) = number(function, "amplifier") {
                    let amplifier = self.number_int(amplifier).clamp(0, 4);
                    stack.set_data_component(OminousBottleAmplifierImpl { amplifier });
                }
            }
            "set_instrument" => self.set_instrument(stack, function),
            "set_name" => self.set_name(stack, function),
            "set_components" => set_components(stack, function),
            "copy_state" => self.copy_state(stack, function),
            "copy_components" => self.copy_components(stack, function),
            "filtered" => self.filtered(stack, count, function),
            // Vanilla `DiscardItem.run`: `ItemStack.EMPTY`.
            "discard" => {
                *stack = ItemStack::EMPTY.clone();
                *count = 0;
            }
            "exploration_map" => self.exploration_map(stack, *count, function),
            "set_random_dyes" => self.set_random_dyes(stack, count, function),
            "set_random_potion" => self.set_random_potion(stack, function),
            other => {
                if !self.run_component_json(other, stack, *count, function) {
                    tracing::warn!("Unsupported loot function {other}");
                }
            }
        }
    }

    /// Vanilla `ExplorationMapFunction.run` (26.3): any non-empty stack (the dedicated treasure
    /// map items in vanilla tables) gets a map of the nearest `destination` structure
    /// (`ServerLevel.findNearestMapStructure`) with its target marker; with none in
    /// `search_radius` the stack stays as it is. `skip_existing_chunks` (default true) claims
    /// the structure at the origin and passes over starts another map already points at.
    fn exploration_map(&self, stack: &mut ItemStack, count: i32, function: &Value) {
        if count <= 0 {
            return;
        }
        let (Some(world), Some(origin)) = (self.params.world, self.params.position) else {
            return;
        };
        let destination = function
            .get("destination")
            .and_then(Value::as_str)
            .unwrap_or("#minecraft:on_treasure_maps");
        let decoration = function
            .get("decoration")
            .and_then(Value::as_str)
            .unwrap_or("minecraft:mansion");
        let zoom = function
            .get("zoom")
            .and_then(Value::as_i64)
            .map_or(2, |zoom| zoom.clamp(0, 4) as i8);
        let radius = function
            .get("search_radius")
            .and_then(Value::as_i64)
            .map_or(50, |radius| radius as i32);
        let skip_existing_chunks = function
            .get("skip_existing_chunks")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        crate::world::exploration_map::apply(
            world,
            stack,
            origin.to_block_pos(),
            destination,
            decoration,
            zoom,
            radius,
            skip_existing_chunks,
        );
    }

    /// Vanilla `EnchantRandomlyFunction.run` and `enchantItem`: a book becomes a single
    /// enchanted book.
    fn enchant_randomly(&mut self, stack: &mut ItemStack, count: &mut i32, function: &Value) {
        let is_book = stack.item == &Item::BOOK;
        let only_compatible = function
            .get("only_compatible")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let check_compatibility = !is_book && only_compatible;
        let candidates: Vec<_> = enchantment_options(function.get("options"))
            .into_iter()
            .filter(|candidate| !check_compatibility || candidate.can_enchant(stack.item))
            .collect();
        // `Util.getRandomSafe`.
        if candidates.is_empty() {
            tracing::warn!(
                "Couldn't find a compatible enchantment for {}",
                stack.item.registry_key
            );
            return;
        }
        let enchantment = candidates[self.rng.next_bounded_i32(candidates.len() as i32) as usize];
        let level = next_int(self.rng, 1, enchantment.max_level);
        if is_book {
            *stack = ItemStack::new(1, &Item::ENCHANTED_BOOK);
            *count = 1;
        }
        update_enchantments(stack, |enchantments| {
            upgrade(enchantments, enchantment, level);
        });
        if self.include_additional_cost(function) {
            let cost = 2 + self.rng.next_bounded_i32(5 + level * 10) + 3 * level;
            stack.set_data_component(AdditionalTradeCostImpl { cost });
        }
    }

    /// `include_additional_cost_component` with `ADDITIONAL_COST_COMPONENT_ALLOWED` present.
    fn include_additional_cost(&self, function: &Value) -> bool {
        self.params.additional_cost_allowed
            && function
                .get("include_additional_cost_component")
                .and_then(Value::as_bool)
                .unwrap_or(false)
    }

    /// Vanilla `EnchantWithLevelsFunction.run` and `EnchantmentHelper.enchantItem`: the whole
    /// registry when `options` is absent, and a book becomes a single enchanted book.
    fn enchant_with_levels(&mut self, stack: &mut ItemStack, count: &mut i32, function: &Value) {
        let Some(levels) = number(function, "levels") else {
            return;
        };
        let cost = self.number_int(levels);
        let source = enchantment_options(function.get("options"));
        let enchantments = if *count <= 0 || stack.is_empty() {
            Vec::new()
        } else {
            select_enchantment(self.rng, stack, cost, &source)
        };
        if stack.item == &Item::BOOK {
            *stack = ItemStack::new(1, &Item::ENCHANTED_BOOK);
            *count = 1;
        }
        update_enchantments(stack, |current| {
            for (enchantment, level) in enchantments {
                upgrade(current, enchantment, level);
            }
        });
        if self.include_additional_cost(function) && !stack.is_empty() && *count > 0 && cost > 0 {
            stack.set_data_component(AdditionalTradeCostImpl { cost });
        }
    }

    /// Vanilla `SetEnchantmentsFunction.run`: a book becomes an enchanted book, keeping its count
    /// and components (`transmuteCopy`).
    fn set_enchantments(&mut self, stack: &mut ItemStack, function: &Value) {
        if stack.item == &Item::BOOK {
            let mut book = ItemStack::new(1, &Item::ENCHANTED_BOOK);
            book.patch = std::mem::take(&mut stack.patch);
            *stack = book;
        }
        let add = function
            .get("add")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut levels = Vec::new();
        if let Some(enchantments) = function.get("enchantments").and_then(Value::as_object) {
            for (name, level) in enchantments {
                let (Some(enchantment), Some(level)) =
                    (Enchantment::from_name(name), provider(level))
                else {
                    continue;
                };
                levels.push((enchantment, self.number_int(level)));
            }
        }
        update_enchantments(stack, |current| {
            for (enchantment, level) in levels {
                let old = current
                    .iter()
                    .find(|(e, _)| *e == enchantment)
                    .map_or(0, |(_, level)| *level);
                let level = if add { old + level } else { level };
                set_level(current, enchantment, level.clamp(0, 255));
            }
        });
    }

    /// Vanilla `SetItemDamageFunction.run`.
    fn set_damage(&mut self, stack: &mut ItemStack, function: &Value) {
        let Some(damage) = number(function, "damage") else {
            return;
        };
        // `ItemStack.isDamageableItem`.
        let damageable = stack.is_damageable()
            && !stack.is_unbreakable()
            && stack.has_data_component(DataComponent::Damage);
        if !damageable {
            tracing::warn!(
                "Couldn't set damage of loot item {}",
                stack.item.registry_key
            );
            return;
        }
        let max_damage = stack.get_max_damage().unwrap_or(0);
        let add = function
            .get("add")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let base = if add {
            1.0 - stack.get_damage() as f32 / max_damage as f32
        } else {
            0.0
        };
        let pct = 1.0 - (self.number_float(damage) + base).clamp(0.0, 1.0);
        stack.set_damage((pct * max_damage as f32).floor() as i32);
    }

    /// Vanilla `SetInstrumentFunction.run`: `HolderSet.getRandomElement`.
    fn set_instrument(&mut self, stack: &mut ItemStack, function: &Value) {
        let options: Vec<&str> = function
            .get("options")
            .map(|options| holder_names(options, RegistryKey::Instrument))
            .unwrap_or_default();
        if options.is_empty() {
            return;
        }
        let name = options[self.rng.next_bounded_i32(options.len() as i32) as usize];
        let name = if name.contains(':') {
            name.to_owned()
        } else {
            format!("minecraft:{name}")
        };
        stack.set_data_component(InstrumentImpl {
            instrument: Cow::Owned(name),
        });
    }

    /// Vanilla `CopyBlockState.run`: the listed properties of the broken state.
    fn copy_state(&self, stack: &mut ItemStack, function: &Value) {
        let Some(state) = self.params.block_state else {
            return;
        };
        let names: Vec<&str> = function
            .get("properties")
            .and_then(Value::as_array)
            .map(|names| names.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let block = pumpkin_data::Block::from_state_id(state.id);
        let Some(properties) = block.properties(state.id) else {
            return;
        };
        let mut copied = stack
            .get_data_component::<BlockStateImpl>()
            .map_or_else(Vec::new, |component| component.properties.to_vec());
        let properties = properties.to_props();
        for name in names {
            let Some(property) = properties
                .iter()
                .find(|property| property.key_str() == name)
            else {
                continue;
            };
            let value = Cow::Borrowed(property.value_str());
            if let Some((_, old)) = copied.iter_mut().find(|(key, _)| key == name) {
                *old = value;
            } else {
                copied.push((Cow::Owned(name.to_owned()), value));
            }
        }
        stack.set_data_component(BlockStateImpl {
            properties: Cow::Owned(copied),
        });
    }

    /// Vanilla `FilteredFunction.run`: `on_pass` or `on_fail` by the item predicate.
    fn filtered(&mut self, stack: &mut ItemStack, count: &mut i32, function: &Value) {
        let filter = function.get("item_filter").unwrap_or(&Value::Null);
        let mut tested = stack.clone();
        tested.item_count = u8::try_from((*count).max(0)).unwrap_or(u8::MAX);
        let branch = if *count > 0 && item_matches(&tested, filter) {
            function.get("on_pass")
        } else {
            function.get("on_fail")
        };
        let Some(branch) = branch else {
            return;
        };
        // A `Holder<LootItemFunction>`: inline (one or a list, each with its own conditions)
        // or a datapack item modifier's id.
        self.apply_modifier(stack, count, branch);
    }
}

/// Vanilla `SetPotionFunction.run`: `PotionContents.withPotion`, keeping any custom color,
/// effects and name.
fn set_potion(stack: &mut ItemStack, function: &Value) {
    let Some(id) = function.get("id").and_then(Value::as_str) else {
        return;
    };
    let mut tag = pumpkin_nbt::compound::NbtCompound::new();
    tag.put_string("potion", id.to_owned());
    let Some(potion) = PotionContentsImpl::read_data(&pumpkin_nbt::tag::NbtTag::Compound(tag))
    else {
        return;
    };
    let contents = match stack.get_data_component::<PotionContentsImpl>() {
        Some(old) => PotionContentsImpl {
            potion_id: potion.potion_id,
            ..old.clone()
        },
        None => potion,
    };
    stack.set_data_component(contents);
}

/// Vanilla `SetComponentsFunction.run`: `ItemStack.applyComponentsAndValidate`, with `!id`
/// removing a component.
impl Generator<'_, '_> {
    /// Vanilla `SetNameFunction.createResolver`: `component` with its selectors and scores
    /// filled in for the function's `entity`, if it names one.
    pub(super) fn resolve_text(&self, function: &Value, component: TextComponent) -> TextComponent {
        function
            .get("entity")
            .and_then(Value::as_str)
            .and_then(|target| crate::world::loot::predicates::context_entity(self.params, target))
            .and_then(|entity| {
                crate::command::resolve_component::resolve_for_entity(
                    entity.get_entity(),
                    &component,
                )
            })
            .unwrap_or(component)
    }

    /// Vanilla `SetNameFunction.run`.
    fn set_name(&self, stack: &mut ItemStack, function: &Value) {
        let Some(name) = function
            .get("name")
            .and_then(|name| serde_json::from_value::<TextComponent>(name.clone()).ok())
        else {
            return;
        };
        let name = self.resolve_text(function, name);
        let is_item_name = function
            .get("target")
            .and_then(Value::as_str)
            .is_some_and(|target| target.trim_start_matches("minecraft:") == "item_name");
        if is_item_name {
            stack.set_data_component(ItemNameImpl::from(name));
        } else {
            stack.set_data_component(CustomNameImpl { name });
        }
    }

    /// A number provider read from JSON: a constant, `uniform`, `binomial` or `add` (vanilla
    /// `ContextIntProviders`, whose `add` sums its `inputs`).
    pub(super) fn json_number(&mut self, value: &Value) -> Option<f32> {
        if matches!(kind(value), "add" | "sum") {
            let mut total = 0.0;
            for input in value.get("inputs").and_then(Value::as_array)? {
                total += self.json_number(input)?;
            }
            return Some(total);
        }
        let provider = provider(value)?;
        Some(self.number_float(provider))
    }

    /// [`Self::json_number`] as vanilla `ContextIntProvider.getInt`.
    pub(super) fn json_int(&mut self, value: &Value) -> Option<i32> {
        if matches!(kind(value), "add" | "sum") {
            let mut total = 0i32;
            for input in value.get("inputs").and_then(Value::as_array)? {
                total = total.saturating_add(self.json_int(input)?);
            }
            return Some(total);
        }
        let provider = provider(value)?;
        Some(self.number_int(provider))
    }

    /// Vanilla `SetRandomDyesFunction.run`: `number_of_dyes` random dye colours mixed into the
    /// stack's colour (`DyedItemColor.applyDyes`).
    fn set_random_dyes(&mut self, stack: &mut ItemStack, count: &mut i32, function: &Value) {
        // `DyeColor.getTextureDiffuseColor`, in `DyeColor.VALUES` order.
        const COLORS: [i32; 16] = [
            0xF9FFFE, 0xF9801D, 0xC74EBD, 0x3AB3DA, 0xFED83D, 0x80C71F, 0xF38BAA, 0x474F52,
            0x9D9D97, 0x169C9C, 0x8932B8, 0x3C44AA, 0x835432, 0x5E7C16, 0xB02E26, 0x1D1D21,
        ];
        let Some(dyes) = function
            .get("number_of_dyes")
            .and_then(|value| self.json_int(value))
        else {
            return;
        };
        if dyes <= 0 {
            return;
        }
        let colors: Vec<i32> = (0..dyes)
            .map(|_| COLORS[self.rng.next_bounded_i32(COLORS.len() as i32) as usize])
            .collect();
        let mut totals = [0i32; 3];
        let mut brightness = 0i32;
        let mut dyed = 0i32;
        let existing = stack
            .get_data_component::<DyedColorImpl>()
            .map(|color| color.rgb);
        for color in existing.into_iter().chain(colors) {
            let rgb = [(color >> 16) & 255, (color >> 8) & 255, color & 255];
            brightness += rgb[0].max(rgb[1]).max(rgb[2]);
            for (total, value) in totals.iter_mut().zip(rgb) {
                *total += value;
            }
            dyed += 1;
        }
        let mut rgb = totals.map(|total| total / dyed);
        let average = brightness as f32 / dyed as f32;
        let max = rgb[0].max(rgb[1]).max(rgb[2]) as f32;
        for channel in &mut rgb {
            *channel = (*channel as f32 * average / max) as i32;
        }
        // `copyWithCount(1)`.
        *count = 1;
        stack.set_data_component(DyedColorImpl {
            rgb: (rgb[0] << 16) | (rgb[1] << 8) | rgb[2],
        });
    }

    /// Vanilla `SetRandomPotionFunction.run`: a random potion of `options` (or of the registry).
    fn set_random_potion(&mut self, stack: &mut ItemStack, function: &Value) {
        let potions: Vec<&'static pumpkin_data::potion::Potion> =
            function.get("options").map_or_else(
                || {
                    (0..=u8::MAX)
                        .map_while(pumpkin_data::potion::Potion::from_id)
                        .collect()
                },
                potion_options,
            );
        if potions.is_empty() {
            return;
        }
        let potion = potions[self.rng.next_bounded_i32(potions.len() as i32) as usize];
        let potion_id = Some(i32::from(potion.id));
        let contents = stack
            .get_data_component::<PotionContentsImpl>()
            .map_or_else(
                || PotionContentsImpl {
                    potion_id,
                    custom_color: None,
                    custom_effects: Vec::new(),
                    custom_name: None,
                },
                |old| PotionContentsImpl {
                    potion_id,
                    ..old.clone()
                },
            );
        stack.set_data_component(contents);
    }

    /// Vanilla `CopyComponentsFunction.run`: from `block_entity` the block entity's
    /// `collectComponents` filtered by `include` / `exclude`; from an entity or the `tool`, each
    /// included component type (all of them in registry order without `include`) the source
    /// has is set on the stack.
    fn copy_components(&self, stack: &mut ItemStack, function: &Value) {
        let Some(source) = function.get("source").and_then(Value::as_str) else {
            return;
        };
        let names = |field: &str| -> Option<Vec<DataComponent>> {
            function.get(field).and_then(Value::as_array).map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .filter_map(DataComponent::try_from_name)
                    .collect()
            })
        };
        let include = names("include");
        let exclude = names("exclude").unwrap_or_default();
        let source = source.trim_start_matches("minecraft:");
        if source != "block_entity" {
            // `DirectSource`: an entity's or the tool's `getTyped` for each type.
            let get: Box<
                dyn Fn(
                    DataComponent,
                )
                    -> Option<Box<dyn pumpkin_data::data_component_impl::DataComponentImpl>>,
            > = if source == "tool" {
                let Some(tool) = self.params.tool.as_ref() else {
                    return;
                };
                Box::new(move |id| {
                    tool.get_data_component_by_id(id)
                        .map(pumpkin_data::data_component_impl::DataComponentImpl::clone_dyn)
                })
            } else {
                let Some(entity) =
                    crate::world::loot::predicates::context_entity(self.params, source)
                else {
                    return;
                };
                Box::new(move |id| entity_component(entity, id))
            };
            let types: Vec<DataComponent> = include.unwrap_or_else(|| {
                (0..=u8::MAX)
                    .filter_map(DataComponent::try_from_id)
                    .collect()
            });
            for id in types {
                if exclude.contains(&id) {
                    continue;
                }
                if let Some(component) = get(id) {
                    if let Some((_, old)) =
                        stack.patch.iter_mut().find(|(patched, _)| *patched == id)
                    {
                        *old = Some(component);
                    } else {
                        stack.patch.push((id, Some(component)));
                    }
                }
            }
            return;
        }
        let Some(block_entity) = &self.params.block_entity else {
            return;
        };
        let mut collected = ItemStack::new(1, stack.item);
        if let Some(world) = self.params.world {
            world.collect_kept_components(&block_entity.get_position(), &mut collected);
        }
        block_entity.collect_item_components(&mut collected);
        for (id, component) in collected.patch {
            let Some(component) = component else {
                continue;
            };
            if include
                .as_ref()
                .is_some_and(|include| !include.contains(&id))
                || exclude.contains(&id)
            {
                continue;
            }
            if let Some((_, old)) = stack.patch.iter_mut().find(|(patched, _)| *patched == id) {
                *old = Some(component);
            } else {
                stack.patch.push((id, Some(component)));
            }
        }
    }
}

/// Vanilla `Entity.get(DataComponentType)`: the custom name, the custom data (always there,
/// possibly empty), then the entity's own components (variants and such).
pub(in crate::world::loot) fn entity_component(
    entity: &dyn crate::entity::EntityBase,
    id: DataComponent,
) -> Option<Box<dyn pumpkin_data::data_component_impl::DataComponentImpl>> {
    use pumpkin_data::data_component_impl::{CustomDataImpl, CustomNameImpl, DataComponentImpl};
    let base = entity.get_entity();
    match id {
        DataComponent::CustomName => base
            .custom_name
            .load()
            .as_ref()
            .as_ref()
            .map(|name| CustomNameImpl { name: name.clone() }.to_dyn()),
        DataComponent::CustomData => Some(
            CustomDataImpl {
                data: base
                    .custom_data
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone(),
            }
            .to_dyn(),
        ),
        other => entity.get_component(other),
    }
}

/// The potions of a `HolderSet<Potion>`: `#tag`, one id or a list of ids.
fn potion_options(options: &Value) -> Vec<&'static pumpkin_data::potion::Potion> {
    let names: Vec<&str> = match options {
        Value::String(name) => name.strip_prefix('#').map_or_else(
            || vec![name.as_str()],
            |tag| {
                get_tag_values(RegistryKey::Potion, tag)
                    .unwrap_or_default()
                    .to_vec()
            },
        ),
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    names
        .into_iter()
        .filter_map(|name| {
            pumpkin_data::potion::Potion::from_name(name.strip_prefix("minecraft:").unwrap_or(name))
        })
        .collect()
}

fn set_components(stack: &mut ItemStack, function: &Value) {
    let Some(components) = function.get("components").and_then(Value::as_object) else {
        return;
    };
    for (name, value) in components {
        let (removed, name) = name
            .strip_prefix('!')
            .map_or((false, name.as_str()), |name| (true, name));
        let Some(id) = DataComponent::try_from_name(name) else {
            tracing::warn!("Unknown component {name} in set_components");
            continue;
        };
        let component = if removed {
            None
        } else {
            let Some(component) = json_to_nbt(value).and_then(|value| read_data(id, &value)) else {
                tracing::warn!("Couldn't read component {name} in set_components");
                continue;
            };
            Some(component)
        };
        if let Some((_, old)) = stack.patch.iter_mut().find(|(patched, _)| *patched == id) {
            *old = component;
        } else {
            stack.patch.push((id, component));
        }
    }
}
