//! Item-component loot functions read from their JSON (vanilla 26.3
//! `net.minecraft.world.level.storage.loot.functions`): custom data, lore, names, tooltips,
//! custom model data, books, fireworks, banners, attributes, player heads and container loot.

use std::borrow::Cow;

use pumpkin_data::{
    data_component::DataComponent,
    data_component_impl::{
        AttributeModifiersImpl, BannerPatternsImpl, BundleContentsImpl, ChargedProjectilesImpl,
        ContainerImpl, ContainerLootImpl, CustomDataImpl, CustomModelDataImpl, CustomNameImpl,
        FireworkExplosionImpl, FireworksImpl, LoreImpl, ProfileImpl, TooltipDisplayImpl,
        WritableBookContentImpl, WrittenBookContentImpl,
    },
    item::Item,
    item_stack::ItemStack,
};
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::{random::RandomImpl, text::TextComponent};
use serde_json::Value;

use super::Generator;
use crate::command::{
    CommandSource,
    argument_types::{
        argument_type::ArgumentType,
        nbt_path::{NbtPath, NbtPathArgumentType},
    },
    string_reader::StringReader,
};
use crate::entity::EntityBase;
use pumpkin_command::component_predicate::json_to_nbt;

/// Vanilla `ContainerComponentManipulator.setContents`: `items` replace the `component`
/// (`container`, `bundle_contents` or `charged_projectiles`).
pub(in crate::world::loot) fn set_container_component(
    stack: &mut ItemStack,
    component: &str,
    items: Vec<ItemStack>,
) {
    match component.trim_start_matches("minecraft:") {
        "container" => {
            // `ItemContainerContents.fromItems`: slots in order, at most 256.
            let items = items
                .into_iter()
                .take(256)
                .enumerate()
                .filter(|(_, item)| !item.is_empty())
                .map(|(slot, item)| (slot as u8, item))
                .collect();
            stack.set_data_component(ContainerImpl { items });
        }
        "bundle_contents" => {
            let items = items.into_iter().filter(|item| !item.is_empty()).collect();
            stack.set_data_component(BundleContentsImpl {
                items,
                selected_item: -1,
            });
        }
        "charged_projectiles" => {
            let projectiles = items
                .iter()
                .filter(|item| !item.is_empty())
                .filter_map(ItemStack::to_nbt)
                .collect();
            stack.set_data_component(ChargedProjectilesImpl { projectiles });
        }
        other => tracing::warn!("Unknown container component {other}"),
    }
}

/// The items of a container `component` (`ContainerComponent.itemCopies`), with empty
/// container slots kept in place; `None` when the stack has no such component.
pub(in crate::world::loot) fn container_items(
    stack: &ItemStack,
    component: &str,
) -> Option<Vec<ItemStack>> {
    match component.trim_start_matches("minecraft:") {
        "container" => {
            let container = stack.get_data_component::<ContainerImpl>()?;
            let size = container
                .items
                .iter()
                .map(|(slot, _)| usize::from(*slot) + 1)
                .max()
                .unwrap_or(0);
            let mut items = vec![ItemStack::EMPTY.clone(); size];
            for (slot, item) in &container.items {
                items[usize::from(*slot)] = item.clone();
            }
            Some(items)
        }
        "bundle_contents" => Some(
            stack
                .get_data_component::<BundleContentsImpl>()?
                .items
                .clone(),
        ),
        "charged_projectiles" => Some(
            stack
                .get_data_component::<ChargedProjectilesImpl>()?
                .projectiles
                .iter()
                .filter_map(ItemStack::read_item_stack)
                .collect(),
        ),
        _ => None,
    }
}

