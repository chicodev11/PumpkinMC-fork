pub mod predicate;
pub mod trigger;
mod visibility_evaluator;

use crate::data::advancement_data::AdvancementManager;
use crate::entity::EntityBase;
use crate::entity::player::Player;
use indexmap::IndexMap;
use pumpkin_data::advancement_data::advancement_tree;
use pumpkin_data::advancement_data::{
    AdvancementCriterion, AdvancementNode, AdvancementProgressData, AdvancementRequirement,
    AdvancementReward, Criteria,
};
use pumpkin_data::{ADVANCEMENT_TREE, Advancement, translation};
use pumpkin_protocol::bedrock::server::text::SText;
use pumpkin_protocol::java::client::play::{
    CSelectAdvancementsTab, CSystemChatMessage, CUpdateAdvancements,
};
use pumpkin_util::identifier::Identifier;
use pumpkin_util::text::TextComponent;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::to_string_pretty;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::read;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::error;
use uuid::Uuid;

#[derive(Clone, Debug, Default)]
pub struct CriterionProgress(pub Option<SystemTime>);

impl CriterionProgress {
    pub fn grant(&mut self) {
        self.0 = Some(SystemTime::now());
    }

    pub const fn revoke(&mut self) {
        self.0 = None;
    }

    #[must_use]
    pub const fn is_done(&self) -> bool {
        self.0.is_some()
    }
}

/// Represents the progress of a given advancement for a player.
///
/// Tracks whether the advancement has been fully completed. In the future,
/// this will also track specific criteria progress.
#[derive(Debug, Clone, Default)]
pub struct AdvancementProgress {
    /// Indicates the different progress of all criteria currently only a boolean
    pub criteria: HashMap<Arc<str>, CriterionProgress>,
    /// The Requirement for the Advancement to be mark as complete
    pub requirements: AdvancementRequirement,
}

impl AdvancementProgress {
    /// Returns `true` if the advancement is done.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.requirements.test(|s| self.is_criterion_done(s))
    }

    /// Check if a criterion his mark has complete
    pub fn is_criterion_done(&self, criterion: &str) -> bool {
        self.criteria
            .get(criterion)
            .is_some_and(CriterionProgress::is_done)
    }

    /// Returns `true` if the advancement has any progress. Currently just returns if it is fully complete.
    #[must_use]
    pub fn has_progress(&self) -> bool {
        for value in self.criteria.values() {
            if value.is_done() {
                return true;
            }
        }
        false
    }

    pub fn grant_progress(&mut self, name: &str) -> bool {
        if let Some(value) = self.criteria.get_mut(name)
            && !value.is_done()
        {
            value.grant();
            true
        } else {
            false
        }
    }

    pub fn revoke_progress(&mut self, name: &str) -> bool {
        if let Some(value) = self.criteria.get_mut(name)
            && value.is_done()
        {
            value.revoke();
            true
        } else {
            false
        }
    }

    pub fn update(&mut self, requirements: AdvancementRequirement) {
        let names = requirements.names();
        self.criteria.retain(|key, _criterion| names.contains(key));
        for name in names {
            self.criteria.entry(name).or_default();
        }
        self.requirements = requirements;
    }

    #[inline]
    pub fn get_remaining_criteria(&self) -> impl Iterator<Item = Arc<str>> {
        self.criteria
            .iter()
            .filter(|&(_id, criterion)| !criterion.is_done())
            .map(|(id, _criterion)| id.clone())
    }

    #[inline]
    pub fn get_completed_criteria(&self) -> impl Iterator<Item = Arc<str>> {
        self.criteria
            .iter()
            .filter(|&(_id, criterion)| criterion.is_done())
            .map(|(id, _criterion)| id.clone())
    }
}

/// Vanilla `AdvancementProgress.OBTAINED_TIME_FORMAT`: `yyyy-MM-dd HH:mm:ss Z`.
const OBTAINED_TIME_FORMAT: &[time::format_description::BorrowedFormatItem<'_>] = time::macros::format_description!(
    "[year]-[month]-[day] [hour]:[minute]:[second] [offset_hour sign:mandatory][offset_minute]"
);

impl Serialize for CriterionProgress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Some(obtained) = self.0 else {
            return serializer.serialize_none();
        };
        let text = time::OffsetDateTime::from(obtained)
            .format(OBTAINED_TIME_FORMAT)
            .map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&text)
    }
}

impl<'de> Deserialize<'de> for CriterionProgress {
    /// Reads vanilla's date, or the time as older versions of this server wrote it.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Obtained {
            Date(String),
            Time(Option<SystemTime>),
        }
        match Obtained::deserialize(deserializer)? {
            Obtained::Date(date) => time::OffsetDateTime::parse(&date, OBTAINED_TIME_FORMAT)
                .map(|time| Self(Some(time.into())))
                .map_err(serde::de::Error::custom),
            Obtained::Time(time) => Ok(Self(time)),
        }
    }
}

/// Vanilla `AdvancementProgress.CODEC`: the completed criteria and whether that is all of them.
impl Serialize for AdvancementProgress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let criteria: BTreeMap<&Arc<str>, &CriterionProgress> = self
            .criteria
            .iter()
            .filter(|(_key, criterion)| criterion.is_done())
            .collect();
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("criteria", &criteria)?;
        map.serialize_entry("done", &self.is_done())?;
        map.end()
    }
}

impl<'de> Deserialize<'de> for AdvancementProgress {
    /// Reads vanilla's form, or only the map of criteria that older versions of this server wrote.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = serde_json::Map::deserialize(deserializer)?;
        let criteria = if fields.contains_key("criteria") || fields.contains_key("done") {
            fields.remove("criteria").unwrap_or_default()
        } else {
            serde_json::Value::Object(fields)
        };
        let criteria = Option::deserialize(criteria)
            .map_err(serde::de::Error::custom)?
            .unwrap_or_default();
        Ok(Self {
            criteria,
            requirements: AdvancementRequirement::default(),
        })
    }
}

