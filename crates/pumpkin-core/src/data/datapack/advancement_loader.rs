use crate::entity::player::advancement::predicate::CriterionConditions;
use pumpkin_data::advancement_data::{DatapackAdvancement, FrameType, PluginAdvancementDisplay};
use pumpkin_data::item_stack::ItemStack;
use pumpkin_util::identifier::Identifier;
use pumpkin_util::text::TextComponent;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use tracing::{error, warn};

use super::dynamic_registry_loader::json_to_nbt_tag;

/// A parsed dynamic advancement definition from a datapack with pre-parsed criteria.
#[derive(Clone, Debug)]
pub struct DynamicAdvancementDefinition {
    pub id: String,
    pub json: String,
    pub criteria: HashMap<String, (String, Arc<CriterionConditions>)>,
}

/// Loads all advancement JSON files from a directory recursively into `registry`.
pub fn load_advancements_from_dir<S: std::hash::BuildHasher>(
    namespace: &str,
    dir: &Path,
    registry: &mut HashMap<String, DynamicAdvancementDefinition, S>,
) -> usize {
    if !dir.is_dir() {
        return 0;
    }
    let before = registry.len();
    load_advancements_recursive(namespace, dir, dir, registry);
    registry.len() - before
}

fn load_advancements_recursive<S: std::hash::BuildHasher>(
    namespace: &str,
    base_dir: &Path,
    current_dir: &Path,
    registry: &mut HashMap<String, DynamicAdvancementDefinition, S>,
) {
    let Ok(entries) = fs::read_dir(current_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_advancements_recursive(namespace, base_dir, &path, registry);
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
            let adv_id = format!("{namespace}:{stem_path}");

            if let Ok(content) = super::read_json_file(&path) {
                if let Ok(val) = serde_json::from_str::<Value>(&content) {
                    let mut criteria = HashMap::new();
                    if let Some(crit_obj) = val.get("criteria").and_then(Value::as_object) {
                        for (name, c_val) in crit_obj {
                            let trigger = c_val
                                .get("trigger")
                                .and_then(Value::as_str)
                                .map(namespaced)
                                .unwrap_or_default();
                            let cond_str = c_val
                                .get("conditions")
                                .map_or_else(|| "{}".to_string(), ToString::to_string);
                            let parsed = Arc::new(CriterionConditions::parse(&trigger, &cond_str));
                            criteria.insert(name.clone(), (trigger, parsed));
                        }
                    }

                    registry.insert(
                        adv_id.clone(),
                        DynamicAdvancementDefinition {
                            id: adv_id,
                            json: content,
                            criteria,
                        },
                    );
                } else {
                    warn!("Failed to parse advancement JSON at {}", path.display());
                }
            }
        }
    }
}

/// An id with the `minecraft` namespace added when it has none.
fn namespaced(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}

fn parse_identifier(value: &Value, what: &str) -> Result<Identifier, String> {
    let text = value
        .as_str()
        .ok_or_else(|| format!("{what} is not a string"))?;
    Identifier::parse(&namespaced(text)).map_err(|_| format!("{what} {text} is not a valid id"))
}

fn string_list(value: Option<&Value>, what: &str) -> Result<Vec<String>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(values)) => values
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(namespaced)
                    .ok_or_else(|| format!("{what} entries must be ids"))
            })
            .collect(),
        Some(_) => Err(format!("{what} is not a list")),
    }
}

fn parse_display(value: &Value) -> Result<PluginAdvancementDisplay, String> {
    let text = |key: &str| -> Result<TextComponent, String> {
        let value = value
            .get(key)
            .ok_or_else(|| format!("display has no {key}"))?;
        serde_json::from_value(value.clone()).map_err(|error| format!("display {key}: {error}"))
    };
    let flag =
        |key: &str, default: bool| value.get(key).and_then(Value::as_bool).unwrap_or(default);
    let icon = value.get("icon").ok_or("display has no icon")?;
    let icon = ItemStack::read_item_stack_template(&json_to_nbt_tag(icon))
        .ok_or_else(|| format!("display icon {icon} is not an item stack"))?;
    let frame = match value.get("frame").and_then(Value::as_str) {
        None | Some("task") => FrameType::Task,
        Some("goal") => FrameType::Goal,
        Some("challenge") => FrameType::Challenge,
        Some(other) => return Err(format!("unknown display frame {other}")),
    };
    let background = value
        .get("background")
        .and_then(Value::as_str)
        .map(namespaced);
    Ok(PluginAdvancementDisplay {
        title: text("title")?,
        description: text("description")?,
        icon,
        frame,
        background,
        show_toast: flag("show_toast", true),
        hidden: flag("hidden", false),
        announce_to_chat: flag("announce_to_chat", true),
        x: 0.0,
        y: 0.0,
    })
}

