//! The tags clients get: those of the loaded datapacks with network ids for their entries.

use std::collections::{BTreeMap, HashMap, HashSet};

use pumpkin_data::{
    Block, dynamic_registry, effect::StatusEffect, entity::EntityType, fluid::Fluid,
    game_event::GameEvent, item::Item, poi_type::PoiType, potion::Potion, tag::RegistryKey,
};
use pumpkin_protocol::java::client::config::RegistryTags;
use pumpkin_util::version::JavaMinecraftVersion;

use super::{DatapackManager, tag_loader::DynamicTagEntry};

impl DatapackManager {
    /// Vanilla `TagNetworkSerialization.serializeTagsToNetwork`: the tags of every registry
    /// clients know. Tags no loaded pack has keep their built-in entries.
    #[must_use]
    pub fn network_tags(&self) -> Vec<RegistryTags> {
        let mut registries: BTreeMap<String, BTreeMap<String, Vec<i32>>> = BTreeMap::new();
        for &key in RegistryKey::NETWORK_KEYS {
            let Some(tags) =
                pumpkin_data::tag::get_registry_key_tags(JavaMinecraftVersion::V_26_4, key)
            else {
                continue;
            };
            let registry = registries
                .entry(key.identifier_string().to_string())
                .or_default();
            for (name, (_, ids)) in tags.entries() {
                registry.insert(
                    (*name).to_string(),
                    ids.iter().map(|id| i32::from(*id)).collect(),
                );
            }
        }

        let loaded = self
            .tags
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (category, tags) in loaded.iter() {
            if !is_network_registry(category) {
                continue;
            }
            let registry = registries.entry(category.clone()).or_default();
            for name in tags.keys() {
                let mut ids = Vec::new();
                resolve(category, tags, name, &mut HashSet::new(), &mut ids);
                registry.insert(name.clone(), ids);
            }
        }

        registries
            .into_iter()
            .filter(|(_, tags)| !tags.is_empty())
            .map(|(registry, tags)| RegistryTags {
                registry: format!("minecraft:{registry}"),
                tags: tags.into_iter().collect(),
            })
            .collect()
    }
}

/// Whether clients have the registry: a static one, or one synced when they join.
fn is_network_registry(category: &str) -> bool {
    matches!(
        category,
        "block"
            | "item"
            | "fluid"
            | "entity_type"
            | "game_event"
            | "potion"
            | "point_of_interest_type"
            | "mob_effect"
    ) || dynamic_registry::entry_name(category, 0).is_some()
}

/// Adds the ids of the tag's entries, each once, with those of the tags it names.
fn resolve(
    category: &str,
    tags: &HashMap<String, DynamicTagEntry>,
    name: &str,
    visited: &mut HashSet<String>,
    ids: &mut Vec<i32>,
) {
    if !visited.insert(name.to_string()) {
        return;
    }
    let Some(tag) = tags.get(name) else {
        return;
    };
    for value in &tag.values {
        if let Some(nested) = value.strip_prefix('#') {
            let nested = dynamic_registry::full_name(nested);
            resolve(category, tags, &nested, visited, ids);
        } else if let Some(id) = network_id(category, value)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
}

/// The id clients know the entry by. Custom blocks have none: clients see a vanilla block.
fn network_id(category: &str, name: &str) -> Option<i32> {
    let path = name.strip_prefix("minecraft:").unwrap_or(name);
    match category {
        "block" => Block::from_vanilla_name(name).map(|block| i32::from(block.id.as_u16())),
        "item" => Item::from_registry_key(path).map(|item| i32::from(item.id)),
        "fluid" => Fluid::from_registry_key(path).map(|fluid| i32::from(fluid.id)),
        "entity_type" => EntityType::from_name(path).map(|entity| i32::from(entity.id)),
        "game_event" => GameEvent::from_name(path).map(|event| event as i32),
        "potion" => Potion::from_name(path).map(|potion| i32::from(potion.id)),
        "point_of_interest_type" => PoiType::from_name(path).map(|poi| i32::from(poi.id())),
        "mob_effect" => StatusEffect::from_name(path).map(|effect| i32::from(effect.id)),
        _ => dynamic_registry::raw_id(category, name).and_then(|id| i32::try_from(id).ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(values: &[&str]) -> DynamicTagEntry {
        DynamicTagEntry {
            id: String::new(),
            values: values.iter().map(|value| (*value).to_string()).collect(),
        }
    }

    #[test]
    fn nested_tags_resolve_once_and_unknown_entries_are_left_out() {
        let tags = HashMap::from([
            (
                "test:outer".to_string(),
                tag(&["minecraft:stone", "#test:inner", "test:missing"]),
            ),
            (
                "test:inner".to_string(),
                tag(&["minecraft:stone", "minecraft:dirt", "#test:outer"]),
            ),
        ]);
        let mut ids = Vec::new();
        resolve("block", &tags, "test:outer", &mut HashSet::new(), &mut ids);
        assert_eq!(
            ids,
            [&Block::STONE, &Block::DIRT].map(|block| i32::from(block.id.as_u16()))
        );
    }
}
