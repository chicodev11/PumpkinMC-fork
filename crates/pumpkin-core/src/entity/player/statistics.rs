pub use pumpkin_data::statistic::{CustomStatistic, StatisticCategory};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use rustc_hash::FxHashMap;

use crate::world::score_criteria::{STAT_TYPES, stat_id, stat_key};

#[derive(Default)]
pub struct Statistics {
    /// (Category ID, Statistic ID) -> Value
    pub stats: FxHashMap<(i32, i32), i32>,
}

impl Statistics {
    pub fn increment(&mut self, category: StatisticCategory, stat: i32, amount: i32) {
        let entry = self.stats.entry((category as i32, stat)).or_insert(0);
        *entry = entry.saturating_add(amount);
    }

    pub fn increment_custom(&mut self, stat: CustomStatistic, amount: i32) {
        self.increment(StatisticCategory::Custom, stat as i32, amount);
    }

    pub fn set(&mut self, category: StatisticCategory, stat: i32, value: i32) {
        self.stats.insert((category as i32, stat), value);
    }

    #[must_use]
    pub fn get(&self, category: StatisticCategory, stat: i32) -> i32 {
        *self.stats.get(&(category as i32, stat)).unwrap_or(&0)
    }

    /// Vanilla `ServerStatsCounter.toJson`: the values by type and registry name.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        let mut types = serde_json::Map::new();
        for (category, name) in STAT_TYPES {
            let values: serde_json::Map<_, _> = self
                .stats
                .iter()
                .filter(|((other, _), _)| *other == category as i32)
                .filter_map(|((_, stat), value)| {
                    let key = stat_key(category, *stat)?;
                    let key = if key.contains(':') {
                        key
                    } else {
                        format!("minecraft:{key}")
                    };
                    Some((key, (*value).into()))
                })
                .collect();
            if !values.is_empty() {
                types.insert(format!("minecraft:{name}"), values.into());
            }
        }
        serde_json::json!({"stats": types, "DataVersion": crate::entity::player::DATA_VERSION})
    }

    /// Vanilla `ServerStatsCounter.parse`. What it doesn't know is left out.
    pub fn read_json(&mut self, json: &serde_json::Value) {
        let types = json.get("stats").and_then(serde_json::Value::as_object);
        for (category, values) in types.into_iter().flatten() {
            let (Some(category), Some(values)) = (
                StatisticCategory::from_registry_key(category),
                values.as_object(),
            ) else {
                tracing::error!("Failed to parse statistics of the type {category}");
                continue;
            };
            for (key, value) in values {
                let path = key.strip_prefix("minecraft:").unwrap_or(key);
                let value = value.as_i64().and_then(|value| i32::try_from(value).ok());
                if let (Some(stat), Some(value)) = (stat_id(category, path), value) {
                    self.stats.insert((category as i32, stat), value);
                } else {
                    tracing::error!("Failed to parse the statistic {key}");
                }
            }
        }
    }

    /// Reads the statistics older versions of this server kept in the player's NBT.
    pub fn read_nbt(&mut self, nbt: &NbtCompound) {
        if let Some(stats_compound) = nbt.get_compound("Statistics") {
            for (key, tag) in &stats_compound.child_tags {
                let parts: Vec<&str> = key.split(':').collect();
                if let (NbtTag::Int(value), [cat_str, stat_str]) = (tag, parts.as_slice())
                    && let (Ok(category), Ok(stat)) =
                        (cat_str.parse::<i32>(), stat_str.parse::<i32>())
                {
                    self.stats.insert((category, stat), *value);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_data::Block;

    #[test]
    fn statistics_are_saved_like_vanilla() {
        let mut stats = Statistics::default();
        stats.increment_custom(CustomStatistic::WalkOneCm, 12);
        let stone = i32::from(Block::STONE.id.as_u16());
        stats.set(StatisticCategory::Mined, stone, 3);

        let json = stats.to_json();
        assert_eq!(
            json["stats"]["minecraft:custom"]["minecraft:walk_one_cm"],
            12
        );
        assert_eq!(json["stats"]["minecraft:mined"]["minecraft:stone"], 3);
        assert_eq!(json["DataVersion"], crate::entity::player::DATA_VERSION);

        let mut loaded = Statistics::default();
        loaded.read_json(&json);
        assert_eq!(loaded.stats, stats.stats);
        loaded.read_json(&serde_json::json!({
            "stats": {"minecraft:nope": {"a": 1}, "minecraft:mined": {"minecraft:nope": 1}}
        }));
        assert_eq!(loaded.stats, stats.stats);
    }
}