/// Vanilla `ListOperation` (`mode`, `offset`, `size`) applied to `current` with
/// `values`; an out-of-bounds offset or an overflow past `max` keeps `current`.
fn list_operation<T: Clone>(op: &Value, current: &[T], values: Vec<T>, max: usize) -> Vec<T> {
    let mode = op
        .get("mode")
        .and_then(Value::as_str)
        .map_or("", |mode| mode.trim_start_matches("minecraft:"));
    let offset = op.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    match mode {
        "replace_all" => values,
        "replace_section" => {
            if offset > current.len() {
                tracing::error!("Cannot replace when offset is out of bounds");
                return current.to_vec();
            }
            let size = op
                .get("size")
                .and_then(Value::as_u64)
                .map_or(values.len(), |size| size as usize);
            let mut result = current[..offset].to_vec();
            result.extend(values);
            let end = offset + size;
            if end < current.len() {
                result.extend_from_slice(&current[end..]);
            }
            if result.len() > max {
                tracing::error!("Contents overflow in section replacement");
                return current.to_vec();
            }
            result
        }
        "insert" => {
            if offset > current.len() {
                tracing::error!("Cannot insert when offset is out of bounds");
                return current.to_vec();
            }
            if current.len() + values.len() > max {
                tracing::error!("Contents overflow in section insertion");
                return current.to_vec();
            }
            let mut result = current[..offset].to_vec();
            result.extend(values);
            result.extend_from_slice(&current[offset..]);
            result
        }
        "append" => {
            if current.len() + values.len() > max {
                tracing::error!("Contents overflow in section append");
                return current.to_vec();
            }
            let mut result = current.to_vec();
            result.extend(values);
            result
        }
        _ => current.to_vec(),
    }
}

/// A `FireworkExplosion` from its JSON codec form (colour lists as plain int lists).
fn firework_explosion(value: &Value) -> Option<FireworkExplosionImpl> {
    let NbtTag::Compound(mut compound) = json_to_nbt(value)? else {
        return None;
    };
    for key in ["colors", "fade_colors"] {
        if let Some(NbtTag::List(list)) = compound.get(key) {
            let ints = list.iter().filter_map(NbtTag::extract_int).collect();
            compound.put(key, NbtTag::IntArray(ints));
        }
    }
    FireworkExplosionImpl::read_data(&NbtTag::Compound(compound))
}

fn text(value: &Value) -> Option<TextComponent> {
    serde_json::from_value::<TextComponent>(value.clone()).ok()
}

const fn uuid_ints(uuid: uuid::Uuid) -> [i32; 4] {
    let (most, least) = uuid.as_u64_pair();
    [
        (most >> 32) as i32,
        most as i32,
        (least >> 32) as i32,
        least as i32,
    ]
}

fn parse_path(path: &str) -> Option<NbtPath> {
    <NbtPathArgumentType as ArgumentType<CommandSource>>::parse(
        &NbtPathArgumentType,
        &mut StringReader::new(path),
    )
    .ok()
}

impl Generator<'_, '_> {
    /// Runs one of this module's functions; `false` when `name` is not one of them.
    pub(super) fn run_component_json(
        &mut self,
        name: &str,
        stack: &mut ItemStack,
        count: i32,
        function: &Value,
    ) -> bool {
        match name {
            "set_contents" if count > 0 => self.set_contents(stack, function),
            "modify_contents" if count > 0 => self.modify_contents(stack, function),
            "set_contents" | "modify_contents" => {}
            "set_custom_data" => set_custom_data(stack, function),
            "copy_custom_data" => self.copy_custom_data(stack, function),
            "set_lore" => {
                let lines = lore_lines(function)
                    .into_iter()
                    .map(|line| self.resolve_text(function, line))
                    .collect();
                set_lore(stack, function, lines);
            }
            "copy_name" => self.copy_name(stack, function),
            "toggle_tooltips" => toggle_tooltips(stack, function),
            "set_custom_model_data" => self.set_custom_model_data(stack, function),
            "set_item" => {
                // Vanilla `SetItemFunction.run`: `ItemStack.transmuteCopy`, keeping count and patch.
                if let Some(item) = function
                    .get("item")
                    .and_then(Value::as_str)
                    .and_then(|item| Item::from_registry_key(item.trim_start_matches("minecraft:")))
                {
                    stack.item = item;
                }
            }
            "set_book_cover" => set_book_cover(stack, function),
            "set_written_book_pages" => set_written_book_pages(stack, function),
            "set_writable_book_pages" => set_writable_book_pages(stack, function),
            "set_firework_explosion" => set_firework_explosion(stack, function),
            "set_fireworks" => set_fireworks(stack, function),
            "set_banner_pattern" => set_banner_pattern(stack, function),
            "set_attributes" => self.set_attributes(stack, function),
            "fill_player_head" => self.fill_player_head(stack, function),
            "set_loot_table" => {
                // Vanilla `SetContainerLootTable.run` (26.3: no block entity type check).
                if let Some(table) = function.get("loot_table_id").and_then(Value::as_str) {
                    let seed = function.get("seed").and_then(Value::as_i64).unwrap_or(0);
                    stack.set_data_component(ContainerLootImpl {
                        loot_table: table.to_owned(),
                        seed,
                    });
                }
            }
            _ => return false,
        }
        true
    }