#[derive(Clone, Default)]
pub struct AdvancementProgressMap {
    pub map: IndexMap<&'static Advancement, AdvancementProgress>,
}

impl AdvancementProgressMap {
    /// Gets a mutable reference to the current progress for a given advancement. Creates the state entry if missing.
    pub fn get_mut_or_start_progress(
        &mut self,
        advancement: &'static Advancement,
    ) -> &mut AdvancementProgress {
        self.map.entry(advancement).or_insert_with(|| {
            let mut progress = AdvancementProgress::default();
            progress.update(AdvancementRequirement::from_const(advancement.requirements));
            progress
        })
    }

    #[inline]
    pub fn clear(&mut self) {
        self.map.clear();
    }

    #[inline]
    pub fn insert(&mut self, advancement: &'static Advancement, progress: AdvancementProgress) {
        self.map.insert(advancement, progress);
    }

    #[must_use]
    #[inline]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    #[must_use]
    #[inline]
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// An active listener for an incomplete advancement criterion.
#[derive(Clone)]
pub struct ActiveCriterionListener {
    pub advancement: &'static Advancement,
    pub criterion: &'static str,
    pub conditions: Arc<predicate::CriterionConditions>,
    /// The criterion's `player` condition from a datapack (vanilla `ContextAwarePredicate`),
    /// tested with the player as `this` at their position whenever the trigger fires.
    pub player: Option<Arc<serde_json::Value>>,
}

impl std::fmt::Debug for ActiveCriterionListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActiveCriterionListener")
            .field("advancement", &self.advancement.id)
            .field("criterion", &self.criterion)
            .field("conditions", &self.conditions)
            .field("player", &self.player)
            .finish()
    }
}

/// A vanilla criterion parsed from its JSON like a datapack's: its conditions and its `player`
/// condition.
type ParsedCriterion = (
    Arc<predicate::CriterionConditions>,
    Option<Arc<serde_json::Value>>,
);

fn parse_vanilla_criterion(criterion: &AdvancementCriterion) -> ParsedCriterion {
    let player = serde_json::from_str::<serde_json::Value>(criterion.conditions_json)
        .ok()
        .and_then(|conditions| conditions.get("player").cloned())
        .map(Arc::new);
    (
        Arc::new(predicate::CriterionConditions::parse(
            criterion.trigger,
            criterion.conditions_json,
        )),
        player,
    )
}

static VANILLA_CONDITIONS_CACHE: std::sync::LazyLock<
    HashMap<(&'static Advancement, &'static str), ParsedCriterion>,
> = std::sync::LazyLock::new(|| {
    let mut map = HashMap::new();
    for node in &ADVANCEMENT_TREE.nodes_vector {
        for crit in node.value.criteria_definitions {
            map.insert((node.value, crit.name), parse_vanilla_criterion(crit));
        }
    }
    map
});

/// Parsed criteria conditions of datapack advancements, by (advancement id, criterion name).
pub type DatapackConditions = HashMap<(String, String), Arc<predicate::CriterionConditions>>;

static DATAPACK_CONDITIONS: std::sync::LazyLock<std::sync::RwLock<DatapackConditions>> =
    std::sync::LazyLock::new(|| std::sync::RwLock::new(HashMap::new()));

/// Sets the criteria conditions of the datapack advancements (on every datapack load).
pub fn set_datapack_conditions(conditions: DatapackConditions) {
    *DATAPACK_CONDITIONS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = conditions;
}

/// The `player` conditions of datapack criteria, by (advancement id, criterion name).
pub type DatapackPlayerConditions = HashMap<(String, String), Arc<serde_json::Value>>;

static DATAPACK_PLAYER_CONDITIONS: std::sync::LazyLock<
    std::sync::RwLock<DatapackPlayerConditions>,
> = std::sync::LazyLock::new(|| std::sync::RwLock::new(HashMap::new()));

/// Sets the `player` conditions of the datapack advancements (on every datapack load).
pub fn set_datapack_player_conditions(conditions: DatapackPlayerConditions) {
    *DATAPACK_PLAYER_CONDITIONS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = conditions;
}

/// A criterion's `player` condition: a datapack's (when it defines the advancement), else
/// vanilla's.
fn player_condition(
    advancement: &'static Advancement,
    criterion: &'static AdvancementCriterion,
) -> Option<Arc<serde_json::Value>> {
    let datapack = DATAPACK_CONDITIONS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let from_datapack = !datapack.is_empty()
        && datapack.contains_key(&(advancement.id.to_string(), criterion.name.to_string()));
    drop(datapack);
    if from_datapack {
        return DATAPACK_PLAYER_CONDITIONS
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&(advancement.id.to_string(), criterion.name.to_string()))
            .cloned();
    }
    VANILLA_CONDITIONS_CACHE
        .get(&(advancement, criterion.name))
        .map_or_else(
            || parse_vanilla_criterion(criterion).1,
            |(_, player)| player.clone(),
        )
}

/// The conditions a criterion's listener tests: a datapack's (which may override a vanilla
/// advancement with the same id), else vanilla's.
fn criterion_conditions(
    advancement: &'static Advancement,
    criterion: &'static AdvancementCriterion,
) -> Arc<predicate::CriterionConditions> {
    let datapack = DATAPACK_CONDITIONS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !datapack.is_empty()
        && let Some(conditions) =
            datapack.get(&(advancement.id.to_string(), criterion.name.to_string()))
    {
        return conditions.clone();
    }
    drop(datapack);
    VANILLA_CONDITIONS_CACHE
        .get(&(advancement, criterion.name))
        .map_or_else(
            || parse_vanilla_criterion(criterion).0,
            |(conditions, _)| conditions.clone(),
        )
}

