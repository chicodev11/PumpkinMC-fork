use std::sync::atomic::Ordering;

use rustc_hash::FxHashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use pumpkin_data::scoreboard::ScoreboardDisplaySlot;
use pumpkin_protocol::{
    BClientPacket, ClientPacket, NumberFormat,
    bedrock::client::{
        remove_objective::CRemoveObjective as BRemoveObjective,
        set_display_objective::CSetDisplayObjective as BSetDisplayObjective,
        set_score::{CSetScore as BSetScore, ScoreEntry as BScoreEntry},
    },
    codec::var_int::VarInt,
    java::client::play::{
        CDisplayObjective, CResetScore, CSetPlayerTeam, CUpdateObjectives, CUpdateScore, Mode,
        RenderType, TeamMethod, TeamParameters,
    },
};
use pumpkin_util::text::{TextComponent, color::NamedColor};
use tracing::warn;

use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::text::style::Style;

use super::World;
use crate::{
    entity::{
        EntityBase,
        player::{
            Player,
            statistics::{StatisticCategory, by_separator, parse_statistic, statistic_criterion},
        },
    },
    net::bedrock::BedrockClient,
};

/// How a criterion changes a score, what vanilla hands to `Scoreboard.forAllObjectives`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreChange {
    Set(i32),
    Add(i32),
}

/// Vanilla `ObjectiveCriteria.byName`: the criterion's own name, or `None` when there is no such
/// criterion. A statistic may leave out its namespaces.
#[must_use]
pub fn criterion_by_name(name: &str) -> Option<String> {
    let custom = matches!(
        name,
        "dummy"
            | "trigger"
            | "deathCount"
            | "playerKillCount"
            | "totalKillCount"
            | "health"
            | "food"
            | "air"
            | "armor"
            | "xp"
            | "level"
    ) || name
        .strip_prefix("teamkill.")
        .or_else(|| name.strip_prefix("killedByTeam."))
        .is_some_and(|color| NamedColor::try_from(color).is_ok_and(|named| named.name() == color));
    if custom {
        return Some(name.to_string());
    }
    let (kind, value) = name.split_once(':')?;
    let (category, stat) = parse_statistic(&by_separator(kind), &by_separator(value))?;
    statistic_criterion(category, stat)
}

/// Vanilla `ObjectiveCriteria.getDefaultRenderType`.
#[must_use]
pub fn default_render_type(criterion: &str) -> RenderType {
    if criterion == "health" {
        RenderType::Hearts
    } else {
        RenderType::Integer
    }
}

impl World {
    /// Vanilla `Scoreboard.forAllObjectives` for one score holder.
    pub fn update_criterion(&self, holder: &dyn EntityBase, criterion: &str, change: ScoreChange) {
        let usage = self
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .criterion_usage(criterion);
        let Some(shows_display_name) = usage else {
            return;
        };
        // The display name reads the holder's team, so the scoreboard has to be free.
        let display_name = shows_display_name.then(|| holder.get_display_name());
        self.scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .update_criterion(
                self,
                &holder.get_scoreboard_name(),
                criterion,
                change,
                display_name.as_ref(),
            );
    }

    /// The scoreboard half of vanilla `ServerPlayer.awardStat` and `resetStat`.
    pub fn update_statistic_scores(
        &self,
        player: &Player,
        category: StatisticCategory,
        stats: &[i32],
        change: ScoreChange,
    ) {
        let followed = self
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .has_statistic_criteria();
        if !followed {
            return;
        }
        for stat in stats {
            if let Some(criterion) = statistic_criterion(category, *stat) {
                self.update_criterion(player, &criterion, change);
            }
        }
    }
}

pub trait ScoreboardTarget: Send + Sync {
    fn send_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        je_packet: &J,
        be_packet: &B,
    );
    fn send_je<J: ClientPacket + Sync>(&self, je_packet: &J);
}

/// The scoreboard is the server's, so its changes go to the players of every world.
impl ScoreboardTarget for World {
    fn send_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        je_packet: &J,
        be_packet: &B,
    ) {
        match self.server.upgrade() {
            Some(server) => {
                for world in server.worlds.load().iter() {
                    world.broadcast_editioned(je_packet, be_packet);
                }
            }
            None => self.broadcast_editioned(je_packet, be_packet),
        }
    }

    fn send_je<J: ClientPacket + Sync>(&self, je_packet: &J) {
        match self.server.upgrade() {
            Some(server) => server.broadcast_packet_all(je_packet),
            None => self.broadcast_packet_all(je_packet),
        }
    }
}

impl<T: ScoreboardTarget + ?Sized> ScoreboardTarget for &T {
    fn send_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        je_packet: &J,
        be_packet: &B,
    ) {
        (*self).send_editioned(je_packet, be_packet);
    }

    fn send_je<J: ClientPacket + Sync>(&self, je_packet: &J) {
        (*self).send_je(je_packet);
    }
}

impl ScoreboardTarget for std::sync::Arc<World> {
    fn send_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        je_packet: &J,
        be_packet: &B,
    ) {
        (**self).send_editioned(je_packet, be_packet);
    }

    fn send_je<J: ClientPacket + Sync>(&self, je_packet: &J) {
        (**self).send_je(je_packet);
    }
}

impl ScoreboardTarget for Player {
    fn send_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        je_packet: &J,
        be_packet: &B,
    ) {
        // Before the initial scoreboard state, the change only goes into that state.
        if self.scoreboard_sent.load(Ordering::Relaxed) {
            self.try_enqueue_packet_editioned(je_packet, be_packet);
        }
    }

    fn send_je<J: ClientPacket + Sync>(&self, je_packet: &J) {
        if self.scoreboard_sent.load(Ordering::Relaxed) {
            self.try_send_client_packet(je_packet);
        }
    }
}

impl ScoreboardTarget for std::sync::Arc<Player> {
    fn send_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        je_packet: &J,
        be_packet: &B,
    ) {
        // Before the initial scoreboard state, the change only goes into that state.
        if self.scoreboard_sent.load(Ordering::Relaxed) {
            self.try_enqueue_packet_editioned(je_packet, be_packet);
        }
    }

    fn send_je<J: ClientPacket + Sync>(&self, je_packet: &J) {
        if self.scoreboard_sent.load(Ordering::Relaxed) {
            self.try_send_client_packet(je_packet);
        }
    }
}

pub struct NoTarget;

impl ScoreboardTarget for NoTarget {
    fn send_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        _je_packet: &J,
        _be_packet: &B,
    ) {
    }

    fn send_je<J: ClientPacket + Sync>(&self, _je_packet: &J) {}
}

/// Vanilla `DisplaySlot` serialized names, in enum order.
pub const DISPLAY_SLOTS: [(&str, ScoreboardDisplaySlot); 19] = [
    ("list", ScoreboardDisplaySlot::List),
    ("sidebar", ScoreboardDisplaySlot::Sidebar),
    ("below_name", ScoreboardDisplaySlot::BelowName),
    ("sidebar.team.black", ScoreboardDisplaySlot::TeamBlack),
    (
        "sidebar.team.dark_blue",
        ScoreboardDisplaySlot::TeamDarkBlue,
    ),
    (
        "sidebar.team.dark_green",
        ScoreboardDisplaySlot::TeamDarkGreen,
    ),
    (
        "sidebar.team.dark_aqua",
        ScoreboardDisplaySlot::TeamDarkAqua,
    ),
    ("sidebar.team.dark_red", ScoreboardDisplaySlot::TeamDarkRed),
    (
        "sidebar.team.dark_purple",
        ScoreboardDisplaySlot::TeamDarkPurple,
    ),
    ("sidebar.team.gold", ScoreboardDisplaySlot::TeamGold),
    ("sidebar.team.gray", ScoreboardDisplaySlot::TeamGray),
    (
        "sidebar.team.dark_gray",
        ScoreboardDisplaySlot::TeamDarkGray,
    ),
    ("sidebar.team.blue", ScoreboardDisplaySlot::TeamBlue),
    ("sidebar.team.green", ScoreboardDisplaySlot::TeamGreen),
    ("sidebar.team.aqua", ScoreboardDisplaySlot::TeamAqua),
    ("sidebar.team.red", ScoreboardDisplaySlot::TeamRed),
    (
        "sidebar.team.light_purple",
        ScoreboardDisplaySlot::TeamLightPurple,
    ),
    ("sidebar.team.yellow", ScoreboardDisplaySlot::TeamYellow),
    ("sidebar.team.white", ScoreboardDisplaySlot::TeamWhite),
];

fn component_to_nbt(component: &TextComponent) -> NbtTag {
    NbtTag::Compound(component.0.to_nbt_compound())
}