    /// Generated stacks as item stacks, split at their max stack size
    /// (`LootTable.createStackSplitter`).
    fn split_stacks(stacks: Vec<super::Stack>) -> Vec<ItemStack> {
        let mut result = Vec::new();
        for stack in stacks {
            let max_count = i32::from(ItemStack::new(1, stack.item).get_max_stack_size());
            let mut count = stack.count;
            while count > 0 {
                let split = count.min(max_count);
                let mut item_stack = ItemStack::new(split as u8, stack.item);
                item_stack.patch = stack
                    .patch
                    .iter()
                    .map(|(component, value)| {
                        (*component, value.as_ref().map(|value| value.clone_dyn()))
                    })
                    .collect();
                result.push(item_stack);
                count -= split;
            }
        }
        result
    }

    /// Vanilla `SetContainerContents.run`: every entry is expanded and every generator it yields
    /// creates its items (no weighted pick, unlike a pool); they replace the component.
    fn set_contents(&mut self, stack: &mut ItemStack, function: &Value) {
        let Some(component) = function.get("component").and_then(Value::as_str) else {
            return;
        };
        let entries = function
            .get("entries")
            .cloned()
            .unwrap_or(Value::Array(Vec::new()));
        let wrapper = serde_json::json!({ "pools": [{ "rolls": 1, "entries": entries }] });
        let Some(table) = pumpkin_util::loot_table::parser::parse_loot_table_with_predicates(
            &wrapper.to_string(),
            &|name| pumpkin_data::loot_table::get_loot_predicate(name).cloned(),
        ) else {
            return;
        };
        let mut output = Vec::new();
        if let Some(pool) = table.pools.first() {
            for entry in &pool.entries {
                let mut candidates = Vec::new();
                self.expand(
                    super::Entry::Dynamic(entry),
                    &mut Vec::new(),
                    &mut candidates,
                );
                for candidate in &candidates {
                    let mut functions = super::chain(candidate.entry.functions(), &[]);
                    functions.extend(candidate.parents.iter().rev().copied());
                    self.create(candidate, &functions, &mut output);
                }
            }
        }
        set_container_component(stack, component, Self::split_stacks(output));
    }

    /// Vanilla `ModifyContainerContents.run`: `modifier` runs on every non-empty item of the
    /// component, each then limited to its max stack size; a string modifier is a datapack item
    /// modifier id.
    fn modify_contents(&mut self, stack: &mut ItemStack, function: &Value) {
        let (Some(component), Some(modifier)) = (
            function.get("component").and_then(Value::as_str),
            function.get("modifier"),
        ) else {
            return;
        };
        let Some(items) = container_items(stack, component) else {
            return;
        };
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
        let wrapper = serde_json::json!({ "pools": [], "functions": modifier });
        let Some(table) = pumpkin_util::loot_table::parser::parse_loot_table_with_predicates(
            &wrapper.to_string(),
            &|name| pumpkin_data::loot_table::get_loot_predicate(name).cloned(),
        ) else {
            return;
        };
        let functions = [super::Functions::Dynamic(&table.functions)];
        let items = items
            .into_iter()
            .map(|item| {
                if item.is_empty() {
                    return item;
                }
                let mut output = Vec::new();
                self.emit(
                    super::Stack {
                        item: item.item,
                        count: i32::from(item.item_count),
                        patch: item.patch,
                    },
                    &functions,
                    &mut output,
                );
                output.pop().map_or_else(
                    || ItemStack::EMPTY.clone(),
                    |stack| {
                        let max = i32::from(ItemStack::new(1, stack.item).get_max_stack_size());
                        let mut item = ItemStack::new(stack.count.clamp(0, max) as u8, stack.item);
                        item.patch = stack.patch;
                        item
                    },
                )
            })
            .collect();
        set_container_component(stack, component, items);
    }

