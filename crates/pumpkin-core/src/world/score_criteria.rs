//! Vanilla `ObjectiveCriteria` and `Scoreboard.forAllObjectives`: the criteria an objective can
//! have, and the scores that follow what happens in the game.

use std::collections::HashMap;
use std::sync::{LazyLock, PoisonError};

use pumpkin_data::entity::EntityType;
use pumpkin_data::item::Item;
use pumpkin_data::statistic::{CustomStatistic, StatisticCategory};
use pumpkin_data::{Block, BlockId};
use pumpkin_util::text::color::NamedColor;

use crate::entity::EntityBase;

/// The criteria without a statistic, apart from the ones per team colour.
const CUSTOM_CRITERIA: [&str; 11] = [
    "dummy",
    "trigger",
    "deathCount",
    "playerKillCount",
    "totalKillCount",
    "health",
    "food",
    "air",
    "armor",
    "xp",
    "level",
];
const TEAM_KILL: &str = "teamkill.";
const KILLED_BY_TEAM: &str = "killedByTeam.";

/// Vanilla `TeamColor`.
const ALL_COLORS: [NamedColor; 16] = [
    NamedColor::Black,
    NamedColor::DarkBlue,
    NamedColor::DarkGreen,
    NamedColor::DarkAqua,
    NamedColor::DarkRed,
    NamedColor::DarkPurple,
    NamedColor::Gold,
    NamedColor::Gray,
    NamedColor::DarkGray,
    NamedColor::Blue,
    NamedColor::Green,
    NamedColor::Aqua,
    NamedColor::Red,
    NamedColor::LightPurple,
    NamedColor::Yellow,
    NamedColor::White,
];

/// Vanilla `BuiltInRegistries.STAT_TYPE`.
pub const STAT_TYPES: [(StatisticCategory, &str); 9] = [
    (StatisticCategory::Mined, "mined"),
    (StatisticCategory::Crafted, "crafted"),
    (StatisticCategory::Used, "used"),
    (StatisticCategory::Broken, "broken"),
    (StatisticCategory::PickedUp, "picked_up"),
    (StatisticCategory::Dropped, "dropped"),
    (StatisticCategory::Killed, "killed"),
    (StatisticCategory::KilledBy, "killed_by"),
    (StatisticCategory::Custom, "custom"),
];

static CUSTOM_STATS: LazyLock<HashMap<String, CustomStatistic>> = LazyLock::new(|| {
    (0..)
        .map_while(CustomStatistic::from_i32)
        .map(|stat| (snake_case(&format!("{stat:?}")), stat))
        .collect()
});

fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The number of a statistic by its registry name, without the namespace.
#[must_use]
pub fn stat_id(category: StatisticCategory, key: &str) -> Option<i32> {
    Some(match category {
        StatisticCategory::Mined => i32::from(Block::from_registry_key(key)?.id.as_u16()),
        StatisticCategory::Crafted
        | StatisticCategory::Used
        | StatisticCategory::Broken
        | StatisticCategory::PickedUp
        | StatisticCategory::Dropped => i32::from(Item::from_registry_key(key)?.id),
        StatisticCategory::Killed | StatisticCategory::KilledBy => {
            i32::from(EntityType::from_name(key)?.id)
        }
        StatisticCategory::Custom => *CUSTOM_STATS.get(key)? as i32,
    })
}

/// The registry name of a statistic, without vanilla's namespace: the reverse of [`stat_id`].
#[must_use]
pub fn stat_key(category: StatisticCategory, stat: i32) -> Option<String> {
    Some(match category {
        StatisticCategory::Mined => Block::from_id(BlockId::new(u16::try_from(stat).ok()?)?)
            .name
            .to_string(),
        StatisticCategory::Crafted
        | StatisticCategory::Used
        | StatisticCategory::Broken
        | StatisticCategory::PickedUp
        | StatisticCategory::Dropped => Item::from_id(u16::try_from(stat).ok()?)?
            .registry_key
            .to_string(),
        StatisticCategory::Killed | StatisticCategory::KilledBy => {
            EntityType::from_raw(u16::try_from(stat).ok()?)?
                .resource_name
                .to_string()
        }
        StatisticCategory::Custom => snake_case(&format!("{:?}", CustomStatistic::from_i32(stat)?)),
    })
}