/// Vanilla `NumberFormatTypes.CODEC`: `{type: blank}`, `{type: styled, <style keys>}` or
/// `{type: fixed, value: <component>}`.
fn number_format_to_nbt(format: &NumberFormat) -> NbtCompound {
    let mut compound = match format {
        NumberFormat::Blank => NbtCompound::new(),
        NumberFormat::Styled(style) => {
            style.to_nbt_compound_for_version(&pumpkin_util::version::JavaMinecraftVersion::V_26_4)
        }
        NumberFormat::Fixed(text) => {
            let mut compound = NbtCompound::new();
            compound.put("value", component_to_nbt(text));
            compound
        }
    };
    let kind = match format {
        NumberFormat::Blank => "blank",
        NumberFormat::Styled(_) => "styled",
        NumberFormat::Fixed(_) => "fixed",
    };
    compound.put_string("type", kind.to_string());
    compound
}

fn number_format_from_nbt(compound: &NbtCompound) -> Option<NumberFormat> {
    match compound.get_string("type")? {
        "blank" => Some(NumberFormat::Blank),
        "styled" => {
            let mut style = compound.clone();
            style.child_tags.remove("type");
            Some(NumberFormat::Styled(Style::from_nbt_compound(&style)))
        }
        "fixed" => Some(NumberFormat::Fixed(TextComponent::from_nbt(
            compound.get("value")?,
        ))),
        _ => None,
    }
}

fn optional_number_format(compound: &NbtCompound) -> Option<NumberFormat> {
    compound
        .get_compound("format")
        .and_then(number_format_from_nbt)
}

#[derive(Clone, Debug, Default)]
pub struct Scoreboard {
    objectives: FxHashMap<String, ScoreboardObjective>,
    display_slots: FxHashMap<ScoreboardDisplaySlot, String>,
    scores: FxHashMap<String, FxHashMap<String, ScoreboardScore>>,
    teams: FxHashMap<String, Team>,
}

impl Scoreboard {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Vanilla `ScoreboardSaveData.Packed` (`data/minecraft/scoreboard.dat`). Fields holding
    /// their codec default are left out, like `optionalFieldOf(name, default)`.
    #[must_use]
    pub fn to_nbt(&self) -> NbtCompound {
        let mut objectives: Vec<&ScoreboardObjective> = self.objectives.values().collect();
        objectives.sort_by(|a, b| a.name.cmp(&b.name));
        let objectives = objectives
            .into_iter()
            .map(|objective| {
                let mut compound = NbtCompound::new();
                compound.put_string("Name", objective.name.clone());
                if objective.criterion != "dummy" {
                    compound.put_string("CriteriaName", objective.criterion.clone());
                }
                compound.put("DisplayName", component_to_nbt(&objective.display_name));
                if objective.render_type == RenderType::Hearts {
                    compound.put_string("RenderType", "hearts".to_string());
                }
                if objective.display_auto_update {
                    compound.put_bool("display_auto_update", true);
                }
                if let Some(format) = &objective.number_format {
                    compound.put_compound("format", number_format_to_nbt(format));
                }
                NbtTag::Compound(compound)
            })
            .collect();

        let mut scores: Vec<&ScoreboardScore> =
            self.scores.values().flat_map(FxHashMap::values).collect();
        scores.sort_by(|a, b| {
            (&a.objective_name, &a.entity_name).cmp(&(&b.objective_name, &b.entity_name))
        });
        let scores = scores
            .into_iter()
            .map(|score| {
                let mut compound = NbtCompound::new();
                compound.put_string("Name", score.entity_name.clone());
                compound.put_string("Objective", score.objective_name.clone());
                if score.value.0 != 0 {
                    compound.put_int("Score", score.value.0);
                }
                if score.locked {
                    compound.put_bool("Locked", true);
                }
                if let Some(display) = &score.display_name {
                    compound.put("display", component_to_nbt(display));
                }
                if let Some(format) = &score.number_format {
                    compound.put_compound("format", number_format_to_nbt(format));
                }
                NbtTag::Compound(compound)
            })
            .collect();

        let mut display_slots = NbtCompound::new();
        for (name, slot) in DISPLAY_SLOTS {
            if let Some(objective) = self.display_slots.get(&slot) {
                display_slots.put_string(name, objective.clone());
            }
        }

        let mut teams: Vec<&Team> = self.teams.values().collect();
        teams.sort_by(|a, b| a.name.cmp(&b.name));
        let teams = teams.into_iter().map(Team::to_nbt).collect();

        let mut root = NbtCompound::new();
        root.put_list("Objectives", objectives);
        root.put_list("PlayerScores", scores);
        root.put_compound("DisplaySlots", display_slots);
        root.put_list("Teams", teams);
        root
    }

    /// Reads `ScoreboardSaveData.Packed`. Entries naming a missing objective are dropped,
    /// like vanilla's `loadPlayerScores` and `loadDisplaySlots`.
    #[must_use]
    pub fn from_nbt(root: &NbtCompound) -> Self {
        let mut scoreboard = Self::default();
        for compound in root
            .get_list("Objectives")
            .unwrap_or_default()
            .iter()
            .filter_map(NbtTag::extract_compound)
        {
            let Some(name) = compound.get_string("Name") else {
                continue;
            };
            let display_name = compound.get("DisplayName").map_or_else(
                || TextComponent::text(name.to_string()),
                TextComponent::from_nbt,
            );
            let render_type = if compound.get_string("RenderType") == Some("hearts") {
                RenderType::Hearts
            } else {
                RenderType::Integer
            };
            let mut objective = ScoreboardObjective::new(
                name,
                display_name,
                render_type,
                optional_number_format(compound),
                compound.get_string("CriteriaName").unwrap_or("dummy"),
            );
            objective.display_auto_update =
                compound.get_bool("display_auto_update").unwrap_or(false);
            scoreboard.objectives.insert(name.to_string(), objective);
        }
        for compound in root
            .get_list("PlayerScores")
            .unwrap_or_default()
            .iter()
            .filter_map(NbtTag::extract_compound)
        {
            let (Some(name), Some(objective)) = (
                compound.get_string("Name"),
                compound.get_string("Objective"),
            ) else {
                continue;
            };
            if !scoreboard.objectives.contains_key(objective) {
                continue;
            }
            let mut score = ScoreboardScore::new(
                name,
                objective,
                VarInt(compound.get_int("Score").unwrap_or(0)),
                compound.get("display").map(TextComponent::from_nbt),
                optional_number_format(compound),
            );
            score.locked = compound.get_bool("Locked").unwrap_or(false);
            scoreboard
                .scores
                .entry(objective.to_string())
                .or_default()
                .insert(name.to_string(), score);
        }
        if let Some(slots) = root.get_compound("DisplaySlots") {
            for (name, slot) in DISPLAY_SLOTS {
                if let Some(objective) = slots.get_string(name)
                    && scoreboard.objectives.contains_key(objective)
                {
                    scoreboard.display_slots.insert(slot, objective.to_string());
                }
            }
        }
        for compound in root
            .get_list("Teams")
            .unwrap_or_default()
            .iter()
            .filter_map(NbtTag::extract_compound)
        {
            if let Some(team) = Team::from_nbt(compound) {
                scoreboard.teams.insert(team.name.clone(), team);
            }
        }
        scoreboard
    }

    #[must_use]
    pub const fn get_objectives(&self) -> &FxHashMap<String, ScoreboardObjective> {
        &self.objectives
    }

    #[must_use]
    pub fn get_objective(&self, name: &str) -> Option<&ScoreboardObjective> {
        self.objectives.get(name)
    }

    pub fn get_objective_mut(&mut self, name: &str) -> Option<&mut ScoreboardObjective> {
        self.objectives.get_mut(name)
    }

    #[must_use]
    pub const fn get_display_slots(&self) -> &FxHashMap<ScoreboardDisplaySlot, String> {
        &self.display_slots
    }

    #[must_use]
    pub fn get_display_objective(&self, slot: ScoreboardDisplaySlot) -> Option<&str> {
        self.display_slots.get(&slot).map(String::as_str)
    }

    #[must_use]
    pub const fn get_scores(&self) -> &FxHashMap<String, FxHashMap<String, ScoreboardScore>> {
        &self.scores
    }

    #[must_use]
    pub fn get_score(&self, entity_name: &str, objective_name: &str) -> Option<&ScoreboardScore> {
        self.scores.get(objective_name)?.get(entity_name)
    }

    #[must_use]
    pub fn get_score_value(&self, entity_name: &str, objective_name: &str) -> Option<i32> {
        self.get_score(entity_name, objective_name)
            .map(|s| s.value.0)
    }

    #[must_use]
    pub fn get_scores_for_objective(
        &self,
        objective_name: &str,
    ) -> Option<&FxHashMap<String, ScoreboardScore>> {
        self.scores.get(objective_name)
    }