    fn entity_target(&self, name: &str) -> Option<&dyn EntityBase> {
        crate::world::loot::predicates::context_entity(self.params, name)
    }

    /// Vanilla `CopyNameFunction.run`: a `Nameable` source's custom name (none removes it).
    fn copy_name(&self, stack: &mut ItemStack, function: &Value) {
        let Some(source) = function.get("source").and_then(Value::as_str) else {
            return;
        };
        let name = if source.trim_start_matches("minecraft:") == "block_entity" {
            // Vanilla `Nameable` block entities: `BaseContainerBlockEntity`, banners,
            // beacons and enchanting tables. Others leave the stack alone.
            let Some(block_entity) = self.params.block_entity.as_ref() else {
                return;
            };
            let id = block_entity.resource_location();
            if !matches!(
                id.trim_start_matches("minecraft:"),
                "chest"
                    | "trapped_chest"
                    | "furnace"
                    | "blast_furnace"
                    | "smoker"
                    | "hopper"
                    | "dispenser"
                    | "dropper"
                    | "barrel"
                    | "shulker_box"
                    | "brewing_stand"
                    | "crafter"
                    | "banner"
                    | "beacon"
                    | "enchanting_table"
            ) {
                return;
            }
            block_entity.get_custom_name()
        } else {
            let Some(entity) = self.entity_target(source) else {
                return;
            };
            (**entity.get_entity().custom_name.load()).clone()
        };
        match name {
            Some(name) => stack.set_data_component(CustomNameImpl { name }),
            None => stack.remove_data_component(DataComponent::CustomName),
        }
    }