/// Manages a player's collection of advancements.
///
/// This handles saving, loading, and tracking the state of granted / revoked advancements.
pub struct PlayerAdvancement {
    pub progress: AdvancementProgressMap,
    pub is_first_packet: bool,
    pub roots_to_update: HashSet<&'static AdvancementNode>,
    pub visible: HashSet<&'static Advancement>,
    pub progress_changed: HashSet<&'static Advancement>,
    pub manager: Arc<AdvancementManager>,
    pub path: PathBuf,
    pub last_selected_tab: Option<&'static Advancement>,
    /// A weak reference to the player who owns these advancements.
    pub player: Weak<Player>,
    /// Active criteria listeners keyed by trigger identifier (e.g. `minecraft:inventory_changed`).
    /// Shared so a trigger can test them outside the advancement lock; changed copy-on-write.
    pub active_listeners: HashMap<&'static str, Arc<Vec<ActiveCriterionListener>>>,
    /// Saved progress of advancements not in the tree (a plugin advancement not registered
    /// yet, or removed): kept and written back, and taken up again once it is registered.
    pub unknown_progress: HashMap<String, AdvancementProgress>,
}

/// The state changes produced by awarding an advancement criterion.
///
/// Completion side effects are deliberately deferred until after the caller releases the
/// player's advancement lock.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[must_use]
pub struct AdvancementAward {
    awarded: bool,
    completed: bool,
}

impl AdvancementAward {
    #[must_use]
    pub const fn awarded(self) -> bool {
        self.awarded
    }

    pub const fn combine(self, other: Self) -> Self {
        Self {
            awarded: self.awarded || other.awarded,
            completed: self.completed || other.completed,
        }
    }
}

/// Errors that can occur when saving or loading advancement data.
#[derive(Debug, thiserror::Error)]
pub enum AdvancementDataError {
    #[error("IO error: {0}")]
    Io(std::io::Error),
    #[error("JSON error: {0}")]
    Json(serde_json::Error),
}

impl PlayerAdvancement {
    /// Creates a new instance of `PlayerAdvancement`.
    #[must_use]
    pub fn new(manager: Arc<AdvancementManager>, uuid: Uuid) -> Self {
        let mut pa = Self {
            progress: AdvancementProgressMap::default(),
            path: manager.advancement_path.join(format!("{uuid}.json")),
            manager,
            player: Weak::new(),
            is_first_packet: true,
            roots_to_update: HashSet::default(),
            visible: HashSet::default(),
            progress_changed: HashSet::default(),
            last_selected_tab: None,
            active_listeners: HashMap::default(),
            unknown_progress: HashMap::default(),
        };
        pa.register_all_listeners();
        pa
    }

    /// Associates the `PlayerAdvancement` data with the given player.
    pub fn set_player(&mut self, player: &Arc<Player>) {
        self.player = Arc::downgrade(player);
    }

    /// Registers active listeners for all incomplete criteria across all advancements.
    pub fn register_all_listeners(&mut self) {
        self.active_listeners.clear();
        for node in &advancement_tree().nodes_vector {
            self.register_listeners(node.value);
        }
    }

    /// Registers listeners for any incomplete criteria of the given advancement.
    pub fn register_listeners(&mut self, advancement: &'static Advancement) {
        if !self.manager.enabled {
            return;
        }
        if let Some(progress) = self.progress.map.get(advancement) {
            if !progress.is_done() {
                for criterion_def in advancement.criteria_definitions {
                    if !progress.is_criterion_done(criterion_def.name) {
                        let conditions = criterion_conditions(advancement, criterion_def);
                        Arc::make_mut(
                            self.active_listeners
                                .entry(criterion_def.trigger)
                                .or_default(),
                        )
                        .push(ActiveCriterionListener {
                            advancement,
                            criterion: criterion_def.name,
                            conditions,
                            player: player_condition(advancement, criterion_def),
                        });
                    }
                }
            }
        } else {
            // Not in progress map means 0 criteria completed: register all criteria
            for criterion_def in advancement.criteria_definitions {
                let conditions = criterion_conditions(advancement, criterion_def);
                Arc::make_mut(
                    self.active_listeners
                        .entry(criterion_def.trigger)
                        .or_default(),
                )
                .push(ActiveCriterionListener {
                    advancement,
                    criterion: criterion_def.name,
                    conditions,
                    player: player_condition(advancement, criterion_def),
                });
            }
        }
    }

    /// Unregisters listeners for completed criteria or for a completed advancement.
    pub fn unregister_listeners(&mut self, advancement: &'static Advancement) {
        let Some(progress) = self.progress.map.get(advancement) else {
            return;
        };
        let adv_done = progress.is_done();
        for criterion_def in advancement.criteria_definitions {
            if (adv_done || progress.is_criterion_done(criterion_def.name))
                && let Some(listeners) = self.active_listeners.get_mut(criterion_def.trigger)
            {
                Arc::make_mut(listeners).retain(|l| {
                    !(l.advancement == advancement && l.criterion == criterion_def.name)
                });
            }
        }
    }

    /// Unregisters a single criterion listener for the given advancement.
    pub fn unregister_criterion_listener(
        &mut self,
        advancement: &'static Advancement,
        criterion: &str,
    ) {
        if let Some(criterion_def) = advancement.get_criterion(criterion) {
            if let Some(listeners) = self.active_listeners.get_mut(criterion_def.trigger) {
                Arc::make_mut(listeners)
                    .retain(|l| !(l.advancement == advancement && l.criterion == criterion));
            }
        } else {
            for listeners in self.active_listeners.values_mut() {
                Arc::make_mut(listeners)
                    .retain(|l| !(l.advancement == advancement && l.criterion == criterion));
            }
        }
    }

