//! Gives the tags the server checks (`pumpkin_data::tag`) the contents of the loaded datapacks.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use pumpkin_data::tag::{LoadedTag, NESTED_TAGS, RegistryKey, get_latest_map, set_loaded_tags};
use pumpkin_data::{
    Block, dynamic_registry, effect::StatusEffect, entity::EntityType, fluid::Fluid,
    game_event::GameEvent, item::Item, poi_type::PoiType, potion::Potion,
};
use tracing::error;

use super::{DatapackManager, tag_loader::DynamicTagEntry};

pub(super) type CategoryTags = HashMap<String, DynamicTagEntry>;

/// An entry of a tag: its name and its id, unless the server has no ids for the registry.
pub(super) type TagEntry = (String, Option<u32>);

impl DatapackManager {
    /// The effects of a `mob_effect` tag, those of the tags it names included; `None` when no
    /// pack has the tag or, as in vanilla, when it names something that does not exist.
    #[must_use]
    pub fn get_tagged_effects(&self, tag: &str) -> Option<Vec<&'static StatusEffect>> {
        const CATEGORY: &str = "mob_effect";
        let loaded = self
            .tags
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let tags = loaded.get(CATEGORY)?;
        let tag = dynamic_registry::full_name(tag);
        if !tags.contains_key(&tag) {
            return None;
        }
        let entries = resolve(CATEGORY, tags, &tag).ok()?;
        drop(loaded);
        Some(
            entries
                .iter()
                .filter_map(|(name, _)| {
                    StatusEffect::from_name(name.strip_prefix("minecraft:").unwrap_or(name))
                })
                .collect(),
        )
    }

    /// Adds a tag as a data pack would.
    #[cfg(test)]
    pub(crate) fn insert_tag(&self, category: &str, id: &str, values: &[&str]) {
        self.tags
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(category.to_string())
            .or_default()
            .insert(
                id.to_string(),
                DynamicTagEntry {
                    id: id.to_string(),
                    values: values.iter().map(ToString::to_string).collect(),
                    optional: HashSet::new(),
                },
            );
    }

    /// Makes tag checks follow the loaded datapacks. Tags no pack changes keep their built-in
    /// contents, unless they name one that changed.
    pub fn apply_tags(&self) {
        let loaded = self
            .tags
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let none = CategoryTags::new();
        for &registry in RegistryKey::ALL {
            let category = registry.identifier_string();
            let tags = loaded.get(category).unwrap_or(&none);
            let mut contents = HashMap::new();
            for name in changed_tags(category, tags) {
                match resolve(category, tags, &name) {
                    Ok(entries) => {
                        contents.insert(name, to_loaded(entries));
                    }
                    Err(missing) => {
                        // Before plugins have registered their blocks, a tag may name one of them.
                        if pumpkin_data::custom_block::is_frozen() {
                            error!(
                                "Couldn't load tag {name} of {category} as it is missing following \
                                 references: {}",
                                missing.join(", ")
                            );
                        }
                        // Vanilla leaves the tag out; code that checks it finds it empty.
                        if get_latest_map(registry).contains_key(name.as_str()) {
                            contents.insert(name, LoadedTag::default());
                        }
                    }
                }
            }
            set_loaded_tags(registry, contents);
        }
    }
}

fn to_loaded(entries: Vec<TagEntry>) -> LoadedTag {
    LoadedTag {
        ids: entries
            .iter()
            .filter_map(|(_, id)| u16::try_from((*id)?).ok())
            .collect(),
        values: entries
            .into_iter()
            .map(|(name, _)| {
                name.strip_prefix("minecraft:")
                    .map_or_else(|| name.clone(), ToString::to_string)
            })
            .collect(),
    }
}

/// The tags packs have, and the built-in ones that name one of them, directly or not.
fn changed_tags(category: &str, tags: &CategoryTags) -> HashSet<String> {
    let mut changed: HashSet<String> = tags.keys().cloned().collect();
    if changed.is_empty() {
        return changed;
    }
    let nesting: Vec<(&str, &[&str])> = NESTED_TAGS
        .entries()
        .filter_map(|(key, values)| {
            let name = key.strip_prefix(category)?.strip_prefix('/')?;
            // `worldgen/...` categories have a slash, tag names always a colon.
            name.contains(':').then_some((name, *values))
        })
        .collect();
    loop {
        let before = changed.len();
        for (name, values) in &nesting {
            if !changed.contains(*name)
                && values.iter().any(|value| {
                    value
                        .strip_prefix('#')
                        .is_some_and(|tag| changed.contains(&dynamic_registry::full_name(tag)))
                })
            {
                changed.insert((*name).to_string());
            }
        }
        if changed.len() == before {
            return changed;
        }
    }
}

/// Vanilla `TagLoader.tryBuildTag`: the entries of a tag, each once, with those of the tags it
/// names; or the required ones that do not exist.
pub(super) fn resolve(
    category: &str,
    tags: &CategoryTags,
    name: &str,
) -> Result<Vec<TagEntry>, Vec<String>> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut visiting = HashSet::from([name.to_string()]);
    let missing = collect(category, tags, name, &mut visiting, &mut seen, &mut entries);
    if missing.is_empty() {
        Ok(entries)
    } else {
        Err(missing)
    }
}