    /// Vanilla `NbtProvider.get`: entity data (`NbtPredicate.getEntityTagForPredicate`),
    /// block entity data, or a command storage.
    fn nbt_source(&self, source: &Value) -> Option<NbtTag> {
        let (kind, target) = match source {
            Value::String(target) => ("context", target.as_str()),
            Value::Object(_) => {
                let kind = source
                    .get("type")
                    .and_then(Value::as_str)?
                    .trim_start_matches("minecraft:");
                let target = match kind {
                    "storage" => source.get("source").and_then(Value::as_str)?,
                    _ => source.get("target").and_then(Value::as_str)?,
                };
                (kind, target)
            }
            _ => return None,
        };
        if kind == "storage" {
            let id = if target.contains(':') {
                target.to_owned()
            } else {
                format!("minecraft:{target}")
            };
            let server = self.params.world?.server.upgrade()?;
            let data = server
                .command_storage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&id)
                .cloned()
                .unwrap_or_default();
            return Some(NbtTag::Compound(data));
        }
        let mut nbt = NbtCompound::new();
        if target.trim_start_matches("minecraft:") == "block_entity" {
            // `saveWithFullMetadata`
            let block_entity = self.params.block_entity.as_ref()?;
            if let Some(world) = self.params.world {
                nbt = world.full_block_entity_nbt(block_entity.as_ref());
            } else {
                block_entity.write_internal(&mut nbt);
            }
        } else {
            let entity = self.entity_target(target)?;
            entity.write_nbt(&mut nbt);
            if let Some(player) = entity.get_player() {
                let selected = player.inventory().held_item();
                if !selected.is_empty()
                    && let Some(item) = selected.to_nbt()
                {
                    nbt.put("SelectedItem", NbtTag::Compound(item));
                }
            }
        }
        Some(NbtTag::Compound(nbt))
    }

    /// Vanilla `CopyCustomDataFunction.run`: each operation copies tags from the source to the
    /// stack's custom data, which is written only when an operation touched it.
    fn copy_custom_data(&self, stack: &mut ItemStack, function: &Value) {
        let Some(source) = function
            .get("source")
            .and_then(|source| self.nbt_source(source))
        else {
            return;
        };
        let mut target: Option<NbtTag> = None;
        for op in function
            .get("ops")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (Some(source_path), Some(target_path)) = (
                op.get("source")
                    .and_then(Value::as_str)
                    .and_then(parse_path),
                op.get("target")
                    .and_then(Value::as_str)
                    .and_then(parse_path),
            ) else {
                continue;
            };
            let Ok(tags) = source_path.get(&source) else {
                continue;
            };
            if tags.is_empty() {
                continue;
            }
            let target = target.get_or_insert_with(|| {
                NbtTag::Compound(stack.custom_data_compound().cloned().unwrap_or_default())
            });
            match op
                .get("op")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim_start_matches("minecraft:")
            {
                "replace" => {
                    if let Some(last) = tags.last() {
                        let _ = target_path.set(target, last.clone());
                    }
                }
                "append" => {
                    let _ = target_path.insert(-1, target, &tags);
                }
                "merge" => {
                    // `getOrCreate(target, CompoundTag::new)`, then every compound source merged
                    // into every compound found there.
                    let existing = target_path.get(target).unwrap_or_default();
                    let existing = if existing.is_empty() {
                        vec![NbtTag::Compound(NbtCompound::new())]
                    } else {
                        existing
                    };
                    for found in existing {
                        let NbtTag::Compound(mut merged) = found else {
                            continue;
                        };
                        for tag in &tags {
                            if let NbtTag::Compound(tag) = tag {
                                merged.merge(tag);
                            }
                        }
                        let _ = target_path.set(target, NbtTag::Compound(merged));
                    }
                }
                _ => {}
            }
        }
        if let Some(NbtTag::Compound(data)) = target {
            set_custom_data_tag(stack, data);
        }
    }

    /// Vanilla `SetCustomModelDataFunction.run`: each present list operation applied to the
    /// stack's custom model data (values resolved from their providers).
    fn set_custom_model_data(&mut self, stack: &mut ItemStack, function: &Value) {
        let current = stack
            .get_data_component::<CustomModelDataImpl>()
            .cloned()
            .unwrap_or(CustomModelDataImpl {
                floats: Vec::new(),
                flags: Vec::new(),
                strings: Vec::new(),
                colors: Vec::new(),
            });
        let values = |field: &str| -> Option<(&Value, &Vec<Value>)> {
            let op = function.get(field)?;
            Some((op, op.get("values")?.as_array()?))
        };
        let floats = match values("floats") {
            Some((op, list)) => {
                let resolved = list
                    .iter()
                    .filter_map(|value| self.json_number(value))
                    .collect();
                list_operation(op, &current.floats, resolved, usize::MAX)
            }
            None => current.floats.clone(),
        };
        let flags = match values("flags") {
            Some((op, list)) => {
                let resolved = list.iter().filter_map(Value::as_bool).collect();
                list_operation(op, &current.flags, resolved, usize::MAX)
            }
            None => current.flags.clone(),
        };
        let strings = match values("strings") {
            Some((op, list)) => {
                let resolved = list
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_owned))
                    .collect();
                list_operation(op, &current.strings, resolved, usize::MAX)
            }
            None => current.strings.clone(),
        };
        let colors = match values("colors") {
            Some((op, list)) => {
                let resolved = list
                    .iter()
                    .filter_map(|value| match value {
                        // `ExtraCodecs.RGB_COLOR_CODEC`'s vector form.
                        Value::Array(rgb) if rgb.len() == 3 => {
                            let channel = |index: usize| {
                                ((rgb[index].as_f64().unwrap_or(0.0) as f32 * 255.0).floor() as i32)
                                    & 0xFF
                            };
                            Some((0xFF << 24) | (channel(0) << 16) | (channel(1) << 8) | channel(2))
                        }
                        _ => self.json_int(value),
                    })
                    .collect();
                list_operation(op, &current.colors, resolved, usize::MAX)
            }
            None => current.colors,
        };
        stack.set_data_component(CustomModelDataImpl {
            floats,
            flags,
            strings,
            colors,
        });
    }

    /// Vanilla `SetAttributesFunction.run`: each modifier picks one of its slots at random and
    /// replaces any entry with the same attribute and id (`withModifierAdded`); `replace`
    /// (default true) starts from no modifiers instead of the stack's.
    fn set_attributes(&mut self, stack: &mut ItemStack, function: &Value) {
        let replace = function
            .get("replace")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let mut modifiers = if replace {
            Vec::new()
        } else {
            stack
                .get_data_component::<AttributeModifiersImpl>()
                .map(|component| component.attribute_modifiers.to_vec())
                .unwrap_or_default()
        };
        for modifier in function
            .get("modifiers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let slots: Vec<&str> = match modifier.get("slot") {
                Some(Value::String(slot)) => vec![slot.as_str()],
                Some(Value::Array(slots)) => slots.iter().filter_map(Value::as_str).collect(),
                _ => continue,
            };
            if slots.is_empty() {
                continue;
            }
            // `Util.getRandom`.
            let slot = slots[self.rng.next_bounded_i32(slots.len() as i32) as usize];
            let Some(amount) = modifier
                .get("amount")
                .and_then(|amount| self.json_number(amount))
            else {
                continue;
            };
            let (Some(attribute), Some(id), Some(operation)) = (
                modifier.get("attribute").and_then(Value::as_str),
                modifier.get("id").and_then(Value::as_str),
                modifier.get("operation").and_then(Value::as_str),
            ) else {
                continue;
            };
            let mut entry = NbtCompound::new();
            entry.put_string("type", attribute.to_owned());
            entry.put_string("id", id.to_owned());
            entry.put("amount", NbtTag::Double(f64::from(amount)));
            entry.put_string("operation", operation.to_owned());
            entry.put_string("slot", slot.to_owned());
            let Some(parsed) =
                AttributeModifiersImpl::read_data(&NbtTag::List(vec![NbtTag::Compound(entry)]))
                    .and_then(|parsed| parsed.attribute_modifiers.first().cloned())
            else {
                continue;
            };
            modifiers
                .retain(|existing| !(existing.r#type == parsed.r#type && existing.id == parsed.id));
            modifiers.push(parsed);
        }
        stack.set_data_component(AttributeModifiersImpl {
            attribute_modifiers: Cow::Owned(modifiers),
        });
    }

    /// Vanilla `FillPlayerHead.run`: a player head takes the target player's resolved profile.
    fn fill_player_head(&self, stack: &mut ItemStack, function: &Value) {
        if stack.item != &Item::PLAYER_HEAD {
            return;
        }
        let Some(player) = function
            .get("entity")
            .and_then(Value::as_str)
            .and_then(|target| self.entity_target(target))
            .and_then(|entity| entity.get_player())
        else {
            return;
        };
        let profile = &player.gameprofile;
        let mut compound = NbtCompound::new();
        compound.put("id", NbtTag::IntArray(uuid_ints(profile.id).to_vec()));
        compound.put_string("name", profile.name.clone());
        let properties: Vec<NbtTag> = profile
            .properties
            .load()
            .iter()
            .map(|property| {
                let mut entry = NbtCompound::new();
                entry.put_string("name", property.name.to_string());
                entry.put_string("value", property.value.to_string());
                if let Some(signature) = &property.signature {
                    entry.put_string("signature", signature.to_string());
                }
                NbtTag::Compound(entry)
            })
            .collect();
        if !properties.is_empty() {
            compound.put_list("properties", properties);
        }
        if let Some(profile) = ProfileImpl::read_data(&NbtTag::Compound(compound)) {
            stack.set_data_component(profile);
        }
    }
}