/// Converts a datapack advancement file (vanilla `Advancement.CODEC` and its validation) for
/// the advancement tree.
pub fn to_datapack_advancement(
    def: &DynamicAdvancementDefinition,
) -> Result<DatapackAdvancement, String> {
    let value: Value = serde_json::from_str(&def.json).map_err(|error| error.to_string())?;
    let id = Identifier::parse(&def.id).map_err(|_| format!("{} is not a valid id", def.id))?;
    let parent = value
        .get("parent")
        .map(|parent| parse_identifier(parent, "parent"))
        .transpose()?;
    let display = value.get("display").map(parse_display).transpose()?;
    let criteria_object = value
        .get("criteria")
        .and_then(Value::as_object)
        .ok_or("no criteria")?;
    if criteria_object.is_empty() {
        return Err("Advancement criteria cannot be empty".to_string());
    }
    let mut criteria = Vec::with_capacity(criteria_object.len());
    for (name, criterion) in criteria_object {
        let trigger = criterion
            .get("trigger")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("criterion {name} has no trigger"))?;
        criteria.push((name.clone(), namespaced(trigger)));
    }
    let requirements = match value.get("requirements") {
        None => Vec::new(),
        Some(Value::Array(groups)) => groups
            .iter()
            .map(|group| {
                group
                    .as_array()
                    .ok_or("requirements must be lists of criteria")?
                    .iter()
                    .map(|name| {
                        name.as_str()
                            .map(ToString::to_string)
                            .ok_or("requirements must be lists of criteria")
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err("requirements is not a list".to_string()),
    };
    // Vanilla `AdvancementRequirements.validate`.
    if !requirements.is_empty() {
        let listed: Vec<&String> = requirements.iter().flatten().collect();
        if let Some(unknown) = listed
            .iter()
            .find(|name| !criteria.iter().any(|(criterion, _)| criterion == **name))
        {
            return Err(format!(
                "Advancement completion requirements did not exist: [{unknown}]"
            ));
        }
        if let Some((unused, _)) = criteria
            .iter()
            .find(|(criterion, _)| !listed.contains(&criterion))
        {
            return Err(format!(
                "Advancement criteria were not listed in requirements: [{unused}]"
            ));
        }
    }
    let rewards = value.get("rewards");
    let reward = |key: &str| rewards.and_then(|rewards| rewards.get(key));
    let experience = reward("experience")
        .and_then(Value::as_i64)
        .map_or(0, |experience| {
            i32::try_from(experience).unwrap_or(if experience < 0 { i32::MIN } else { i32::MAX })
        });
    Ok(DatapackAdvancement {
        id,
        parent,
        display,
        criteria,
        requirements,
        experience,
        loot: string_list(reward("loot"), "rewards loot")?,
        recipes: string_list(reward("recipes"), "rewards recipes")?,
        function: reward("function")
            .map(|function| {
                function
                    .as_str()
                    .map(namespaced)
                    .ok_or("rewards function is not an id")
            })
            .transpose()?,
        sends_telemetry_event: value
            .get("sends_telemetry_event")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// Puts the loaded datapack advancements into the advancement tree (vanilla
/// `ServerAdvancementManager`).
///
/// Broken files are skipped with a warning, advancements whose parent is missing are dropped
/// with an error, and their criteria conditions are what players' listeners test.
pub fn apply_advancements<S: std::hash::BuildHasher>(
    registry: &HashMap<String, DynamicAdvancementDefinition, S>,
) {
    let mut ids: Vec<&String> = registry.keys().collect();
    ids.sort();
    let mut definitions = Vec::with_capacity(ids.len());
    let mut conditions = HashMap::new();
    let mut player_conditions = HashMap::new();
    for id in ids {
        let def = &registry[id];
        match to_datapack_advancement(def) {
            Ok(advancement) => {
                for (name, (_, parsed)) in &def.criteria {
                    conditions.insert((def.id.clone(), name.clone()), parsed.clone());
                }
                // Vanilla `ContextAwarePredicate`: the criterion's `player` condition.
                if let Ok(value) = serde_json::from_str::<Value>(&def.json)
                    && let Some(criteria) = value.get("criteria").and_then(Value::as_object)
                {
                    for (name, criterion) in criteria {
                        if let Some(player) = criterion
                            .get("conditions")
                            .and_then(|conditions| conditions.get("player"))
                        {
                            player_conditions
                                .insert((def.id.clone(), name.clone()), Arc::new(player.clone()));
                        }
                    }
                }
                definitions.push(advancement);
            }
            Err(error) => warn!("Couldn't load advancement {id}: {error}"),
        }
    }
    crate::entity::player::advancement::set_datapack_conditions(conditions);
    crate::entity::player::advancement::set_datapack_player_conditions(player_conditions);
    let dropped = pumpkin_data::advancement_data::set_datapack_advancements(definitions);
    if !dropped.is_empty() {
        let dropped: Vec<String> = dropped.iter().map(ToString::to_string).collect();
        error!("Couldn't load advancements: [{}]", dropped.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(json: &str) -> DynamicAdvancementDefinition {
        DynamicAdvancementDefinition {
            id: "test:quest".to_string(),
            json: json.to_string(),
            criteria: HashMap::new(),
        }
    }

    #[test]
    fn datapack_advancement_json_is_read_like_vanilla() {
        let advancement = to_datapack_advancement(&def(r#"{
                "parent": "story/root",
                "display": {
                    "title": {"text": "Quest"},
                    "description": "Do it",
                    "icon": {"id": "minecraft:diamond", "count": 2},
                    "frame": "challenge",
                    "show_toast": false
                },
                "criteria": {"got": {"trigger": "inventory_changed"}},
                "rewards": {
                    "experience": 30,
                    "loot": ["minecraft:chests/simple_dungeon"],
                    "recipes": ["oak_planks"],
                    "function": "test:reward"
                }
            }"#))
        .unwrap();
        assert_eq!(
            advancement.parent,
            Some(Identifier::parse("minecraft:story/root").unwrap())
        );
        assert_eq!(
            advancement.criteria,
            vec![("got".to_string(), "minecraft:inventory_changed".to_string())]
        );
        let display = advancement.display.unwrap();
        assert_eq!(display.icon.item_count, 2);
        assert!(matches!(display.frame, FrameType::Challenge));
        assert!(!display.show_toast && display.announce_to_chat && !display.hidden);
        assert_eq!(advancement.experience, 30);
        assert_eq!(advancement.recipes, vec!["minecraft:oak_planks"]);
        assert_eq!(advancement.function.as_deref(), Some("test:reward"));
    }

    #[test]
    fn broken_datapack_advancements_are_rejected() {
        assert!(to_datapack_advancement(&def(r#"{"criteria": {}}"#)).is_err());
        assert!(
            to_datapack_advancement(&def(
                r#"{"criteria": {"a": {"trigger": "minecraft:tick"}}, "requirements": [["b"]]}"#
            ))
            .is_err()
        );
        assert!(
            to_datapack_advancement(&def(
                r#"{"criteria": {"a": {"trigger": "minecraft:tick"}, "b": {"trigger": "minecraft:tick"}}, "requirements": [["a"]]}"#
            ))
            .is_err()
        );
        assert!(
            to_datapack_advancement(&def(
                r#"{"display": {"title": "x", "description": "y"}, "criteria": {"a": {"trigger": "minecraft:tick"}}}"#
            ))
            .is_err()
        );
    }
}