    /// Returns whether advancement saving is enabled for this player.
    #[must_use]
    #[inline]
    pub fn is_save_enabled(&self) -> bool {
        self.manager.save_enabled
    }

    ///reload the advancements from the file
    pub fn reload(&mut self) -> Result<(), AdvancementDataError> {
        self.active_listeners.clear();
        self.progress.clear();
        self.unknown_progress.clear();
        self.visible.clear();
        self.roots_to_update.clear();
        self.progress_changed.clear();
        self.is_first_packet = true;
        self.last_selected_tab = None;
        self.load()
    }

    /// Saves the player's advancement progress to disk as JSON.
    pub async fn save(&self) -> Result<(), AdvancementDataError> {
        if !self.is_save_enabled() {
            return Ok(());
        }
        let json = to_string_pretty(self).map_err(AdvancementDataError::Json)?;
        let Some(parent) = self.path.parent() else {
            return Ok(());
        };
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            error!("Failed to create player advancement directory : {e}");
            return Err(AdvancementDataError::Io(e));
        }
        tokio::fs::write(&self.path, json)
            .await
            .map_err(AdvancementDataError::Io)?;
        Ok(())
    }

    /// Loads the player's advancement progress from disk.
    pub fn load(&mut self) -> Result<(), AdvancementDataError> {
        if !self.path.exists() || !self.is_save_enabled() {
            self.register_all_listeners();
            return Ok(());
        }

        let json = read(&self.path).map_err(AdvancementDataError::Io)?;

        let loaded_data: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&json).map_err(AdvancementDataError::Json)?;

        self.progress.clear();
        self.unknown_progress.clear();
        for (advancement_id, progress) in loaded_data {
            if advancement_id == "DataVersion" {
                continue;
            }
            let mut progress = match serde_json::from_value::<AdvancementProgress>(progress) {
                Ok(progress) => progress,
                Err(e) => {
                    error!(
                        "Couldn't parse the progress of advancement {advancement_id} in {}: {e}",
                        self.path.display()
                    );
                    continue;
                }
            };
            if let Some(advancement_ref) =
                pumpkin_data::advancement_data::find_advancement(&advancement_id)
            {
                progress.update(AdvancementRequirement::from_const(
                    advancement_ref.requirements,
                ));
                self.progress.insert(advancement_ref, progress);
                self.progress_changed.insert(advancement_ref);
                self.mark_for_visibility_update(advancement_ref);
            } else {
                tracing::debug!("Keeping progress of unknown advancement {advancement_id}");
                self.unknown_progress.insert(advancement_id, progress);
            }
        }
        self.register_all_listeners();
        Ok(())
    }

    fn mark_for_visibility_update(&mut self, advancement: &'static Advancement) {
        let node = advancement_tree().get_node_from_id(&advancement.id);
        if let Some(node) = node {
            self.roots_to_update.insert(node.root());
        }
    }

    fn update_tree_visibility(
        &mut self,
        root: &AdvancementNode,
        added: &mut Vec<&'static Advancement>,
        removed: &mut Vec<Identifier>,
    ) {
        visibility_evaluator::evaluate_visibility(
            root,
            self,
            &mut |player_advancement, node| {
                player_advancement
                    .progress
                    .get_mut_or_start_progress(node.value)
                    .is_done()
            },
            &mut move |player_advancement, node, should_be_visible| {
                let advancement = node.value;
                if should_be_visible {
                    if player_advancement.visible.insert(advancement) {
                        added.push(advancement);
                        if player_advancement.progress.map.contains_key(advancement) {
                            player_advancement.progress_changed.insert(advancement);
                        }
                    }
                } else if player_advancement.visible.remove(advancement) {
                    removed.push(advancement.id.clone());
                }
            },
        );
    }

    /// Flushes any pending advancement state down to the client.
    pub fn flush_dirty(&mut self, player: &Player, show_advancement: bool) {
        if !self.manager.enabled {
            return;
        }
        if self.is_first_packet
            || !self.roots_to_update.is_empty()
            || !self.progress_changed.is_empty()
        {
            let mut progress: HashMap<Identifier, &AdvancementProgress> = HashMap::new();
            let mut added: Vec<&Advancement> = Vec::new();
            let mut removed: Vec<Identifier> = Vec::new();
            for root in self.roots_to_update.clone() {
                self.update_tree_visibility(root, &mut added, &mut removed);
            }
            self.roots_to_update.clear();
            for advancement in &self.progress_changed {
                if self.visible.contains(advancement) {
                    progress.insert(advancement.id.clone(), &self.progress.map[advancement]);
                }
            }
            self.progress_changed.clear();
            if !progress.is_empty() || !added.is_empty() || !removed.is_empty() {
                let parsed_progress: Vec<AdvancementProgressData> = progress
                    .into_iter()
                    .map(|(key, val)| AdvancementProgressData {
                        id: key,
                        progress: val
                            .criteria
                            .iter()
                            .map(|(key, val)| Criteria {
                                criterion_id: key.clone(),
                                achieve_date: val.0.map(|time| {
                                    time.duration_since(UNIX_EPOCH)
                                        .map_or(0, |d| d.as_millis() as i64)
                                }),
                            })
                            .collect(),
                    })
                    .collect();
                player.try_send_client_packet(&CUpdateAdvancements::new(
                    self.is_first_packet,
                    added,
                    parsed_progress,
                    removed,
                    show_advancement,
                ));
            }
        }
        self.is_first_packet = false;
    }

    /// Grants the rewards (like experience) associated with completing an advancement.
    /// Vanilla `AdvancementRewards.grant`: experience, the loot tables, the reward recipes
    /// (`awardRecipesByKey`), then the function. This is how players learn most recipes:
    /// each `recipes/*` advancement completes on its `inventory_changed` criterion and
    /// rewards its recipe.
    pub fn grant_reward(player: &Arc<Player>, reward: &'static AdvancementReward) {
        player.add_experience_points(reward.experience);
        if !reward.loot.is_empty() {
            Self::grant_loot(player, reward.loot);
        }
        if !reward.recipes.is_empty() {
            player.award_recipes_by_id(reward.recipes);
        }
        if let Some(function) = reward.function
            && let Some(server) = player.world().server.upgrade()
        {
            // Vanilla runs it as the player, output suppressed, at permission level 2
            // (`withPermission(GAMEMASTER)`): the console source capped at level 2.
            let player_source = player.get_command_source(&server);
            let mut source = crate::command::CommandSender::Console
                .into_source(&server)
                .with_maximum_permission(pumpkin_util::permission::PermissionLvl::Two)
                .with_silent();
            source.world = player_source.world;
            source.entity = player_source.entity;
            source.position = player_source.position;
            source.rotation = player_source.rotation;
            source.name = player_source.name;
            source.display_name = player_source.display_name;
            let _ = server
                .datapack_manager
                .execute_function(&server, &source, function);
        }
    }

    /// The loot part of vanilla `AdvancementRewards.grant`: each table is rolled with the
    /// player as `this_entity` at their position; what fits goes into the inventory with the
    /// pickup sound, what does not drops at once pickable by them only.
    fn grant_loot(player: &Arc<Player>, loot: &[&str]) {
        let world = player.world();
        let position = player.position();
        for key in loot {
            let Some(table) = world.get_loot_table(key) else {
                continue;
            };
            let params = crate::world::loot::LootContextParameters {
                world: Some(&world),
                position: Some(position),
                this_entity: Some(player.as_ref() as &dyn crate::entity::EntityBase),
                ..Default::default()
            };
            let items = crate::world::loot::generate_loot_from_handle(
                &table,
                rand::random::<i64>(),
                &params,
            );
            for mut stack in items {
                if player.add_item(&mut stack) {
                    let pitch = ((rand::random::<f32>() - rand::random::<f32>()) * 0.7 + 1.0) * 2.0;
                    world.play_sound_fine(
                        pumpkin_data::sound::Sound::EntityItemPickup,
                        pumpkin_data::sound::SoundCategory::Players,
                        &position,
                        0.2,
                        pitch,
                    );
                } else {
                    let item = player.spawn_dropped_item(stack);
                    item.set_pickup_delay(0);
                    item.set_target(Some(player.get_entity().entity_uuid));
                }
            }
        }
    }

    /// Records a criterion award while the player's advancement state is locked.
    ///
    /// Call [`Self::finish_award`] after releasing the lock so completion events and rewards can
    /// safely re-enter advancement APIs.
    pub fn award(
        &mut self,
        advancement: &'static Advancement,
        criterion: &str,
    ) -> AdvancementAward {
        let mut result = AdvancementAward::default();
        if !self.manager.enabled {
            return result;
        }
        let (granted, now_done) = {
            let progress = self.progress.get_mut_or_start_progress(advancement);
            let was_done = progress.is_done();
            let granted = progress.grant_progress(criterion);
            let now_done = !was_done && progress.is_done();
            (granted, now_done)
        };

        if granted {
            self.unregister_criterion_listener(advancement, criterion);
            result.awarded = true;
            self.progress_changed.insert(advancement);
            if now_done {
                result.completed = true;
                self.unregister_listeners(advancement);
            }
        }
        if now_done {
            self.mark_for_visibility_update(advancement);
        }
        result
    }

    /// Runs the callback-producing side effects of a completed award.
    ///
    /// This must only be called after releasing the player's advancement lock.
    pub fn finish_award(
        player: &Arc<Player>,
        advancement: &'static Advancement,
        result: AdvancementAward,
    ) {
        if !result.completed {
            return;
        }

        if let Some(server) = player.world().server.upgrade() {
            let mut event =
                crate::plugin::api::events::player::player_advancement_done::PlayerAdvancementDoneEvent::new(
                    player.clone(),
                    advancement.id.to_string(),
                );
            server.plugin_manager.fire_blocking(&server, &mut event);
        }
        Self::grant_reward(player, advancement.reward);
        if let Some(display) = advancement.display
            && display.announce_to_chat
            && player
                .world()
                .level_info
                .load()
                .game_rules
                .show_advancement_messages
        {
            let player_name = player.get_display_name();
            let je_component = TextComponent::translate(
                display.frame_type.get_translation(),
                [player_name.clone(), advancement.name()],
            );
            let je_packet = CSystemChatMessage::new(&je_component, false);

            let be_packet = SText::translation(
                translation::bedrock::CHAT_TYPE_ACHIEVEMENT.to_string(),
                vec![
                    player_name.0.to_bedrock_string(),
                    display.get_title().0.to_bedrock_string(),
                ],
            );

            player.world().broadcast_editioned(&je_packet, &be_packet);
        }
    }

    /// Revokes a previously awarded advancement, clearing its progress state.
    pub fn revoke(&mut self, advancement: &'static Advancement, criterion: &str) -> bool {
        let mut result = false;
        let (revoked, became_incomplete) = {
            let progress = self.progress.get_mut_or_start_progress(advancement);
            let was_done = progress.is_done();
            let revoked = progress.revoke_progress(criterion);
            let became_incomplete = was_done && !progress.is_done();
            (revoked, became_incomplete)
        };

        if revoked {
            self.register_listeners(advancement);
            self.progress_changed.insert(advancement);
            result = true;
        }

        if became_incomplete {
            self.mark_for_visibility_update(advancement);
        }
        result
    }

    /// Takes the advancement tree in use again after plugins added or removed advancements:
    /// progress moves to the new definitions (dropped for removed ones), listeners are
    /// registered again and the next flush resends every visible advancement (a reset packet).
    pub fn refresh_tree(&mut self) {
        let tree = advancement_tree();
        let old = std::mem::take(&mut self.progress.map);
        self.progress_changed.clear();
        for (advancement, mut progress) in old {
            if let Some(node) = tree.get_node_from_id(&advancement.id) {
                progress.update(AdvancementRequirement::from_const(node.value.requirements));
                self.progress.insert(node.value, progress);
                self.progress_changed.insert(node.value);
            } else if progress.has_progress() {
                self.unknown_progress
                    .insert(advancement.id.to_string(), progress);
            }
        }
        for (id, mut progress) in std::mem::take(&mut self.unknown_progress) {
            if let Some(advancement) = pumpkin_data::advancement_data::find_advancement(&id) {
                progress.update(AdvancementRequirement::from_const(advancement.requirements));
                self.progress.insert(advancement, progress);
                self.progress_changed.insert(advancement);
            } else {
                self.unknown_progress.insert(id, progress);
            }
        }
        self.visible.clear();
        self.roots_to_update = tree
            .roots
            .iter()
            .filter_map(|idx| tree.get_node_from_idx(*idx))
            .collect();
        self.last_selected_tab = self
            .last_selected_tab
            .and_then(|tab| tree.get_node_from_id(&tab.id).map(|node| node.value));
        self.is_first_packet = true;
        self.register_all_listeners();
    }

    /// set the selected advancement tab of the player
    pub fn set_selected_tab(&mut self, advancement: Option<&'static Advancement>) {
        let old = self.last_selected_tab;
        if let Some(value) = advancement
            && value.is_root()
            && value.display.is_some()
        {
            self.last_selected_tab = advancement;
        } else {
            self.last_selected_tab = None;
        }
        if old != self.last_selected_tab
            && let Some(player) = self.player.upgrade()
        {
            let tab_id = self.last_selected_tab.map(|adv| adv.id.clone());
            player.try_send_client_packet(&CSelectAdvancementsTab::new(tab_id));
        }
    }
}