/// Vanilla `CustomData.set`: an empty tag removes the component.
fn set_custom_data_tag(stack: &mut ItemStack, data: NbtCompound) {
    if data.is_empty() {
        stack.remove_data_component(DataComponent::CustomData);
    } else {
        stack.set_data_component(CustomDataImpl { data });
    }
}

/// Vanilla `SetCustomDataFunction.run`: `tag` (SNBT or a compound) merged into the custom data.
fn set_custom_data(stack: &mut ItemStack, function: &Value) {
    let tag = match function.get("tag") {
        Some(Value::String(snbt)) => {
            crate::command::snbt::SnbtParser::parse_for_commands(&mut StringReader::new(snbt)).ok()
        }
        Some(value) => json_to_nbt(value),
        None => None,
    };
    let Some(NbtTag::Compound(tag)) = tag else {
        return;
    };
    let mut data = stack.custom_data_compound().cloned().unwrap_or_default();
    data.merge(&tag);
    set_custom_data_tag(stack, data);
}

fn lore_lines(function: &Value) -> Vec<TextComponent> {
    function
        .get("lore")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(text)
        .collect()
}

/// Vanilla `SetLoreFunction.run`: the lore list operation, at most 256 lines.
fn set_lore(stack: &mut ItemStack, function: &Value, lines: Vec<TextComponent>) {
    let current = stack
        .get_data_component::<LoreImpl>()
        .map(|lore| lore.lines.clone())
        .unwrap_or_default();
    let lines = list_operation(function, &current, lines, 256);
    stack.set_data_component(LoreImpl { lines });
}

