use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use pumpkin_data::dynamic_registry::full_name;
use pumpkin_data::tag::{NESTED_TAGS, RegistryKey, get_latest_map};
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DynamicTagEntry {
    pub id: String,
    pub values: Vec<String>,
    /// The values a pack names with `"required": false`: left out when they do not exist.
    pub optional: HashSet<String>,
}

impl DynamicTagEntry {
    /// What a pack adds to without `replace`: the vanilla pack is not loaded from files.
    pub(super) fn built_in(category: &str, id: &str) -> Self {
        let key = format!("{category}/{id}");
        let values: Vec<String> = NESTED_TAGS.get(key.as_str()).map_or_else(
            || {
                RegistryKey::from_string(category)
                    .and_then(|registry| get_latest_map(registry).get(id))
                    .map_or_else(Vec::new, |tag| {
                        tag.built_in_values()
                            .iter()
                            .map(|value| full_name(value))
                            .collect()
                    })
            },
            |values| values.iter().map(|value| tag_value(value)).collect(),
        );
        Self {
            id: id.to_string(),
            // Some entries of the generated data may be unknown here, which is no fault of a pack.
            optional: values.iter().cloned().collect(),
            values,
        }
    }
}

#[derive(Deserialize, Debug)]
struct RawTagFile {
    #[serde(default)]
    replace: bool,
    #[serde(default)]
    values: Vec<RawTagValue>,
}

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum RawTagValue {
    String(String),
    Object {
        id: String,
        #[serde(default = "required")]
        required: bool,
    },
}

/// An entry or `#tag` with its namespace.
fn tag_value(value: &str) -> String {
    value
        .strip_prefix('#')
        .map_or_else(|| full_name(value), |tag| format!("#{}", full_name(tag)))
}

const fn required() -> bool {
    true
}

pub fn load_tags_from_dir<S1: std::hash::BuildHasher + Default, S2: std::hash::BuildHasher>(
    namespace: &str,
    tags_dir: &Path,
    tags: &mut HashMap<String, HashMap<String, DynamicTagEntry, S1>, S2>,
) -> usize {
    let mut total_loaded = 0;
    let Ok(entries) = fs::read_dir(tags_dir) else {
        return 0;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let cat_name = entry.file_name().to_string_lossy().to_string();
        if cat_name == "worldgen" {
            // Worldgen tags are nested, e.g. tags/worldgen/biome
            if let Ok(wg_entries) = fs::read_dir(&path) {
                for wg_entry in wg_entries.flatten() {
                    let wg_path = wg_entry.path();
                    if wg_path.is_dir() {
                        let sub_cat =
                            format!("worldgen/{}", wg_entry.file_name().to_string_lossy());
                        let registry = sub_cat.clone();
                        let category_map = tags.entry(sub_cat).or_default();
                        let before = category_map.len();
                        load_tag_category_recursive(
                            namespace,
                            &registry,
                            &wg_path,
                            &wg_path,
                            category_map,
                        );
                        total_loaded += category_map.len() - before;
                    }
                }
            }
        } else {
            let registry = cat_name.clone();
            let category_map = tags.entry(cat_name).or_default();
            let before = category_map.len();
            load_tag_category_recursive(namespace, &registry, &path, &path, category_map);
            total_loaded += category_map.len() - before;
        }
    }

    total_loaded
}

fn load_tag_category_recursive<S: std::hash::BuildHasher>(
    namespace: &str,
    category: &str,
    base_dir: &Path,
    current_dir: &Path,
    category_map: &mut HashMap<String, DynamicTagEntry, S>,
) {
    let Ok(entries) = fs::read_dir(current_dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_tag_category_recursive(namespace, category, base_dir, &path, category_map);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            && let Ok(rel_path) = path.strip_prefix(base_dir)
        {
            let mut stem_path = rel_path.to_string_lossy().to_string();
            if let Some(stem) = stem_path.strip_suffix(".json") {
                stem_path = stem.to_string();
            }
            let stem_path = stem_path.replace('\\', "/");
            let tag_id = format!("{namespace}:{stem_path}");

            let Ok(content) = super::read_json_file(&path) else {
                tracing::error!("Couldn't read tag list {tag_id} from {}", path.display());
                continue;
            };
            let raw = serde_json::from_str::<RawTagFile>(&content).inspect_err(|error| {
                tracing::error!(
                    "Couldn't read tag list {tag_id} from {}: {error}",
                    path.display()
                );
            });
            if let Ok(raw) = raw {
                // A pack adds to what the packs before it and vanilla have, or replaces it.
                let entry = category_map
                    .entry(tag_id.clone())
                    .or_insert_with(|| DynamicTagEntry::built_in(category, &tag_id));
                if raw.replace {
                    entry.values.clear();
                    entry.optional.clear();
                }
                for value in raw.values {
                    let (value, required) = match value {
                        RawTagValue::String(id) => (id, true),
                        RawTagValue::Object { id, required } => (id, required),
                    };
                    let value = tag_value(&value);
                    if required {
                        entry.optional.remove(&value);
                    } else if !entry.values.contains(&value) {
                        entry.optional.insert(value.clone());
                    }
                    if !entry.values.contains(&value) {
                        entry.values.push(value);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_load_tags() {
        let temp = tempfile::tempdir().expect("tempdir");
        let tags_dir = temp.path().join("tags");
        let block_tags = tags_dir.join("block");
        fs::create_dir_all(&block_tags).expect("create dir");
        fs::write(
            block_tags.join("custom_tag.json"),
            r#"{"replace": false, "values": ["minecraft:stone", {"id": "minecraft:dirt"}]}"#,
        )
        .expect("write");

        let mut map: HashMap<String, HashMap<String, DynamicTagEntry>> = HashMap::new();
        let loaded = load_tags_from_dir("custom", &tags_dir, &mut map);
        assert_eq!(loaded, 1);
        let block_map = map.get("block").expect("block tags");
        let entry = block_map.get("custom:custom_tag").expect("custom_tag");
        assert_eq!(entry.values, ["minecraft:stone", "minecraft:dirt"]);
    }

    #[test]
    fn packs_add_to_vanilla_tags_unless_they_replace_them() {
        let temp = tempfile::tempdir().expect("tempdir");
        let tags_dir = temp.path().join("tags");
        let item_tags = tags_dir.join("item");
        fs::create_dir_all(&item_tags).expect("create dir");
        fs::write(item_tags.join("logs.json"), r#"{"values": ["stone"]}"#).expect("write");
        fs::write(
            item_tags.join("coals.json"),
            r#"{"replace": true, "values": ["stone"]}"#,
        )
        .expect("write");

        let mut map: HashMap<String, HashMap<String, DynamicTagEntry>> = HashMap::new();
        load_tags_from_dir("minecraft", &tags_dir, &mut map);
        let items = &map["item"];
        assert!(items["minecraft:logs"].values.len() > 1);
        assert!(
            items["minecraft:logs"]
                .values
                .contains(&"minecraft:stone".to_string())
        );
        assert_eq!(items["minecraft:coals"].values, ["minecraft:stone"]);
    }
}