impl Serialize for PlayerAdvancement {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let filtered_map: HashMap<&'static Advancement, &AdvancementProgress> = self
            .progress
            .map
            .iter()
            .filter(|(_key, value)| value.has_progress())
            .map(|(&key, val)| (key, val))
            .collect();
        let mut map =
            serializer.serialize_map(Some(filtered_map.len() + self.unknown_progress.len() + 1))?;

        for (advancement, progress) in &filtered_map {
            map.serialize_entry(&advancement.id, progress)?;
        }
        for (id, progress) in &self.unknown_progress {
            map.serialize_entry(id, progress)?;
        }
        map.serialize_entry("DataVersion", &crate::entity::player::DATA_VERSION)?;
        map.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::advancement_data::AdvancementManager;
    use pumpkin_data::Advancement;
    use tempfile::tempdir;

    /// Every vanilla criterion parses from its JSON to a typed condition (none falls back to
    /// an unconditional `Custom`).
    #[test]
    fn vanilla_criteria_parse_from_their_json() {
        let mut mismatched = Vec::new();
        for node in &ADVANCEMENT_TREE.nodes_vector {
            for crit in node.value.criteria_definitions {
                let parsed = parse_vanilla_criterion(crit).0;
                if matches!(
                    parsed.as_ref(),
                    predicate::CriterionConditions::Custom { .. }
                ) {
                    mismatched.push(format!(
                        "{} {} {}: {parsed:?}",
                        node.value.id, crit.name, crit.trigger
                    ));
                }
            }
        }
        assert!(mismatched.is_empty(), "{}", mismatched.join("\n"));
    }