/// Vanilla `ToggleTooltips.run`: `TooltipDisplay.withHidden(component, !shown)` per toggle.
fn toggle_tooltips(stack: &mut ItemStack, function: &Value) {
    let Some(toggles) = function.get("toggles").and_then(Value::as_object) else {
        return;
    };
    let current = stack
        .get_data_component::<TooltipDisplayImpl>()
        .cloned()
        .unwrap_or_default();
    let mut hidden = current.hidden_components.to_vec();
    for (name, shown) in toggles {
        let (Some(component), Some(shown)) = (DataComponent::try_from_name(name), shown.as_bool())
        else {
            continue;
        };
        if shown {
            hidden.retain(|existing| *existing != component);
        } else if !hidden.contains(&component) {
            hidden.push(component);
        }
    }
    stack.set_data_component(TooltipDisplayImpl {
        split_lines: current.split_lines,
        hide_tooltip: current.hide_tooltip,
        hidden_components: Cow::Owned(hidden),
    });
}

fn written_book(stack: &ItemStack) -> WrittenBookContentImpl {
    stack
        .get_data_component::<WrittenBookContentImpl>()
        .cloned()
        .unwrap_or(WrittenBookContentImpl {
            title: String::new().into(),
            author: String::new(),
            generation: 0,
            pages: Vec::new(),
            resolved: false,
        })
}

/// Vanilla `SetBookCoverFunction.run`: title, author and generation, each kept when absent.
fn set_book_cover(stack: &mut ItemStack, function: &Value) {
    let mut book = written_book(stack);
    if let Some(title) = function.get("title").and_then(json_to_nbt) {
        let mut compound = NbtCompound::new();
        compound.put("title", title);
        if let Some(parsed) = WrittenBookContentImpl::read_data(&NbtTag::Compound(compound)) {
            book.title = parsed.title;
        }
    }
    if let Some(author) = function.get("author").and_then(Value::as_str) {
        author.clone_into(&mut book.author);
    }
    if let Some(generation) = function.get("generation").and_then(Value::as_i64) {
        book.generation = generation.clamp(0, 3) as i32;
    }
    stack.set_data_component(book);
}