fn collect(
    category: &str,
    tags: &CategoryTags,
    name: &str,
    visiting: &mut HashSet<String>,
    seen: &mut HashSet<String>,
    entries: &mut Vec<TagEntry>,
) -> Vec<String> {
    let tag = tags.get(name).map_or_else(
        || Cow::Owned(DynamicTagEntry::built_in(category, name)),
        Cow::Borrowed,
    );
    let mut missing = Vec::new();
    for value in &tag.values {
        let found = if let Some(nested) = value.strip_prefix('#') {
            let nested = dynamic_registry::full_name(nested);
            if !exists(category, tags, &nested) {
                false
            } else if visiting.insert(nested.clone()) {
                // A broken nested tag adds nothing.
                let (seen_before, entries_before) = (seen.clone(), entries.len());
                let found = collect(category, tags, &nested, visiting, seen, entries).is_empty();
                if !found {
                    *seen = seen_before;
                    entries.truncate(entries_before);
                }
                visiting.remove(&nested);
                found
            } else {
                // Vanilla leaves out the reference that would close a circle.
                true
            }
        } else {
            let value = dynamic_registry::full_name(value);
            match entry_id(category, &value) {
                EntryId::Known(id) => {
                    if seen.insert(value.clone()) {
                        entries.push((value, id));
                    }
                    true
                }
                EntryId::Missing => false,
            }
        };
        if !found && !tag.optional.contains(value) {
            missing.push(value.clone());
        }
    }
    missing
}

fn exists(category: &str, tags: &CategoryTags, name: &str) -> bool {
    tags.contains_key(name)
        || RegistryKey::from_string(category)
            .is_some_and(|registry| get_latest_map(registry).contains_key(name))
}

enum EntryId {
    /// The entry exists, as far as the server can tell; without an id for registries that have
    /// none here.
    Known(Option<u32>),
    Missing,
}

/// The id of an entry in the server's registry, custom blocks included.
fn entry_id(category: &str, name: &str) -> EntryId {
    let path = name.strip_prefix("minecraft:").unwrap_or(name);
    let id = match category {
        "block" => Block::from_name(name).map(|block| u32::from(block.id.as_u16())),
        "item" => Item::from_registry_key(path).map(|item| u32::from(item.id)),
        "fluid" => Fluid::from_registry_key(path).map(|fluid| u32::from(fluid.id)),
        "entity_type" => EntityType::from_name(path).map(|entity| u32::from(entity.id)),
        "game_event" => GameEvent::from_name(path).map(|event| event as u32),
        "potion" => Potion::from_name(path).map(|potion| u32::from(potion.id)),
        "point_of_interest_type" => PoiType::from_name(path).map(|poi| u32::from(poi.id())),
        "mob_effect" => StatusEffect::from_name(path).map(|effect| u32::from(effect.id)),
        _ if dynamic_registry::entry_name(category, 0).is_some() => {
            dynamic_registry::raw_id(category, name)
        }
        _ => return EntryId::Known(None),
    };
    id.map_or(EntryId::Missing, |id| EntryId::Known(Some(id)))
}

/// Whether the tags of the registry are in `pumpkin_data::tag`.
pub(super) fn has_server_tags(category: &str) -> bool {
    RegistryKey::from_string(category).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(values: &[&str]) -> DynamicTagEntry {
        DynamicTagEntry {
            values: values.iter().map(ToString::to_string).collect(),
            ..Default::default()
        }
    }

    fn names(entries: Vec<TagEntry>) -> Vec<String> {
        entries.into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn nested_tags_resolve_once_and_circles_end() {
        let tags = HashMap::from([
            (
                "test:outer".to_string(),
                tag(&["minecraft:stone", "#test:inner"]),
            ),
            (
                "test:inner".to_string(),
                tag(&["minecraft:stone", "minecraft:dirt", "#test:outer"]),
            ),
        ]);
        let entries = resolve("block", &tags, "test:outer").unwrap();
        assert_eq!(names(entries), ["minecraft:stone", "minecraft:dirt"]);
    }

    #[test]
    fn a_missing_required_entry_breaks_the_tag_and_an_optional_one_does_not() {
        let mut broken = tag(&["minecraft:stone", "test:missing"]);
        let tags = HashMap::from([("test:a".to_string(), broken.clone())]);
        assert_eq!(
            resolve("block", &tags, "test:a").unwrap_err(),
            ["test:missing"]
        );
        broken.optional.insert("test:missing".to_string());
        let tags = HashMap::from([("test:a".to_string(), broken)]);
        assert_eq!(
            names(resolve("block", &tags, "test:a").unwrap()),
            ["minecraft:stone"]
        );
    }

    #[test]
    fn built_in_tags_resolve_to_their_generated_contents() {
        for category in ["block", "item", "fluid", "entity_type"] {
            let registry = RegistryKey::from_string(category).unwrap();
            for (name, tag) in get_latest_map(registry).entries() {
                let loaded = to_loaded(resolve(category, &HashMap::new(), name).unwrap());
                let mut ids = loaded.ids;
                let mut expected = tag.built_in_ids().to_vec();
                ids.sort_unstable();
                expected.sort_unstable();
                assert_eq!(ids, expected, "{category} {name}");
            }
        }
    }

    #[test]
    fn changing_a_tag_changes_those_that_name_it() {
        let mut logs = DynamicTagEntry::built_in("block", "minecraft:oak_logs");
        logs.values.push("minecraft:sponge".to_string());
        let tags = HashMap::from([("minecraft:oak_logs".to_string(), logs)]);
        let changed = changed_tags("block", &tags);
        assert!(changed.contains("minecraft:logs"));
        assert!(changed.contains("minecraft:mineable/axe"));
        let entries = resolve("block", &tags, "minecraft:mineable/axe").unwrap();
        assert!(names(entries).contains(&"minecraft:sponge".to_string()));
    }
}