    #[must_use]
    pub fn get_scores_for_entity(&self, entity_name: &str) -> FxHashMap<String, &ScoreboardScore> {
        let mut entity_scores = FxHashMap::default();
        for (obj_name, obj_scores) in &self.scores {
            if let Some(score) = obj_scores.get(entity_name) {
                entity_scores.insert(obj_name.clone(), score);
            }
        }
        entity_scores
    }

    #[must_use]
    pub const fn get_teams(&self) -> &FxHashMap<String, Team> {
        &self.teams
    }

    #[must_use]
    pub fn get_team(&self, name: &str) -> Option<&Team> {
        self.teams.get(name)
    }

    pub fn get_team_mut(&mut self, name: &str) -> Option<&mut Team> {
        self.teams.get_mut(name)
    }

    /// Vanilla `PlayerTeam.formatNameForTeam`: the team's prefix, the name and its suffix, in
    /// the team color.
    #[must_use]
    pub fn format_name_for_team(
        &self,
        scoreboard_name: &str,
        name: TextComponent,
    ) -> TextComponent {
        let Some(team) = self.get_entity_team(scoreboard_name) else {
            return name;
        };
        let formatted = TextComponent::empty()
            .add_child(team.player_prefix.clone())
            .add_child(name)
            .add_child(team.player_suffix.clone());
        match team.color {
            Some(color) => formatted.color_named(color),
            None => formatted,
        }
    }

    #[must_use]
    pub fn get_entity_team(&self, entity_name: &str) -> Option<&Team> {
        self.teams
            .values()
            .find(|team| team.players.iter().any(|p| p == entity_name))
    }

    pub fn add_objective(
        &mut self,
        target: &impl ScoreboardTarget,
        objective: ScoreboardObjective,
    ) {
        // A second `Add` for a name the client already has disconnects it, so an existing
        // objective is updated in place instead.
        if self.objectives.contains_key(&objective.name) {
            self.update_objective(target, objective);
            return;
        }

        let je_update = CUpdateObjectives::new(
            objective.name.clone(),
            Mode::Add,
            objective.display_name.clone(),
            objective.render_type,
            objective.number_format.clone(),
        );

        let be_update = BSetDisplayObjective {
            display_slot_name: "sidebar".to_string(), // Default to sidebar
            objective_name: objective.name.clone(),
            objective_display_name: objective.display_name.clone().get_text(),
            criteria_name: "dummy".to_string(),
            sort_order: VarInt(0),
        };

        target.send_editioned(&je_update, &be_update);

        self.objectives.insert(objective.name.clone(), objective);
    }

    pub fn update_objective(
        &mut self,
        target: &impl ScoreboardTarget,
        objective: ScoreboardObjective,
    ) {
        if !self.objectives.contains_key(&objective.name) {
            warn!(
                "Tried to update an objective which does not exist: {}",
                &objective.name
            );
            return;
        }

        let je_update = CUpdateObjectives::new(
            objective.name.clone(),
            Mode::Update,
            objective.display_name.clone(),
            objective.render_type,
            objective.number_format.clone(),
        );

        let be_update = BSetDisplayObjective {
            display_slot_name: "sidebar".to_string(),
            objective_name: objective.name.clone(),
            objective_display_name: objective.display_name.clone().get_text(),
            criteria_name: "dummy".to_string(),
            sort_order: VarInt(0),
        };

        target.send_editioned(&je_update, &be_update);

        self.objectives.insert(objective.name.clone(), objective);
    }

    pub fn set_display_objective(
        &mut self,
        target: &impl ScoreboardTarget,
        slot: ScoreboardDisplaySlot,
        objective_name: Option<&str>,
    ) {
        let slot_str = match slot {
            ScoreboardDisplaySlot::List => "list",
            ScoreboardDisplaySlot::BelowName => "belowname",
            _ => "sidebar",
        };

        let obj_name_str = objective_name.unwrap_or("");

        let display_name = objective_name
            .and_then(|name| self.objectives.get(name))
            .map_or_else(
                || obj_name_str.to_string(),
                |o| o.display_name.clone().get_text(),
            );

        let je_display = CDisplayObjective::new(slot, obj_name_str.to_string());
        let be_display = BSetDisplayObjective {
            display_slot_name: slot_str.to_string(),
            objective_name: obj_name_str.to_string(),
            objective_display_name: display_name,
            criteria_name: "dummy".to_string(),
            sort_order: VarInt(0),
        };

        target.send_editioned(&je_display, &be_display);

        if let Some(name) = objective_name {
            self.display_slots.insert(slot, name.to_string());
        } else {
            self.display_slots.remove(&slot);
        }
    }

    pub fn clear_display_objective(
        &mut self,
        target: &impl ScoreboardTarget,
        slot: ScoreboardDisplaySlot,
    ) {
        self.set_display_objective(target, slot, None);
    }

    pub fn remove_objective(&mut self, target: &impl ScoreboardTarget, name: &str) {
        if !self.objectives.contains_key(name) {
            warn!(
                "Tried to remove an objective which does not exist: {}",
                name
            );
            return;
        }

        let je_packet = CUpdateObjectives::new(
            name.to_string(),
            Mode::Remove,
            TextComponent::empty(),
            RenderType::Integer,
            None,
        );

        let be_packet = BRemoveObjective {
            objective_name: name.to_string(),
        };

        target.send_editioned(&je_packet, &be_packet);

        self.objectives.remove(name);
        self.scores.remove(name);
        self.display_slots.retain(|_, obj| obj != name);
    }

    pub fn update_score(&mut self, target: &impl ScoreboardTarget, score: ScoreboardScore) {
        if !self.objectives.contains_key(&score.objective_name) {
            warn!(
                "Tried to place a score into an objective which does not exist: {}",
                &score.objective_name
            );
            return;
        }

        let je_packet = CUpdateScore::new(
            score.entity_name.clone(),
            score.objective_name.clone(),
            score.value,
            score.display_name.clone(),
            score.number_format.clone(),
        );

        let be_packet = BSetScore {
            action: VarInt(0), // Change
            entries: vec![bedrock_score_entry(
                &score.entity_name,
                &score.objective_name,
                score.value.0,
            )],
        };

        target.send_editioned(&je_packet, &be_packet);

        self.scores
            .entry(score.objective_name.clone())
            .or_default()
            .insert(score.entity_name.clone(), score);
    }

    /// Whether an objective follows the criterion, and if so whether one of those objectives
    /// also shows the holder's display name.
    fn criterion_usage(&self, criterion: &str) -> Option<bool> {
        self.objectives
            .values()
            .filter(|objective| objective.criterion == criterion)
            .map(|objective| objective.display_auto_update)
            .reduce(|first, second| first || second)
    }

    fn has_statistic_criteria(&self) -> bool {
        self.objectives
            .values()
            .any(|objective| objective.criterion.contains(':'))
    }

    /// Changes the holder's score of every objective of the criterion. Like vanilla's
    /// `ScoreAccess.set`, a new score is always sent, an existing one only when it changed.
    fn update_criterion(
        &mut self,
        target: &impl ScoreboardTarget,
        holder: &str,
        criterion: &str,
        change: ScoreChange,
        display_name: Option<&TextComponent>,
    ) {
        let objectives: Vec<(String, bool)> = self
            .objectives
            .values()
            .filter(|objective| objective.criterion == criterion)
            .map(|objective| (objective.name.clone(), objective.display_auto_update))
            .collect();
        for (objective, display_auto_update) in objectives {
            let old = self.get_score(holder, &objective).cloned();
            let mut changed = old.is_none();
            let mut score = old.unwrap_or_else(|| {
                ScoreboardScore::new(holder, objective.as_str(), VarInt(0), None, None)
            });
            if display_auto_update
                && let Some(display_name) = display_name
                && score.display_name.as_ref() != Some(display_name)
            {
                score.display_name = Some(display_name.clone());
                changed = true;
            }
            let value = match change {
                ScoreChange::Set(value) => value,
                ScoreChange::Add(amount) => score.value.0.wrapping_add(amount),
            };
            if value != score.value.0 {
                score.value = VarInt(value);
                changed = true;
            }
            if changed {
                self.update_score(target, score);
            }
        }
    }

    pub fn set_score_value(
        &mut self,
        target: &impl ScoreboardTarget,
        entity_name: impl Into<String>,
        objective_name: impl Into<String>,
        value: i32,
    ) {
        let entity_s = entity_name.into();
        let obj_s = objective_name.into();
        let existing = self.get_score(&entity_s, &obj_s).cloned();
        let score = ScoreboardScore {
            entity_name: entity_s,
            objective_name: obj_s,
            value: VarInt(value),
            display_name: existing.as_ref().and_then(|s| s.display_name.clone()),
            number_format: existing.as_ref().and_then(|s| s.number_format.clone()),
            locked: existing.as_ref().is_none_or(|s| s.locked),
        };
        self.update_score(target, score);
    }