/// The `pages` of a function, parsed as `Filterable` pages of a book component.
fn pages_nbt(function: &Value) -> NbtTag {
    let pages = function
        .get("pages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(json_to_nbt)
        .collect();
    let mut compound = NbtCompound::new();
    compound.put("pages", NbtTag::List(pages));
    NbtTag::Compound(compound)
}

/// Vanilla `SetWrittenBookPagesFunction.run`: `withReplacedPages` (unresolved again).
fn set_written_book_pages(stack: &mut ItemStack, function: &Value) {
    let Some(pages) = WrittenBookContentImpl::read_data(&pages_nbt(function)) else {
        return;
    };
    let mut book = written_book(stack);
    book.pages = list_operation(function, &book.pages, pages.pages, usize::MAX);
    book.resolved = false;
    stack.set_data_component(book);
}

/// Vanilla `SetWritableBookPagesFunction.run`: at most 100 pages.
fn set_writable_book_pages(stack: &mut ItemStack, function: &Value) {
    let Some(pages) = WritableBookContentImpl::read_data(&pages_nbt(function)) else {
        return;
    };
    let current = stack
        .get_data_component::<WritableBookContentImpl>()
        .map(|book| book.pages.clone())
        .unwrap_or_default();
    let pages = list_operation(function, &current, pages.pages, 100);
    stack.set_data_component(WritableBookContentImpl { pages });
}

/// Vanilla `SetFireworkExplosionFunction.run`: each present field replaces the stack's (default
/// a small ball without colours).
fn set_firework_explosion(stack: &mut ItemStack, function: &Value) {
    let mut explosion = stack
        .get_data_component::<FireworkExplosionImpl>()
        .cloned()
        .unwrap_or_else(|| {
            FireworkExplosionImpl::new(
                pumpkin_data::data_component_impl::FireworkExplosionShape::SmallBall,
                Vec::new(),
                Vec::new(),
                false,
                false,
            )
        });
    if let Some(shape) = function
        .get("shape")
        .and_then(Value::as_str)
        .and_then(pumpkin_data::data_component_impl::FireworkExplosionShape::from_name)
    {
        explosion.shape = shape;
    }
    let ints = |field: &str| -> Option<Vec<i32>> {
        function.get(field).and_then(Value::as_array).map(|list| {
            list.iter()
                .filter_map(Value::as_i64)
                .map(|value| value as i32)
                .collect()
        })
    };
    if let Some(colors) = ints("colors") {
        explosion.colors = colors;
    }
    if let Some(colors) = ints("fade_colors") {
        explosion.fade_colors = colors;
    }
    if let Some(trail) = function.get("trail").and_then(Value::as_bool) {
        explosion.has_trail = trail;
    }
    if let Some(twinkle) = function.get("twinkle").and_then(Value::as_bool) {
        explosion.has_twinkle = twinkle;
    }
    stack.set_data_component(explosion);
}

/// Vanilla `SetFireworksFunction.run`: flight duration and the explosions list operation.
fn set_fireworks(stack: &mut ItemStack, function: &Value) {
    let current = stack
        .get_data_component::<FireworksImpl>()
        .cloned()
        .unwrap_or_else(|| FireworksImpl::new(0, Vec::new()));
    let flight_duration = function
        .get("flight_duration")
        .and_then(Value::as_i64)
        .map_or(current.flight_duration, |duration| duration as i32);
    let explosions = match function.get("explosions") {
        Some(op) => {
            let values = op
                .get("values")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(firework_explosion)
                .collect();
            list_operation(op, &current.explosions, values, usize::MAX)
        }
        None => current.explosions,
    };
    stack.set_data_component(FireworksImpl::new(flight_duration, explosions));
}

/// Vanilla `SetBannerPatternFunction.run`: `patterns` appended to or replacing the stack's.
fn set_banner_pattern(stack: &mut ItemStack, function: &Value) {
    let Some(patterns) = function
        .get("patterns")
        .and_then(json_to_nbt)
        .and_then(|patterns| BannerPatternsImpl::read_data(&patterns))
    else {
        return;
    };
    let append = function
        .get("append")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let layers = if append {
        let mut layers = stack
            .get_data_component::<BannerPatternsImpl>()
            .map(|current| current.layers.clone())
            .unwrap_or_default();
        layers.extend(patterns.layers);
        layers
    } else {
        patterns.layers
    };
    stack.set_data_component(BannerPatternsImpl { layers });
}