/// The path of an id written with a `.` for its `:` (vanilla `Identifier.bySeparator`), if it is
/// one of vanilla's.
fn vanilla_path(id: &str) -> Option<&str> {
    match id.split_once('.') {
        Some(("minecraft" | "", path)) => Some(path),
        Some(_) => None,
        None => Some(id),
    }
}

/// The statistic a criterion like `minecraft.mined:minecraft.stone` follows.
#[must_use]
pub fn stat_of(criterion: &str) -> Option<(StatisticCategory, i32)> {
    let (category, key) = split_stat(criterion)?;
    Some((category, stat_id(category, key)?))
}

fn split_stat(criterion: &str) -> Option<(StatisticCategory, &str)> {
    let (category, key) = criterion.split_once(':')?;
    let category = StatisticCategory::from_registry_key(vanilla_path(category)?)?;
    Some((category, vanilla_path(key)?))
}

/// Vanilla `ObjectiveCriteria.byName`: the full name of the criterion written as `name`.
#[must_use]
pub fn by_name(name: &str) -> Option<String> {
    let is_custom = CUSTOM_CRITERIA.contains(&name)
        || [TEAM_KILL, KILLED_BY_TEAM].iter().any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|color| NamedColor::try_from(color).is_ok())
        });
    if is_custom {
        return Some(name.to_string());
    }
    let (category, key) = split_stat(name)?;
    stat_id(category, key)?;
    let (_, category) = STAT_TYPES.iter().find(|(other, _)| *other == category)?;
    Some(format!("minecraft.{category}:minecraft.{key}"))
}

/// Every criterion, for the suggestions of `/scoreboard objectives add`.
#[must_use]
pub fn names() -> Vec<String> {
    let mut names: Vec<String> = CUSTOM_CRITERIA.iter().map(ToString::to_string).collect();
    for color in ALL_COLORS {
        names.push(format!("{TEAM_KILL}{}", color.name()));
        names.push(format!("{KILLED_BY_TEAM}{}", color.name()));
    }
    for (category, category_name) in STAT_TYPES {
        let mut add = |key: &str| {
            names.push(format!("minecraft.{category_name}:minecraft.{key}"));
        };
        match category {
            StatisticCategory::Mined => {
                (0..BlockId::COUNT)
                    .filter_map(BlockId::new_vanilla)
                    .for_each(|id| add(Block::from_id(id).name));
            }
            StatisticCategory::Crafted
            | StatisticCategory::Used
            | StatisticCategory::Broken
            | StatisticCategory::PickedUp
            | StatisticCategory::Dropped => {
                (0..)
                    .map_while(Item::from_id)
                    .for_each(|item| add(item.registry_key));
            }
            StatisticCategory::Killed | StatisticCategory::KilledBy => {
                (0..)
                    .map_while(EntityType::from_raw)
                    .for_each(|entity_type| add(entity_type.resource_name));
            }
            StatisticCategory::Custom => CUSTOM_STATS.keys().for_each(|key| add(key)),
        }
    }
    names
}

/// Vanilla `Scoreboard.forAllObjectives`: gives `holder` the score `change` makes of its current
/// one in every objective whose criterion `matches`.
pub fn update_scores(
    holder: &dyn EntityBase,
    matches: impl Fn(&str) -> bool,
    change: impl Fn(i32) -> i32,
) {
    let world = holder.get_entity().world.load();
    let mut names = Vec::new();
    let mut shows_name = false;
    for objective in world
        .scoreboard
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_objectives()
        .values()
        .filter(|objective| matches(&objective.criterion))
    {
        shows_name |= objective.display_auto_update;
        names.push(objective.name.clone());
    }
    if names.is_empty() {
        return;
    }
    // Reads the scoreboard itself, for the team.
    let display_name = shows_name.then(|| holder.get_display_name());
    let holder = holder.get_scoreboard_name();
    let mut scoreboard = world
        .scoreboard
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    for objective in names {
        let value = change(scoreboard.get_score_value(&holder, &objective).unwrap_or(0));
        scoreboard.set_score(
            world.as_ref(),
            holder.clone(),
            objective,
            value,
            display_name.as_ref(),
        );
    }
}

