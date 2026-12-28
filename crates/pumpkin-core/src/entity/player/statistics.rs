pub use pumpkin_data::statistic::{CustomStatistic, StatisticCategory};
use pumpkin_data::{Block, BlockId, entity::EntityType, item::Item};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use rustc_hash::FxHashMap;

/// The statistic of a type (`minecraft:mined`) and a value (`minecraft:stone`).
#[must_use]
pub fn parse_statistic(kind: &str, name: &str) -> Option<(StatisticCategory, i32)> {
    let category = StatisticCategory::from_registry_key(kind)?;
    let key = name.strip_prefix("minecraft:").unwrap_or(name);
    let id = match category {
        StatisticCategory::Mined => i32::from(Block::from_registry_key(key)?.id.as_u16()),
        StatisticCategory::Crafted
        | StatisticCategory::Used
        | StatisticCategory::Broken
        | StatisticCategory::PickedUp
        | StatisticCategory::Dropped => i32::from(Item::from_registry_key(key)?.id),
        StatisticCategory::Killed | StatisticCategory::KilledBy => {
            i32::from(EntityType::from_name(key)?.id)
        }
        StatisticCategory::Custom => (0..256).find(|id| {
            CustomStatistic::from_i32(*id).is_some_and(|stat| custom_statistic_key(stat) == key)
        })?,
    };
    Some((category, id))
}

/// Vanilla `Stat.buildName`: the scoreboard criterion that follows a statistic, such as
/// `minecraft.mined:minecraft.stone`.
#[must_use]
pub fn statistic_criterion(category: StatisticCategory, stat: i32) -> Option<String> {
    let kind = match category {
        StatisticCategory::Mined => "mined",
        StatisticCategory::Crafted => "crafted",
        StatisticCategory::Used => "used",
        StatisticCategory::Broken => "broken",
        StatisticCategory::PickedUp => "picked_up",
        StatisticCategory::Dropped => "dropped",
        StatisticCategory::Killed => "killed",
        StatisticCategory::KilledBy => "killed_by",
        StatisticCategory::Custom => "custom",
    };
    let id = u16::try_from(stat).ok();
    let name = match category {
        StatisticCategory::Mined => Block::from_id(BlockId::new(id?)?).name.to_string(),
        StatisticCategory::Crafted
        | StatisticCategory::Used
        | StatisticCategory::Broken
        | StatisticCategory::PickedUp
        | StatisticCategory::Dropped => Item::from_id(id?)?.registry_key.to_string(),
        StatisticCategory::Killed | StatisticCategory::KilledBy => {
            EntityType::from_raw(id?)?.resource_name.to_string()
        }
        StatisticCategory::Custom => custom_statistic_key(CustomStatistic::from_i32(stat)?),
    };
    Some(if name.contains(':') {
        format!("minecraft.{kind}:{}", name.replace(':', "."))
    } else {
        format!("minecraft.{kind}:minecraft.{name}")
    })
}

/// Vanilla `Identifier.bySeparator(name, '.')`.
#[must_use]
pub fn by_separator(name: &str) -> String {
    match name.split_once('.') {
        Some(("", path)) => format!("minecraft:{path}"),
        Some((namespace, path)) => format!("{namespace}:{path}"),
        None => format!("minecraft:{name}"),
    }
}

/// The registry name of a custom statistic: `PlayTime` is `play_time`.
fn custom_statistic_key(stat: CustomStatistic) -> String {
    let name = format!("{stat:?}");
    let mut key = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            key.push('_');
        }
        key.push(c.to_ascii_lowercase());
    }
    key
}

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

    pub fn write_nbt(&self, nbt: &mut NbtCompound) {
        let mut stats_compound = NbtCompound::new();
        for ((category, stat), value) in &self.stats {
            stats_compound.put_int(&format!("{category}:{stat}"), *value);
        }
        nbt.put_compound("Statistics", stats_compound);
    }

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