    #[test]
    fn advancement_progress() {
        let mut criteria = HashMap::new();
        criteria.insert(Arc::from("testCriteria"), CriterionProgress::default());
        criteria.insert(Arc::from("testCriteria2"), CriterionProgress::default());
        let requirements = AdvancementRequirement {
            requirements: vec![
                vec![Arc::from("testCriteria")],
                vec![Arc::from("testCriteria2")],
            ],
        };
        let mut progress = AdvancementProgress {
            criteria,
            requirements,
        };
        assert!(!progress.is_done());
        assert!(!progress.has_progress());
        progress.grant_progress("testCriteria");
        assert!(!progress.is_done());
        assert!(progress.has_progress());
        progress.grant_progress("testCriteria2");
        assert!(progress.is_done());
        assert!(progress.has_progress());
    }

    #[test]
    fn new_player_advancement() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let pa = PlayerAdvancement::new(manager, id);
        assert!(pa.is_save_enabled());
        assert!(pa.is_first_packet);
        assert!(pa.roots_to_update.is_empty());
        assert!(pa.progress.is_empty());
    }

    #[test]
    fn get_or_start_progress() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);
        let adv = Advancement::STORY_ROOT;
        let progress = pa.progress.get_mut_or_start_progress(adv);
        assert!(
            !progress.is_done(),
            "New progress should not be marked done by default"
        );
    }

    #[tokio::test]
    async fn disabled_advancements_preserve_saved_progress_and_reject_awards() {
        let temp_dir = tempdir().unwrap();
        let id = Uuid::new_v4();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let mut enabled = PlayerAdvancement::new(manager, id);
        let advancement = Advancement::STORY_ROOT;
        assert!(enabled.award(advancement, "crafting_table").completed);
        enabled.save().await.unwrap();
        let saved = std::fs::read(&enabled.path).unwrap();

        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), false, true));
        let mut disabled = PlayerAdvancement::new(manager, id);
        disabled.load().unwrap();
        disabled.register_listeners(advancement);
        assert!(disabled.active_listeners.is_empty());
        assert!(disabled.progress.is_empty());
        assert!(!disabled.award(advancement, "crafting_table").awarded);
        assert!(disabled.progress.is_empty());
        disabled.save().await.unwrap();
        assert_eq!(std::fs::read(&disabled.path).unwrap(), saved);
    }

    #[test]
    fn refresh_tree_follows_plugin_advancements() {
        use pumpkin_data::advancement_data::{
            PluginAdvancement, find_advancement, register_plugin_advancement,
            unregister_plugin_advancement,
        };
        let def = |criteria: &[&str]| PluginAdvancement {
            id: Identifier::parse("coretest:quest").unwrap(),
            parent: None,
            display: None,
            criteria: criteria.iter().map(ToString::to_string).collect(),
            requirements: Vec::new(),
            experience: 0,
            recipes: Vec::new(),
        };
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let mut pa = PlayerAdvancement::new(manager, Uuid::new_v4());

        register_plugin_advancement(def(&["a", "b"])).unwrap();
        pa.refresh_tree();
        let first = find_advancement("coretest:quest").unwrap();
        assert!(pa.award(first, "a").awarded);
        assert!(pa.is_first_packet);
        assert!(
            pa.roots_to_update
                .iter()
                .any(|root| root.value.id == first.id)
        );

        // Replaced with other criteria: the progress moves to the new definition.
        register_plugin_advancement(def(&["a", "c"])).unwrap();
        pa.refresh_tree();
        let second = find_advancement("coretest:quest").unwrap();
        assert!(!std::ptr::eq(first, second));
        let progress = pa.progress.map.get(second).unwrap();
        assert!(progress.is_criterion_done("a"));
        assert!(!progress.is_done());

        unregister_plugin_advancement(&second.id);
        pa.refresh_tree();
        assert!(pa.progress.is_empty());
        // Kept (and saved) while unregistered, taken up again when it comes back.
        assert!(pa.unknown_progress.contains_key("coretest:quest"));
        register_plugin_advancement(def(&["a", "c"])).unwrap();
        pa.refresh_tree();
        let third = find_advancement("coretest:quest").unwrap();
        assert!(pa.progress.map.get(third).unwrap().is_criterion_done("a"));
        assert!(pa.unknown_progress.is_empty());
        unregister_plugin_advancement(&third.id);
    }

    #[test]
    fn revoke_advancement() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);
        let adv = Advancement::STORY_ROOT;
        {
            let progress_mut = pa.progress.get_mut_or_start_progress(adv);
            progress_mut.grant_progress("crafting_table");
        };
        assert!(pa.progress.get_mut_or_start_progress(adv).is_done());
        pa.revoke(adv, "crafting_table");
        assert!(!pa.progress.get_mut_or_start_progress(adv).is_done());
    }

    #[tokio::test]
    async fn save_advancement_progress() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);

        // Add some advancement progress
        let adv = Advancement::STORY_ROOT;
        {
            let progress_mut = pa.progress.get_mut_or_start_progress(adv);
            progress_mut.grant_progress("crafting_table");
        };

        // Save should succeed
        assert!(pa.save().await.is_ok(), "Save should succeed");

        // File should exist
        assert!(pa.path.exists(), "Saved file should exist");

        // Content should be valid JSON
        let content = std::fs::read_to_string(&pa.path).unwrap();
        assert!(!content.is_empty(), "Saved file should not be empty");
        let saved: serde_json::Value =
            serde_json::from_str(&content).expect("Saved content should be valid JSON");
        let progress = &saved["minecraft:story/root"];
        assert_eq!(progress["done"], true);
        let date = progress["criteria"]["crafting_table"].as_str().unwrap();
        assert!(date.ends_with(" +0000"), "{date}");
        assert_eq!(saved["DataVersion"], crate::entity::player::DATA_VERSION);
    }

    #[tokio::test]
    async fn save_disabled() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, false));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);

        // Add some advancement progress
        let adv = Advancement::STORY_ROOT;
        {
            let progress_mut = pa.progress.get_mut_or_start_progress(adv);
            progress_mut.grant_progress("crafting_table");
        };

        // Save should return Ok but not actually save
        assert!(
            pa.save().await.is_ok(),
            "Save with disabled saving should return Ok"
        );
        assert!(
            !pa.path.exists(),
            "File should not be created when saving is disabled"
        );
    }

    #[tokio::test]
    async fn load_nonexistent_file() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);

        // Load from nonexistent file should return Ok (not error)
        assert!(
            pa.load().is_ok(),
            "Loading from nonexistent file should return Ok"
        );
        assert!(pa.progress.is_empty(), "Advancements should remain empty");
    }

    #[tokio::test]
    async fn load_advancement_progress() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));

        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);
        // Create a JSON file with advancement data
        let adv = Advancement::STORY_ROOT;
        let mut progress = AdvancementProgress::default();
        progress.update(AdvancementRequirement::from_const(adv.requirements));
        progress.grant_progress("crafting_table");
        let data = serde_json::json!({ adv.id.to_string():progress });
        std::fs::write(&pa.path, data.to_string()).unwrap();

        // Load the file
        assert!(pa.load().is_ok(), "Load should succeed");

        // Verify the advancement was loaded
        let loaded_progress = pa.progress.get_mut_or_start_progress(adv);
        assert!(
            loaded_progress.is_done(),
            "Loaded advancement should be marked complete"
        );
    }

    #[tokio::test]
    async fn save_load_roundtrip() {
        let temp_dir = tempdir().unwrap();

        // Create and save advancements
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager.clone(), id);

        let adv = Advancement::STORY_ROOT;
        {
            let progress_mut = pa.progress.get_mut_or_start_progress(adv);
            progress_mut.grant_progress("crafting_table");
        };

        assert!(pa.save().await.is_ok(), "Save should succeed");

        // Load the saved advancements into a new instance
        let mut pa_loaded = PlayerAdvancement::new(manager, id);
        assert!(pa_loaded.load().is_ok(), "Load should succeed");

        // Verify the loaded data matches the saved data
        let loaded_progress = pa_loaded.progress.get_mut_or_start_progress(adv);
        assert!(
            loaded_progress.is_done(),
            "Loaded progress should match saved progress"
        );
        assert_eq!(
            pa_loaded.progress.len(),
            pa.progress.len(),
            "Loaded advancements count should match"
        );
    }

    #[tokio::test]
    async fn load_invalid_advancement_id() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));

        // Create a JSON file with invalid advancement ID
        let mut criteria = HashMap::new();
        criteria.insert(Arc::from("testCriteria"), CriterionProgress::default());
        let requirements = AdvancementRequirement {
            requirements: vec![vec![Arc::from("testCriteria")]],
        };
        let progress = AdvancementProgress {
            criteria,
            requirements,
        };
        let data = serde_json::json!({
            "invalid_advancement_id_12345": progress
        });
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);
        std::fs::write(&pa.path, data.to_string()).unwrap();

        // Load should still succeed but skip the invalid entry

        assert!(
            pa.load().is_ok(),
            "Load should succeed even with invalid IDs"
        );
        assert!(
            pa.progress.is_empty(),
            "Invalid advancements should be skipped"
        );
    }

    #[tokio::test]
    async fn save_multiple_advancements() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);

        // Add multiple advancements
        let adv1 = Advancement::STORY_ROOT;
        let adv2 = Advancement::NETHER_ROOT;

        {
            let progress_mut1 = pa.progress.get_mut_or_start_progress(adv1);
            progress_mut1.grant_progress("crafting_table");
        };
        {
            let progress_mut2 = pa.progress.get_mut_or_start_progress(adv2);
            progress_mut2.grant_progress("entered_nether");
        };

        assert!(pa.save().await.is_ok(), "Save should succeed");

        // Verify both were saved
        let content = std::fs::read_to_string(&pa.path).unwrap();
        let saved_data: HashMap<String, serde_json::Value> =
            serde_json::from_str(&content).unwrap();
        assert_eq!(
            saved_data.len(),
            3,
            "Should have saved both advancements and the data version"
        );
    }

    /// Vanilla's file and the one older versions of this server wrote both load.
    #[tokio::test]
    async fn both_file_formats_load() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let adv = Advancement::STORY_ROOT;
        for (criteria, seconds) in [
            (
                serde_json::json!({
                    "criteria": {"crafting_table": "2024-01-01 09:00:00 +0900"}, "done": true
                }),
                1_704_067_200,
            ),
            (
                serde_json::json!({
                    "crafting_table": {"secs_since_epoch": 5, "nanos_since_epoch": 0}
                }),
                5,
            ),
        ] {
            let mut pa = PlayerAdvancement::new(manager.clone(), Uuid::new_v4());
            let data = serde_json::json!({ adv.id.to_string(): criteria, "DataVersion": 4000 });
            std::fs::write(&pa.path, data.to_string()).unwrap();
            pa.load().unwrap();
            let progress = pa.progress.get_mut_or_start_progress(adv);
            assert!(progress.is_done());
            assert_eq!(
                progress.criteria["crafting_table"].0,
                Some(UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            );
        }
    }

    #[tokio::test]
    async fn ignore_loading() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, false));

        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);
        // Create a JSON file with advancement data
        let adv = Advancement::STORY_ROOT;
        let data = serde_json::json!({ adv.id.to_string(): { "complete": true } });
        std::fs::write(&pa.path, data.to_string()).unwrap();

        //try load the file
        assert!(pa.load().is_ok(), "Load should succeed");

        // Verify that the advancement was not loaded
        assert!(
            pa.progress.is_empty(),
            "The advancement shouldn't have been loaded"
        );
    }

    #[test]
    fn active_listeners_lifecycle() {
        let temp_dir = tempdir().unwrap();
        let manager = Arc::new(AdvancementManager::new(temp_dir.path(), true, true));
        let id = Uuid::new_v4();
        let mut pa = PlayerAdvancement::new(manager, id);

        assert!(!pa.active_listeners.is_empty());
        assert!(
            pa.active_listeners
                .contains_key("minecraft:inventory_changed")
        );

        // Awarding unregisters listener
        let _ = pa.award(Advancement::STORY_ROOT, "crafting_table");
        let listeners = pa
            .active_listeners
            .get("minecraft:inventory_changed")
            .unwrap();
        let still_has_crafting_table = listeners
            .iter()
            .any(|l| l.advancement == Advancement::STORY_ROOT && l.criterion == "crafting_table");
        assert!(!still_has_crafting_table);

        // Revoking re-registers listener
        pa.revoke(Advancement::STORY_ROOT, "crafting_table");
        let listeners = pa
            .active_listeners
            .get("minecraft:inventory_changed")
            .unwrap();
        let has_crafting_table_again = listeners
            .iter()
            .any(|l| l.advancement == Advancement::STORY_ROOT && l.criterion == "crafting_table");
        assert!(has_crafting_table_again);
    }
}