    pub fn add_score(
        &mut self,
        target: &impl ScoreboardTarget,
        entity_name: impl Into<String>,
        objective_name: impl Into<String>,
        delta: i32,
    ) -> i32 {
        let entity_s = entity_name.into();
        let obj_s = objective_name.into();
        let current_val = self.get_score_value(&entity_s, &obj_s).unwrap_or(0);
        let new_val = current_val.wrapping_add(delta);
        self.set_score_value(target, entity_s, obj_s, new_val);
        new_val
    }

    pub fn remove_score(
        &mut self,
        target: &impl ScoreboardTarget,
        entity_name: &str,
        objective_name: &str,
    ) {
        let je_packet = CResetScore::new(entity_name.to_string(), Some(objective_name.to_string()));

        let be_packet = BSetScore {
            action: VarInt(1), // Remove
            entries: vec![bedrock_score_entry(entity_name, objective_name, 0)],
        };

        target.send_editioned(&je_packet, &be_packet);

        if let Some(objective_scores) = self.scores.get_mut(objective_name) {
            objective_scores.remove(entity_name);
        }
    }

    pub fn reset_scores_for_entity(&mut self, target: &impl ScoreboardTarget, entity_name: &str) {
        let je_packet = CResetScore::new(entity_name.to_string(), None);

        let mut be_entries = Vec::new();
        for (obj_name, obj_scores) in &self.scores {
            if obj_scores.contains_key(entity_name) {
                be_entries.push(bedrock_score_entry(entity_name, obj_name, 0));
            }
        }

        let be_packet = BSetScore {
            action: VarInt(1), // Remove
            entries: be_entries,
        };

        target.send_editioned(&je_packet, &be_packet);

        for obj_scores in self.scores.values_mut() {
            obj_scores.remove(entity_name);
        }
    }

    /// Vanilla `Scoreboard.entityRemoved`: an entity gone for good leaves no scores or team.
    pub fn entity_removed(&mut self, target: &impl ScoreboardTarget, entity_name: &str) {
        if self
            .scores
            .values()
            .any(|scores| scores.contains_key(entity_name))
        {
            self.reset_scores_for_entity(target, entity_name);
        }
        if let Some(team) = self
            .get_entity_team(entity_name)
            .map(|team| team.name.clone())
        {
            self.remove_player_from_team(target, &team, entity_name);
        }
    }

    pub fn add_team(&mut self, target: &impl ScoreboardTarget, team: Team) {
        if self.teams.contains_key(&team.name) {
            warn!("Tried to create Team which already exists, {}", team.name);
            return;
        }

        let parameters = TeamParameters {
            display_name: &team.display_name,
            options: team.options,
            nametag_visibility: team.nametag_visibility.to_str(),
            collision_rule: team.collision_rule.to_str(),
            color: team.color_id(),
            player_prefix: &team.player_prefix,
            player_suffix: &team.player_suffix,
        };

        target.send_je(&CSetPlayerTeam {
            team_name: team.name.clone(),
            method: TeamMethod::Create,
            parameters: Some(parameters),
            players: team.players.clone().into(),
        });

        self.teams.insert(team.name.clone(), team);
    }

    pub fn create_team(&mut self, target: &impl ScoreboardTarget, team: Team) {
        self.add_team(target, team);
    }

    pub fn update_team(&mut self, target: &impl ScoreboardTarget, team: Team) {
        if !self.teams.contains_key(&team.name) {
            warn!("Tried to update Team which does not exist, {}", team.name);
            return;
        }

        let parameters = TeamParameters {
            display_name: &team.display_name,
            options: team.options,
            nametag_visibility: team.nametag_visibility.to_str(),
            collision_rule: team.collision_rule.to_str(),
            color: team.color_id(),
            player_prefix: &team.player_prefix,
            player_suffix: &team.player_suffix,
        };

        target.send_je(&CSetPlayerTeam {
            team_name: team.name.clone(),
            method: TeamMethod::Update,
            parameters: Some(parameters),
            players: Box::new([]),
        });

        self.teams.insert(team.name.clone(), team);
    }

    pub fn remove_team(&mut self, target: &impl ScoreboardTarget, name: &str) {
        if !self.teams.contains_key(name) {
            warn!("Tried to remove Team which does not exist, {}", name);
            return;
        }

        target.send_je(&CSetPlayerTeam {
            team_name: name.to_string(),
            method: TeamMethod::Remove,
            parameters: None,
            players: Box::new([]),
        });

        self.teams.remove(name);
    }

    pub fn add_player_to_team(
        &mut self,
        target: &impl ScoreboardTarget,
        team_name: &str,
        player: String,
    ) {
        if !self.teams.contains_key(team_name) {
            warn!(
                "Tried to add player to Team which does not exist, {}",
                team_name
            );
            return;
        }

        // Vanilla removes the current membership before adding, even for a same-team join.
        if let Some(previous_team) = self.get_entity_team(&player).map(|team| team.name.clone()) {
            self.remove_player_from_team(target, &previous_team, &player);
        }

        if let Some(team) = self.teams.get_mut(team_name) {
            team.players.push(player.clone());
            target.send_je(&CSetPlayerTeam {
                team_name: team_name.to_string(),
                method: TeamMethod::AddPlayers,
                parameters: None,
                players: vec![player].into(),
            });
        }
    }

    pub fn remove_player_from_team(
        &mut self,
        target: &impl ScoreboardTarget,
        team_name: &str,
        player: &str,
    ) {
        let Some(team) = self.teams.get_mut(team_name) else {
            warn!(
                "Tried to remove player from Team which does not exist, {}",
                team_name
            );
            return;
        };

        if !team.players.contains(&player.to_string()) {
            return;
        }

        target.send_je(&CSetPlayerTeam {
            team_name: team_name.to_string(),
            method: TeamMethod::RemovePlayers,
            parameters: None,
            players: vec![player.to_string()].into(),
        });

        team.players.retain(|p| p != player);
    }

    pub fn clear_team_players(&mut self, target: &impl ScoreboardTarget, team_name: &str) {
        let Some(team) = self.teams.get_mut(team_name) else {
            warn!(
                "Tried to clear players from Team which does not exist, {}",
                team_name
            );
            return;
        };

        if team.players.is_empty() {
            return;
        }

        let players_to_remove = team.players.clone();
        target.send_je(&CSetPlayerTeam {
            team_name: team_name.to_string(),
            method: TeamMethod::RemovePlayers,
            parameters: None,
            players: players_to_remove.into(),
        });

        team.players.clear();
    }

    /// Takes this scoreboard's objectives and teams off a Java player's screen, before another
    /// scoreboard is shown to them (Paper `Player.setScoreboard` removes the old one first, so
    /// the client never gets an `Add` for a name it already has).
    pub fn remove_from_player(&self, player: &Player) {
        if !matches!(player.client.as_ref(), crate::net::ClientPlatform::Java(_)) {
            return;
        }
        for name in self.objectives.keys() {
            player.try_send_client_packet(&CUpdateObjectives::new(
                name.clone(),
                Mode::Remove,
                TextComponent::empty(),
                RenderType::Integer,
                None,
            ));
        }
        for name in self.teams.keys() {
            player.try_send_client_packet(&CSetPlayerTeam {
                team_name: name.clone(),
                method: TeamMethod::Remove,
                parameters: None,
                players: Box::new([]),
            });
        }
    }