/// The scoreboard side of vanilla `ServerPlayer.awardKillScore`.
pub fn on_player_kill(killer: &dyn EntityBase, victim: &dyn EntityBase) {
    let killed_player = victim.get_player().is_some();
    update_scores(
        killer,
        |criterion| {
            criterion == "totalKillCount" || killed_player && criterion == "playerKillCount"
        },
        |score| score.wrapping_add(1),
    );
    team_kill(killer, victim, TEAM_KILL);
    team_kill(victim, killer, KILLED_BY_TEAM);
}

/// Vanilla `handleTeamKill`: a point for `source`, by the team colour of `target`.
fn team_kill(source: &dyn EntityBase, target: &dyn EntityBase, prefix: &str) {
    let color = target
        .get_entity()
        .world
        .load()
        .scoreboard
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_entity_team(&target.get_scoreboard_name())
        .and_then(|team| team.color);
    if let Some(color) = color {
        update_scores(
            source,
            |criterion| criterion.strip_prefix(prefix) == Some(color.name()),
            |score| score.wrapping_add(1),
        );
    }
}

/// The values the criteria that follow a player's state had last (vanilla
/// `ServerPlayer.lastRecorded…`), in the order of [`STATE_CRITERIA`].
#[derive(Default)]
pub struct RecordedState([Option<i32>; 6]);

const STATE_CRITERIA: [&str; 6] = ["health", "food", "air", "armor", "xp", "level"];

impl RecordedState {
    /// Records `state` and returns the criteria whose value changed.
    pub fn record(&mut self, state: [i32; 6]) -> Vec<(&'static str, i32)> {
        let mut changed = Vec::new();
        for ((criterion, old), new) in STATE_CRITERIA.into_iter().zip(&mut self.0).zip(state) {
            if old.replace(new) != Some(new) {
                changed.push((criterion, new));
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn criteria_are_known_by_their_vanilla_names() {
        assert_eq!(by_name("dummy").as_deref(), Some("dummy"));
        assert_eq!(by_name("teamkill.red").as_deref(), Some("teamkill.red"));
        assert_eq!(
            by_name("mined:stone").as_deref(),
            Some("minecraft.mined:minecraft.stone")
        );
        assert_eq!(
            by_name("minecraft.custom:minecraft.jump").as_deref(),
            Some("minecraft.custom:minecraft.jump")
        );
        for unknown in [
            "nonsense",
            "teamkill.nonsense",
            "minecraft.mined:minecraft.nope",
        ] {
            assert_eq!(by_name(unknown), None, "{unknown}");
        }
        assert_eq!(
            stat_of("minecraft.custom:minecraft.walk_one_cm"),
            Some((StatisticCategory::Custom, CustomStatistic::WalkOneCm as i32))
        );
    }

    #[test]
    fn every_suggested_criterion_exists() {
        for name in names() {
            assert_eq!(by_name(&name).as_deref(), Some(name.as_str()));
        }
    }

    #[test]
    fn only_a_changed_state_is_reported() {
        let mut recorded = RecordedState::default();
        assert_eq!(recorded.record([20, 20, 300, 0, 0, 0]).len(), 6);
        assert_eq!(
            recorded.record([19, 20, 300, 0, 0, 0]),
            vec![("health", 19)]
        );
        assert!(recorded.record([19, 20, 300, 0, 0, 0]).is_empty());
    }
}
