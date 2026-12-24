//! Vanilla `trade_set`, `villager_trade` and `tags/villager_trade` registries.
//!
//! The vanilla files are embedded (`pumpkin_data::villager::VANILLA_*`) and datapacks add to or
//! replace them by id. Trades stay JSON: offers are built from them when a merchant gets new
//! trades (`crate::entity::passive::merchant_trades`).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde_json::Value;
use tracing::warn;

/// A trade set with its trades looked up, in tag order.
#[derive(Clone, Debug)]
pub struct ResolvedTradeSet {
    /// Vanilla `TradeSet.amount`, a number provider.
    pub amount: Value,
    pub random_sequence: Option<String>,
    /// Whether one trade can be offered more than once.
    pub allow_duplicates: bool,
    /// Vanilla `HolderSet<VillagerTrade>` (duplicates removed).
    pub trades: Vec<Value>,
}

#[derive(Default, Clone, Debug)]
pub struct TradeRegistry {
    pub trades: HashMap<String, Value>,
    pub trade_sets: HashMap<String, Value>,
    pub trade_tags: HashMap<String, Vec<String>>,
}

/// `namespace:path`, with `minecraft:` when there is no namespace.
fn full_id(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}

/// The ids a tag file lists (`"id"` or `{"id": ..}`).
fn tag_values(file: &Value) -> Vec<String> {
    file.get("values")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|value| match value {
                    Value::String(id) => Some(id.clone()),
                    Value::Object(entry) => {
                        entry.get("id").and_then(Value::as_str).map(String::from)
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

impl TradeRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The vanilla trades, trade sets and trade tags.
    #[must_use]
    pub fn vanilla() -> Self {
        use pumpkin_data::villager::{
            VANILLA_TRADE_SETS, VANILLA_VILLAGER_TRADE_TAGS, VANILLA_VILLAGER_TRADES,
        };
        let parse = |entries: &[(&str, &str)]| -> HashMap<String, Value> {
            entries
                .iter()
                .filter_map(|(id, json)| {
                    Some(((*id).to_string(), serde_json::from_str(json).ok()?))
                })
                .collect()
        };
        Self {
            trades: parse(VANILLA_VILLAGER_TRADES),
            trade_sets: parse(VANILLA_TRADE_SETS),
            trade_tags: parse(VANILLA_VILLAGER_TRADE_TAGS)
                .into_iter()
                .map(|(id, file)| (id, tag_values(&file)))
                .collect(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.trades.is_empty() && self.trade_sets.is_empty()
    }

    /// The trade ids a `villager_trade` tag holds, nested tags expanded in order.
    pub fn resolve_trade_tag(&self, tag: &str, visited: &mut HashSet<String>) -> Vec<String> {
        let tag = full_id(tag);
        if !visited.insert(tag.clone()) {
            return Vec::new();
        }
        let Some(values) = self.trade_tags.get(&tag) else {
            return Vec::new();
        };
        let mut result = Vec::new();
        for value in values {
            let ids = value.strip_prefix('#').map_or_else(
                || vec![full_id(value)],
                |sub| self.resolve_trade_tag(sub, visited),
            );
            for id in ids {
                if !result.contains(&id) {
                    result.push(id);
                }
            }
        }
        result
    }

    #[must_use]
    pub fn trade(&self, id: &str) -> Option<&Value> {
        self.trades.get(&full_id(id))
    }

    /// The trade set `key` with its trades (an id, a `#tag` or a list of either).
    #[must_use]
    pub fn resolve_trade_set(&self, key: &str) -> Option<ResolvedTradeSet> {
        let set = self.trade_sets.get(&full_id(key))?;
        let references: Vec<&str> = match set.get("trades")? {
            Value::String(reference) => vec![reference.as_str()],
            Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let mut ids: Vec<String> = Vec::new();
        for reference in references {
            let found = reference.strip_prefix('#').map_or_else(
                || vec![full_id(reference)],
                |tag| self.resolve_trade_tag(tag, &mut HashSet::new()),
            );
            for id in found {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        Some(ResolvedTradeSet {
            amount: set.get("amount").cloned().unwrap_or(Value::from(1)),
            allow_duplicates: set
                .get("allow_duplicates")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            random_sequence: set
                .get("random_sequence")
                .and_then(Value::as_str)
                .map(String::from),
            trades: ids
                .iter()
                .filter_map(|id| self.trade(id).cloned())
                .collect(),
        })
    }
}

/// Calls `visit(id, json)` for every JSON file under `dir`, ids as `namespace:path`.
fn walk_json(namespace: &str, base: &Path, dir: &Path, visit: &mut impl FnMut(String, Value)) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_json(namespace, base, &path, visit);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            && let Ok(relative) = path.strip_prefix(base)
        {
            let stem = relative.with_extension("");
            let id = format!("{namespace}:{}", stem.to_string_lossy().replace('\\', "/"));
            let Ok(content) = super::read_json_file(&path) else {
                continue;
            };
            match serde_json::from_str(&content) {
                Ok(json) => visit(id, json),
                Err(error) => warn!("Failed to parse {id}: {error}"),
            }
        }
    }
}

/// Loads `villager_trade` files; a datapack trade replaces one with the same id.
pub fn load_trades_from_dir<S: std::hash::BuildHasher>(
    namespace: &str,
    dir: &Path,
    registry: &mut HashMap<String, Value, S>,
) -> usize {
    let mut count = 0;
    walk_json(namespace, dir, dir, &mut |id, json| {
        registry.insert(id, json);
        count += 1;
    });
    count
}

/// Loads `trade_set` files; a datapack trade set replaces one with the same id.
pub fn load_trade_sets_from_dir<S: std::hash::BuildHasher>(
    namespace: &str,
    dir: &Path,
    registry: &mut HashMap<String, Value, S>,
) -> usize {
    let mut count = 0;
    walk_json(namespace, dir, dir, &mut |id, json| {
        registry.insert(id, json);
        count += 1;
    });
    count
}

/// Loads `tags/villager_trade` files: entries are added to the tag unless `replace` is set.
pub fn load_trade_tags_from_dir<S: std::hash::BuildHasher>(
    namespace: &str,
    dir: &Path,
    registry: &mut HashMap<String, Vec<String>, S>,
) -> usize {
    let mut count = 0;
    walk_json(namespace, dir, dir, &mut |id, json| {
        let values = tag_values(&json);
        let replace = json
            .get("replace")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let entry = registry.entry(id).or_default();
        if replace {
            entry.clear();
        }
        for value in values {
            if !entry.contains(&value) {
                entry.push(value);
            }
        }
        count += 1;
    });
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_trade_sets_resolve() {
        let registry = TradeRegistry::vanilla();
        let armorer = registry
            .resolve_trade_set("minecraft:armorer/level_1")
            .unwrap();
        assert_eq!(armorer.amount, Value::from(2));
        assert_eq!(
            armorer.random_sequence.as_deref(),
            Some("minecraft:trade_set/armorer/level_1")
        );
        assert!(armorer.trades.len() >= 4);
        let wandering = registry
            .resolve_trade_set("minecraft:wandering_trader/common")
            .unwrap();
        assert!(!wandering.trades.is_empty());
        for profession in [
            pumpkin_data::villager::VillagerProfession::Armorer,
            pumpkin_data::villager::VillagerProfession::Librarian,
            pumpkin_data::villager::VillagerProfession::Cartographer,
        ] {
            for level in 1..=5 {
                let key = profession.trade_set_key(level).unwrap();
                assert!(
                    !registry.resolve_trade_set(key).unwrap().trades.is_empty(),
                    "{key}"
                );
            }
        }
    }

    #[test]
    fn datapack_tags_add_to_vanilla_tags() {
        let dir =
            std::env::temp_dir().join(format!("pumpkin_trade_tags_{}", rand::random::<u64>()));
        fs::create_dir_all(dir.join("armorer")).unwrap();
        fs::write(
            dir.join("armorer").join("level_1.json"),
            r#"{"values": ["custom:armorer/extra"]}"#,
        )
        .unwrap();
        let mut registry = TradeRegistry::vanilla();
        let before = registry.trade_tags["minecraft:armorer/level_1"].len();
        load_trade_tags_from_dir("minecraft", &dir, &mut registry.trade_tags);
        let tag = &registry.trade_tags["minecraft:armorer/level_1"];
        assert_eq!(tag.len(), before + 1);
        assert_eq!(tag.last().unwrap(), "custom:armorer/extra");
        let _ = fs::remove_dir_all(dir);
    }
}