    pub fn send_to_player(&self, player: &Player) {
        for objective in self.objectives.values() {
            let je_update = CUpdateObjectives::new(
                objective.name.clone(),
                Mode::Add,
                objective.display_name.clone(),
                objective.render_type,
                objective.number_format.clone(),
            );
            let be_update = BSetDisplayObjective {
                display_slot_name: "sidebar".to_string(),
                objective_name: objective.name.clone(),
                objective_display_name: objective.display_name.clone().get_text(),
                criteria_name: "dummy".to_string(),
                sort_order: VarInt(0),
            };
            player.try_enqueue_packet_editioned(&je_update, &be_update);
        }

        for (slot, objective_name) in &self.display_slots {
            let slot_str = match slot {
                ScoreboardDisplaySlot::List => "list",
                ScoreboardDisplaySlot::BelowName => "belowname",
                _ => "sidebar",
            };
            let display_name = self.objectives.get(objective_name).map_or_else(
                || objective_name.clone(),
                |o| o.display_name.clone().get_text(),
            );
            let je_display = CDisplayObjective::new(*slot, objective_name.clone());
            let be_display = BSetDisplayObjective {
                display_slot_name: slot_str.to_string(),
                objective_name: objective_name.clone(),
                objective_display_name: display_name,
                criteria_name: "dummy".to_string(),
                sort_order: VarInt(0),
            };
            player.try_enqueue_packet_editioned(&je_display, &be_display);
        }

        for objective_scores in self.scores.values() {
            for score in objective_scores.values() {
                let je_packet = CUpdateScore::new(
                    score.entity_name.clone(),
                    score.objective_name.clone(),
                    score.value,
                    score.display_name.clone(),
                    score.number_format.clone(),
                );
                let be_packet = BSetScore {
                    action: VarInt(0),
                    entries: vec![bedrock_score_entry(
                        &score.entity_name,
                        &score.objective_name,
                        score.value.0,
                    )],
                };
                player.try_enqueue_packet_editioned(&je_packet, &be_packet);
            }
        }

        for team in self.teams.values() {
            let parameters = TeamParameters {
                display_name: &team.display_name,
                options: team.options,
                nametag_visibility: team.nametag_visibility.to_str(),
                collision_rule: team.collision_rule.to_str(),
                color: team.color_id(),
                player_prefix: &team.player_prefix,
                player_suffix: &team.player_suffix,
            };
            let je_packet = CSetPlayerTeam {
                team_name: team.name.clone(),
                method: TeamMethod::Create,
                parameters: Some(parameters),
                players: team.players.clone().into(),
            };
            player.try_send_client_packet(&je_packet);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreboardObjective {
    pub name: String,
    pub display_name: TextComponent,
    pub render_type: RenderType,
    pub number_format: Option<NumberFormat>,
    pub criterion: String,
    /// Vanilla `displayAutoUpdate`: server-side only, never sent to clients.
    pub display_auto_update: bool,
}

impl ScoreboardObjective {
    /// Vanilla `Objective.getFormattedDisplayName`: the display name in square brackets,
    /// with the objective name on hover.
    #[must_use]
    pub fn formatted_display_name(&self) -> TextComponent {
        TextComponent::translate(
            "chat.square_brackets",
            [self.display_name.clone().hover_event(
                pumpkin_util::text::hover::HoverEvent::show_text(TextComponent::text(
                    self.name.clone(),
                )),
            )],
        )
    }

    #[must_use]
    pub fn new(
        name: impl Into<String>,
        display_name: TextComponent,
        render_type: RenderType,
        number_format: Option<NumberFormat>,
        criterion: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            display_name,
            render_type,
            number_format,
            criterion: criterion.into(),
            display_auto_update: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreboardScore {
    pub entity_name: String,
    pub objective_name: String,
    pub value: VarInt,
    pub display_name: Option<TextComponent>,
    pub number_format: Option<NumberFormat>,
    pub locked: bool,
}

impl ScoreboardScore {
    #[must_use]
    pub fn new(
        entity_name: impl Into<String>,
        objective_name: impl Into<String>,
        value: VarInt,
        display_name: Option<TextComponent>,
        number_format: Option<NumberFormat>,
    ) -> Self {
        Self {
            entity_name: entity_name.into(),
            objective_name: objective_name.into(),
            value,
            display_name,
            number_format,
            locked: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameTagVisibility {
    Always,
    Never,
    HideForOtherTeams,
    HideForOwnTeam,
}

impl NameTagVisibility {
    #[must_use]
    pub const fn to_str(&self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Never => "never",
            Self::HideForOtherTeams => "hideForOtherTeams",
            Self::HideForOwnTeam => "hideForOwnTeam",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionRule {
    Always,
    Never,
    PushOtherTeams,
    PushOwnTeam,
}

impl CollisionRule {
    #[must_use]
    pub const fn to_str(&self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Never => "never",
            Self::PushOtherTeams => "pushOtherTeams",
            Self::PushOwnTeam => "pushOwnTeam",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Team {
    pub name: String,
    pub display_name: TextComponent,
    pub options: i8,
    pub nametag_visibility: NameTagVisibility,
    pub collision_rule: CollisionRule,
    pub color: Option<NamedColor>,
    pub player_prefix: TextComponent,
    pub player_suffix: TextComponent,
    pub players: Vec<String>,
}

impl Team {
    pub(crate) const ALLOW_FRIENDLY_FIRE: i8 = 0x01;
    pub(crate) const SEE_FRIENDLY_INVISIBLES: i8 = 0x02;

    /// Vanilla `PlayerTeam.getFormattedDisplayName`: the display name in square brackets and
    /// the team's colour, with the team name on hover and shift click.
    #[must_use]
    pub fn formatted_display_name(&self) -> TextComponent {
        let name = self
            .display_name
            .clone()
            .insertion(self.name.clone())
            .hover_event(pumpkin_util::text::hover::HoverEvent::show_text(
                TextComponent::text(self.name.clone()),
            ))
            .wrap_in_square_brackets();
        match self.color {
            Some(color) => name.color_named(color),
            None => name,
        }
    }

    /// The colour as the team packet takes it, 21 (the old `RESET`) for none.
    fn color_id(&self) -> i32 {
        self.color.map_or(21, |color| color as i32)
    }

    /// Vanilla `PlayerTeam.Packed`; fields holding their codec default are left out.
    fn to_nbt(&self) -> NbtTag {
        let mut compound = NbtCompound::new();
        compound.put_string("Name", self.name.clone());
        compound.put("DisplayName", component_to_nbt(&self.display_name));
        if let Some(color) = self.color {
            compound.put_string("TeamColor", color.name().to_string());
        }
        if !self.is_allow_friendly_fire() {
            compound.put_bool("AllowFriendlyFire", false);
        }
        if !self.can_see_friendly_invisibles() {
            compound.put_bool("SeeFriendlyInvisibles", false);
        }
        if self.player_prefix != TextComponent::empty() {
            compound.put("MemberNamePrefix", component_to_nbt(&self.player_prefix));
        }
        if self.player_suffix != TextComponent::empty() {
            compound.put("MemberNameSuffix", component_to_nbt(&self.player_suffix));
        }
        if self.nametag_visibility != NameTagVisibility::Always {
            compound.put_string(
                "NameTagVisibility",
                self.nametag_visibility.to_str().to_string(),
            );
        }
        if self.collision_rule != CollisionRule::Always {
            compound.put_string("CollisionRule", self.collision_rule.to_str().to_string());
        }
        if !self.players.is_empty() {
            compound.put_list(
                "Players",
                self.players
                    .iter()
                    .map(|player| NbtTag::String(player.as_str().into()))
                    .collect(),
            );
        }
        NbtTag::Compound(compound)
    }

    /// Vanilla `PlayerTeam.Packed`.
    fn from_nbt(compound: &NbtCompound) -> Option<Self> {
        let name = compound.get_string("Name")?;
        let component = |key: &str| compound.get(key).map(TextComponent::from_nbt);
        let mut options = 0;
        if compound.get_bool("AllowFriendlyFire").unwrap_or(true) {
            options |= Self::ALLOW_FRIENDLY_FIRE;
        }
        if compound.get_bool("SeeFriendlyInvisibles").unwrap_or(true) {
            options |= Self::SEE_FRIENDLY_INVISIBLES;
        }
        let nametag_visibility = match compound.get_string("NameTagVisibility") {
            Some("never") => NameTagVisibility::Never,
            Some("hideForOtherTeams") => NameTagVisibility::HideForOtherTeams,
            Some("hideForOwnTeam") => NameTagVisibility::HideForOwnTeam,
            _ => NameTagVisibility::Always,
        };
        let collision_rule = match compound.get_string("CollisionRule") {
            Some("never") => CollisionRule::Never,
            Some("pushOtherTeams") => CollisionRule::PushOtherTeams,
            Some("pushOwnTeam") => CollisionRule::PushOwnTeam,
            _ => CollisionRule::Always,
        };
        let players = compound
            .get_list("Players")
            .unwrap_or_default()
            .iter()
            .filter_map(|tag| tag.extract_string().map(str::to_string))
            .collect();
        Some(Self {
            name: name.to_string(),
            display_name: component("DisplayName")
                .unwrap_or_else(|| TextComponent::text(name.to_string())),
            options,
            nametag_visibility,
            collision_rule,
            color: compound
                .get_string("TeamColor")
                .and_then(|color| NamedColor::try_from(color).ok()),
            player_prefix: component("MemberNamePrefix").unwrap_or_else(TextComponent::empty),
            player_suffix: component("MemberNameSuffix").unwrap_or_else(TextComponent::empty),
            players,
        })
    }

    #[must_use]
    pub const fn is_allow_friendly_fire(&self) -> bool {
        self.options & Self::ALLOW_FRIENDLY_FIRE != 0
    }

    #[must_use]
    pub const fn can_see_friendly_invisibles(&self) -> bool {
        self.options & Self::SEE_FRIENDLY_INVISIBLES != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BedrockSortOrder {
    Ascending,
    Descending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BedrockDisplaySlot {
    PlayerList,
    Sidebar,
    BelowName,
}

impl BedrockDisplaySlot {
    #[must_use]
    pub const fn to_str(&self) -> &'static str {
        match self {
            Self::PlayerList => "list",
            Self::Sidebar => "sidebar",
            Self::BelowName => "belowname",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BedrockObjective {
    pub name: String,
    pub display_name: String,
    pub sort_order: BedrockSortOrder,
}

#[derive(Clone, Debug, Default)]
enum BedrockSidebar {
    #[default]
    Unassigned,
    Implicit(String),
    Explicit,
}

#[derive(Clone, Debug, Default)]
pub struct BedrockScoreboard {
    pub objectives: FxHashMap<String, BedrockObjective>,
    pub display_slots: FxHashMap<BedrockDisplaySlot, String>,
    pub scores: FxHashMap<(String, String), i32>,
    sidebar: BedrockSidebar,
}

fn bedrock_score_entry(entity_name: &str, objective_name: &str, value: i32) -> BScoreEntry {
    // IDs must survive string reallocations, score changes and scoreboard replay.
    let mut hasher = DefaultHasher::new();
    (entity_name, objective_name).hash(&mut hasher);
    BScoreEntry {
        scoreboard_id: i64::from_ne_bytes(hasher.finish().to_ne_bytes()),
        objective_name: objective_name.to_owned(),
        score: VarInt(value),
        entry_type: VarInt(3), // Fake player / Literal
        entity_unique_id: 0,
        custom_name: entity_name.to_owned(),
    }
}

enum BedrockObjectivePacket {
    Remove(BRemoveObjective),
    Display(BSetDisplayObjective),
    Scores(BSetScore),
}

impl BedrockObjectivePacket {
    fn send(&self, client: &BedrockClient) {
        match self {
            Self::Remove(packet) => client.try_enqueue_client_packet(packet),
            Self::Display(packet) => client.try_enqueue_client_packet(packet),
            Self::Scores(packet) => client.try_enqueue_client_packet(packet),
        }
    }
}

impl BedrockScoreboard {
    fn insert_objective(&mut self, objective: BedrockObjective) -> String {
        let name = objective.name.clone();
        if matches!(self.sidebar, BedrockSidebar::Unassigned)
            && !self
                .display_slots
                .contains_key(&BedrockDisplaySlot::Sidebar)
            && !self
                .display_slots
                .values()
                .any(|assigned| assigned == &name)
        {
            // The automatic Bedrock display must not create a Java display slot.
            self.sidebar = BedrockSidebar::Implicit(name.clone());
        }
        self.objectives.insert(name.clone(), objective);
        name
    }

    fn set_display_slot(&mut self, slot: BedrockDisplaySlot, objective_name: Option<&str>) {
        if slot == BedrockDisplaySlot::Sidebar
            || objective_name.is_some_and(
                |name| matches!(&self.sidebar, BedrockSidebar::Implicit(owner) if owner == name),
            )
        {
            self.sidebar = BedrockSidebar::Explicit;
        }
        if let Some(name) = objective_name {
            self.display_slots.insert(slot, name.to_owned());
        } else {
            self.display_slots.remove(&slot);
        }
    }

    fn objective_packets(&self, name: &str) -> Vec<BedrockObjectivePacket> {
        let objective = self.objectives.get(name);
        let mut slots: Vec<_> = self
            .display_slots
            .iter()
            .filter(|(_, objective_name)| objective_name.as_str() == name)
            .map(|(slot, _)| *slot)
            .collect();
        if !self
            .display_slots
            .contains_key(&BedrockDisplaySlot::Sidebar)
            && matches!(&self.sidebar, BedrockSidebar::Implicit(owner) if owner == name)
        {
            slots.push(BedrockDisplaySlot::Sidebar);
        }

        // Bedrock objective changes require recreating the display and restoring its rows.
        let mut packets = vec![BedrockObjectivePacket::Remove(BRemoveObjective {
            objective_name: name.to_owned(),
        })];
        for slot in slots {
            packets.push(BedrockObjectivePacket::Display(BSetDisplayObjective {
                display_slot_name: slot.to_str().to_owned(),
                objective_name: name.to_owned(),
                objective_display_name: objective.map_or_else(
                    || name.to_owned(),
                    |objective| objective.display_name.clone(),
                ),
                criteria_name: "dummy".to_owned(),
                sort_order: VarInt(match objective.map(|objective| objective.sort_order) {
                    Some(BedrockSortOrder::Descending) => 1,
                    _ => 0,
                }),
            }));
        }
        packets.push(BedrockObjectivePacket::Scores(BSetScore {
            action: VarInt(0),
            entries: self
                .scores
                .iter()
                .filter(|((_, objective_name), _)| objective_name == name)
                .map(|((entity, objective), value)| bedrock_score_entry(entity, objective, *value))
                .collect(),
        }));
        packets
    }

    pub fn add_objective(&mut self, player: &Player, objective: BedrockObjective) {
        self.set_objective(player, objective, Mode::Add);
    }

    pub fn update_objective(&mut self, player: &Player, objective: BedrockObjective) {
        self.set_objective(player, objective, Mode::Update);
    }

    fn set_objective(&mut self, player: &Player, objective: BedrockObjective, mode: Mode) {
        player.try_send_client_packet(&CUpdateObjectives::new(
            objective.name.clone(),
            mode,
            TextComponent::text(objective.display_name.clone()),
            RenderType::Integer,
            None,
        ));
        let name = self.insert_objective(objective);
        if let Some(client) = player.client.bedrock() {
            for packet in self.objective_packets(&name) {
                packet.send(client);
            }
        }
    }

    pub fn remove_objective(&mut self, player: &Player, name: &str) {
        let be_remove = BRemoveObjective {
            objective_name: name.to_string(),
        };
        player.try_enqueue_packet_editioned(
            &pumpkin_protocol::java::client::play::CUpdateObjectives::new(
                name.to_string(),
                pumpkin_protocol::java::client::play::Mode::Remove,
                TextComponent::text(""),
                pumpkin_protocol::java::client::play::RenderType::Integer,
                None,
            ),
            &be_remove,
        );
        self.objectives.remove(name);
        if matches!(&self.sidebar, BedrockSidebar::Implicit(owner) if owner == name) {
            self.sidebar = BedrockSidebar::Explicit;
        }
        self.display_slots.retain(|_, v| v != name);
        self.scores.retain(|(_, obj), _| obj != name);
    }

    pub fn set_display_objective(
        &mut self,
        player: &Player,
        slot: BedrockDisplaySlot,
        objective_name: Option<&str>,
    ) {
        player.try_send_client_packet(&CDisplayObjective::new(
            match slot {
                BedrockDisplaySlot::PlayerList => ScoreboardDisplaySlot::List,
                BedrockDisplaySlot::Sidebar => ScoreboardDisplaySlot::Sidebar,
                BedrockDisplaySlot::BelowName => ScoreboardDisplaySlot::BelowName,
            },
            objective_name.unwrap_or("").to_owned(),
        ));

        self.set_display_slot(slot, objective_name);
        if let Some(name) = objective_name {
            if let Some(client) = player.client.bedrock() {
                for packet in self.objective_packets(name) {
                    packet.send(client);
                }
            }
        } else if let Some(client) = player.client.bedrock() {
            client.try_enqueue_client_packet(&BSetDisplayObjective {
                display_slot_name: slot.to_str().to_owned(),
                objective_name: String::new(),
                objective_display_name: String::new(),
                criteria_name: "dummy".to_owned(),
                sort_order: VarInt(0),
            });
        }
    }

    pub fn clear_display_objective(&mut self, player: &Player, slot: BedrockDisplaySlot) {
        self.set_display_objective(player, slot, None);
    }

    pub fn update_score(
        &mut self,
        player: &Player,
        entity_name: &str,
        objective_name: &str,
        value: i32,
    ) {
        let score = ScoreboardScore::new(
            entity_name.to_string(),
            objective_name.to_string(),
            VarInt(value),
            None,
            None,
        );
        let be_score = BSetScore {
            action: VarInt(0),
            entries: vec![bedrock_score_entry(entity_name, objective_name, value)],
        };
        player.try_enqueue_packet_editioned(
            &pumpkin_protocol::java::client::play::CUpdateScore::new(
                score.entity_name.clone(),
                score.objective_name.clone(),
                score.value,
                score.display_name.clone(),
                score.number_format,
            ),
            &be_score,
        );

        self.scores
            .insert((entity_name.to_string(), objective_name.to_string()), value);
    }

    pub fn add_score(
        &mut self,
        player: &Player,
        entity_name: impl Into<String>,
        objective_name: impl Into<String>,
        delta: i32,
    ) -> i32 {
        let entity_s = entity_name.into();
        let obj_s = objective_name.into();
        let current = self
            .scores
            .get(&(entity_s.clone(), obj_s.clone()))
            .copied()
            .unwrap_or(0);
        let new_val = current + delta;
        self.update_score(player, &entity_s, &obj_s, new_val);
        new_val
    }

    pub fn remove_score(&mut self, player: &Player, entity_name: &str, objective_name: &str) {
        let be_score = BSetScore {
            action: VarInt(1),
            entries: vec![bedrock_score_entry(entity_name, objective_name, 0)],
        };
        player.try_enqueue_packet_editioned(
            &pumpkin_protocol::java::client::play::CResetScore::new(
                entity_name.to_string(),
                Some(objective_name.to_string()),
            ),
            &be_score,
        );
        self.scores
            .remove(&(entity_name.to_string(), objective_name.to_string()));
    }

    pub fn reset_scores_for_entity(&mut self, player: &Player, entity_name: &str) {
        let be_score = BSetScore {
            action: VarInt(1),
            entries: self
                .scores
                .iter()
                .filter(|((entity, _), _)| entity == entity_name)
                .map(|((entity, objective), value)| bedrock_score_entry(entity, objective, *value))
                .collect(),
        };
        player.try_enqueue_packet_editioned(
            &pumpkin_protocol::java::client::play::CResetScore::new(entity_name.to_string(), None),
            &be_score,
        );
        self.scores.retain(|(entity, _), _| entity != entity_name);
    }

    pub fn send_to_player(&self, player: &Player) {
        if let Some(client) = player.client.bedrock() {
            for name in self.objectives.keys() {
                for packet in self.objective_packets(name) {
                    packet.send(client);
                }
            }
            return;
        }

        for objective in self.objectives.values() {
            player.try_send_client_packet(&CUpdateObjectives::new(
                objective.name.clone(),
                Mode::Add,
                TextComponent::text(objective.display_name.clone()),
                RenderType::Integer,
                None,
            ));
        }
        for (slot, objective_name) in &self.display_slots {
            player.try_send_client_packet(&CDisplayObjective::new(
                match slot {
                    BedrockDisplaySlot::PlayerList => ScoreboardDisplaySlot::List,
                    BedrockDisplaySlot::Sidebar => ScoreboardDisplaySlot::Sidebar,
                    BedrockDisplaySlot::BelowName => ScoreboardDisplaySlot::BelowName,
                },
                objective_name.clone(),
            ));
        }
        for ((entity_name, objective_name), value) in &self.scores {
            player.try_send_client_packet(&CUpdateScore::new(
                entity_name.clone(),
                objective_name.clone(),
                VarInt(*value),
                None,
                None,
            ));
        }
    }
}

#[derive(Default, Debug)]
pub struct ScoreboardBuilder {
    scoreboard: Scoreboard,
}

impl ScoreboardBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn objective(mut self, name: impl Into<String>, display_name: TextComponent) -> Self {
        let obj = ScoreboardObjective::new(
            name.into(),
            display_name,
            RenderType::Integer,
            None,
            "dummy",
        );
        self.scoreboard.objectives.insert(obj.name.clone(), obj);
        self
    }

    #[must_use]
    pub fn objective_with_render(
        mut self,
        name: impl Into<String>,
        display_name: TextComponent,
        render_type: RenderType,
    ) -> Self {
        let obj = ScoreboardObjective::new(name.into(), display_name, render_type, None, "dummy");
        self.scoreboard.objectives.insert(obj.name.clone(), obj);
        self
    }

    #[must_use]
    pub fn display_slot(
        mut self,
        slot: ScoreboardDisplaySlot,
        objective_name: impl Into<String>,
    ) -> Self {
        self.scoreboard
            .display_slots
            .insert(slot, objective_name.into());
        self
    }

    #[must_use]
    pub fn score(
        mut self,
        entity_name: impl Into<String>,
        objective_name: impl Into<String>,
        value: i32,
    ) -> Self {
        let entity_s = entity_name.into();
        let obj_s = objective_name.into();
        let score =
            ScoreboardScore::new(entity_s.clone(), obj_s.clone(), VarInt(value), None, None);
        self.scoreboard
            .scores
            .entry(entity_s)
            .or_default()
            .insert(obj_s, score);
        self
    }

    #[must_use]
    pub fn team(mut self, team: Team) -> Self {
        self.scoreboard.teams.insert(team.name.clone(), team);
        self
    }

    #[must_use]
    pub fn build(self) -> Scoreboard {
        self.scoreboard
    }
}

#[derive(Default, Debug)]
pub struct BedrockScoreboardBuilder {
    scoreboard: BedrockScoreboard,
}

impl BedrockScoreboardBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn objective(
        mut self,
        name: impl Into<String>,
        display_name: impl Into<String>,
        sort_order: BedrockSortOrder,
    ) -> Self {
        let name = name.into();
        let obj = BedrockObjective {
            name,
            display_name: display_name.into(),
            sort_order,
        };
        self.scoreboard.insert_objective(obj);
        self
    }

    #[must_use]
    pub fn display_slot(
        mut self,
        slot: BedrockDisplaySlot,
        objective_name: impl Into<String>,
    ) -> Self {
        self.scoreboard
            .set_display_slot(slot, Some(&objective_name.into()));
        self
    }

    #[must_use]
    pub fn score(
        mut self,
        entity_name: impl Into<String>,
        objective_name: impl Into<String>,
        value: i32,
    ) -> Self {
        self.scoreboard
            .scores
            .insert((entity_name.into(), objective_name.into()), value);
        self
    }

    #[must_use]
    pub fn build(self) -> BedrockScoreboard {
        self.scoreboard
    }
}

#[cfg(test)]
mod save_data_tests {
    use super::*;

    #[test]
    fn scoreboard_save_data_round_trips_with_vanilla_defaults_left_out() {
        let mut scoreboard = Scoreboard::new();
        let mut objective = ScoreboardObjective::new(
            "kills",
            TextComponent::text("Kills"),
            RenderType::Hearts,
            Some(NumberFormat::Fixed(TextComponent::text("-"))),
            "playerKillCount",
        );
        objective.display_auto_update = true;
        scoreboard.add_objective(&NoTarget, objective);
        scoreboard.add_objective(
            &NoTarget,
            ScoreboardObjective::new(
                "plain",
                TextComponent::text("Plain"),
                RenderType::Integer,
                None,
                "dummy",
            ),
        );
        scoreboard.set_score_value(&NoTarget, "Steve", "kills", 3);
        let mut zero = ScoreboardScore::new(
            "Alex",
            "plain",
            VarInt(0),
            Some(TextComponent::text("A")),
            Some(NumberFormat::Blank),
        );
        zero.locked = false;
        scoreboard.update_score(&NoTarget, zero);
        scoreboard.set_display_objective(
            &NoTarget,
            ScoreboardDisplaySlot::BelowName,
            Some("kills"),
        );

        let nbt = scoreboard.to_nbt();
        let scores = nbt.get_list("PlayerScores").unwrap();
        let alex = scores
            .iter()
            .filter_map(NbtTag::extract_compound)
            .find(|s| s.get_string("Name") == Some("Alex"))
            .unwrap();
        assert!(alex.get("Score").is_none(), "a zero score is left out");
        assert!(
            alex.get("Locked").is_none(),
            "an unlocked score is left out"
        );
        assert_eq!(
            alex.get_compound("format")
                .and_then(|f| f.get_string("type")),
            Some("blank")
        );
        let plain = nbt
            .get_list("Objectives")
            .unwrap()
            .iter()
            .filter_map(NbtTag::extract_compound)
            .find(|o| o.get_string("Name") == Some("plain"))
            .unwrap();
        assert!(plain.get("CriteriaName").is_none());
        assert!(plain.get("RenderType").is_none());
        assert_eq!(
            nbt.get_compound("DisplaySlots")
                .and_then(|s| s.get_string("below_name")),
            Some("kills")
        );

        let loaded = Scoreboard::from_nbt(&nbt);
        let kills = loaded.get_objective("kills").unwrap();
        assert_eq!(kills.render_type, RenderType::Hearts);
        assert!(kills.display_auto_update);
        assert_eq!(kills.criterion, "playerKillCount");
        assert_eq!(
            kills.number_format,
            Some(NumberFormat::Fixed(TextComponent::text("-")))
        );
        assert_eq!(loaded.get_score_value("Steve", "kills"), Some(3));
        assert!(loaded.get_score("Steve", "kills").unwrap().locked);
        let alex = loaded.get_score("Alex", "plain").unwrap();
        assert!(!alex.locked);
        assert_eq!(alex.display_name, Some(TextComponent::text("A")));
        assert_eq!(
            loaded.get_display_objective(ScoreboardDisplaySlot::BelowName),
            Some("kills")
        );
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;

    #[test]
    fn criteria_have_vanilla_names_and_render_types() {
        for name in [
            "dummy",
            "health",
            "teamkill.dark_red",
            "killedByTeam.white",
            "minecraft.mined:minecraft.stone",
            "minecraft.killed_by:minecraft.zombie",
            "minecraft.custom:minecraft.play_time",
        ] {
            assert_eq!(criterion_by_name(name).as_deref(), Some(name));
        }
        assert_eq!(
            criterion_by_name("picked_up:diamond").as_deref(),
            Some("minecraft.picked_up:minecraft.diamond")
        );
        for name in [
            "",
            "Health",
            "teamkill.reset",
            "custom:nothing",
            "mined.stone",
        ] {
            assert_eq!(criterion_by_name(name), None, "{name}");
        }
        assert_eq!(default_render_type("health"), RenderType::Hearts);
        assert_eq!(default_render_type("food"), RenderType::Integer);
    }

    #[test]
    fn a_criterion_changes_every_objective_that_follows_it() {
        let mut scoreboard = Scoreboard::new();
        for (name, criterion, auto) in [
            ("a", "deathCount", false),
            ("b", "deathCount", true),
            ("c", "dummy", false),
        ] {
            let mut objective = ScoreboardObjective::new(
                name,
                TextComponent::text(name),
                RenderType::Integer,
                None,
                criterion,
            );
            objective.display_auto_update = auto;
            scoreboard.add_objective(&NoTarget, objective);
        }
        assert_eq!(scoreboard.criterion_usage("deathCount"), Some(true));
        assert_eq!(scoreboard.criterion_usage("health"), None);
        assert!(!scoreboard.has_statistic_criteria());

        let shown = TextComponent::text("Shown");
        for change in [ScoreChange::Add(1), ScoreChange::Add(2)] {
            scoreboard.update_criterion(&NoTarget, "p", "deathCount", change, Some(&shown));
        }
        assert_eq!(scoreboard.get_score_value("p", "a"), Some(3));
        assert_eq!(scoreboard.get_score_value("p", "b"), Some(3));
        assert_eq!(scoreboard.get_score_value("p", "c"), None);
        assert_eq!(scoreboard.get_score("p", "a").unwrap().display_name, None);
        assert_eq!(
            scoreboard.get_score("p", "b").unwrap().display_name,
            Some(shown)
        );
        scoreboard.update_criterion(&NoTarget, "p", "deathCount", ScoreChange::Set(0), None);
        assert_eq!(scoreboard.get_score_value("p", "a"), Some(0));
    }

    #[test]
    fn bedrock_row_ids_survive_updates_and_distinguish_objectives() {
        let original = bedrock_score_entry("§fOnline players: 12", "voxel_board", 7);
        let name = String::from("§fOnline players: 12");
        let updated = bedrock_score_entry(&name, "voxel_board", 6);
        let removed = bedrock_score_entry(&name, "voxel_board", 0);
        assert_eq!(original.scoreboard_id, updated.scoreboard_id);
        assert_eq!(original.scoreboard_id, removed.scoreboard_id);
        assert_ne!(
            original.scoreboard_id,
            bedrock_score_entry(&name, "other_board", 7).scoreboard_id
        );
        assert_ne!(
            original.scoreboard_id,
            bedrock_score_entry("§fRank: None", "voxel_board", 7).scoreboard_id
        );
        assert_eq!(original.objective_name, "voxel_board");
        assert_eq!(original.custom_name, name);
        assert_eq!(original.score.0, 7);
        assert_eq!(original.entry_type.0, 3);
    }

    #[test]
    fn bedrock_objective_refresh_restores_rows_after_all_displays() -> Result<(), Box<dyn Error>> {
        let rows = [
            ("§0", 8),
            ("§fOnline players: 12", 7),
            ("§2", 6),
            ("§fRank: §4Owner", 5),
            ("§fPing: 0 ms", 4),
            ("§5", 3),
            ("§fWebsite and IP:", 2),
            ("§evxl.gg", 1),
        ];
        let mut board = BedrockScoreboardBuilder::new()
            .objective("voxel_board", "Voxel Network", BedrockSortOrder::Descending)
            .objective("other", "Other board", BedrockSortOrder::Ascending)
            .display_slot(BedrockDisplaySlot::Sidebar, "voxel_board")
            .display_slot(BedrockDisplaySlot::PlayerList, "voxel_board")
            .score("unrelated", "other", 99)
            .build();
        for (name, value) in rows {
            board
                .scores
                .insert((name.into(), "voxel_board".into()), value);
        }
        let scores = board.scores.clone();
        let mut previous_ids = None;
        for title in [
            "§b§lVoxel Network",
            "§f§lVoxel Network",
            "§b§lVoxel Network",
        ] {
            board
                .objectives
                .get_mut("voxel_board")
                .ok_or("Missing objective")?
                .display_name = title.into();
            let packets = board.objective_packets("voxel_board");
            let [
                BedrockObjectivePacket::Remove(remove),
                BedrockObjectivePacket::Display(first),
                BedrockObjectivePacket::Display(second),
                BedrockObjectivePacket::Scores(scores),
            ] = packets.as_slice()
            else {
                return Err("Expected remove, both displays, then restored scores".into());
            };
            assert_eq!(remove.objective_name, "voxel_board");
            let mut slots = [
                first.display_slot_name.as_str(),
                second.display_slot_name.as_str(),
            ];
            slots.sort_unstable();
            assert_eq!(slots, ["list", "sidebar"]);
            for display in [first, second] {
                assert_eq!(display.objective_name, "voxel_board");
                assert_eq!(display.objective_display_name, title);
                assert_eq!(display.sort_order.0, 1);
            }
            assert_eq!(scores.action.0, 0);
            assert_eq!(scores.entries.len(), rows.len());
            let mut ids = FxHashMap::default();
            for entry in &scores.entries {
                assert_eq!(entry.objective_name, "voxel_board");
                let expected = rows
                    .iter()
                    .find(|(name, _)| *name == entry.custom_name)
                    .ok_or("Unexpected score row")?;
                assert_eq!(entry.score.0, expected.1);
                assert_eq!(entry.entry_type.0, 3);
                ids.insert(entry.custom_name.clone(), entry.scoreboard_id);
            }
            if let Some(previous) = previous_ids {
                assert_eq!(ids, previous);
            }
            previous_ids = Some(ids);
        }
        assert_eq!(board.scores, scores);
        Ok(())
    }

    #[test]
    fn unassigned_bedrock_objective_preserves_an_occupied_sidebar() {
        let mut board = BedrockScoreboardBuilder::new()
            .objective("displayed", "Displayed", BedrockSortOrder::Ascending)
            .objective("unassigned", "Unassigned", BedrockSortOrder::Ascending)
            .build();

        assert!(board.objective_packets("displayed").iter().any(|packet| {
            matches!(packet, BedrockObjectivePacket::Display(display) if display.display_slot_name == "sidebar")
        }));

        board
            .display_slots
            .insert(BedrockDisplaySlot::Sidebar, "displayed".into());
        assert!(
            !board
                .objective_packets("unassigned")
                .iter()
                .any(|packet| { matches!(packet, BedrockObjectivePacket::Display(_)) })
        );
    }

    #[test]
    fn implicit_bedrock_sidebar_survives_updates_replay_and_explicit_clear() {
        fn displayed_names(board: &BedrockScoreboard) -> Vec<String> {
            board
                .objectives
                .keys()
                .flat_map(|name| board.objective_packets(name))
                .filter_map(|packet| match packet {
                    BedrockObjectivePacket::Display(display) => Some(display.objective_name),
                    _ => None,
                })
                .collect()
        }

        let mut board = BedrockScoreboardBuilder::new()
            .objective("first", "First", BedrockSortOrder::Ascending)
            .objective("second", "Second", BedrockSortOrder::Ascending)
            .build();
        assert_eq!(displayed_names(&board), ["first"]);
        assert!(board.display_slots.is_empty());
        board.insert_objective(BedrockObjective {
            name: "second".into(),
            display_name: "Updated".into(),
            sort_order: BedrockSortOrder::Descending,
        });
        assert_eq!(displayed_names(&board.clone()), ["first"]);
        board.set_display_slot(BedrockDisplaySlot::Sidebar, Some("second"));
        assert_eq!(displayed_names(&board), ["second"]);
        board.set_display_slot(BedrockDisplaySlot::Sidebar, None);
        board.insert_objective(BedrockObjective {
            name: "third".into(),
            display_name: "Third".into(),
            sort_order: BedrockSortOrder::Ascending,
        });
        assert!(displayed_names(&board.clone()).is_empty());
        assert!(board.display_slots.is_empty());

        let list_only = BedrockScoreboardBuilder::new()
            .objective("list", "List", BedrockSortOrder::Ascending)
            .display_slot(BedrockDisplaySlot::PlayerList, "list")
            .build();
        let slots: Vec<_> = list_only
            .objective_packets("list")
            .into_iter()
            .filter_map(|packet| match packet {
                BedrockObjectivePacket::Display(display) => Some(display.display_slot_name),
                _ => None,
            })
            .collect();
        assert_eq!(slots, ["list"]);
    }
}
