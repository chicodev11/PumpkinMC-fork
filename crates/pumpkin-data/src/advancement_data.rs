use crate::item_stack::ItemStack;
use crate::translation::java::{
    CHAT_TYPE_ADVANCEMENT_CHALLENGE, CHAT_TYPE_ADVANCEMENT_GOAL, CHAT_TYPE_ADVANCEMENT_TASK,
};
use crate::{ADVANCEMENT_TREE, Advancement};
use pumpkin_util::identifier::Identifier;
use pumpkin_util::text::TextComponent;
use pumpkin_util::text::color::NamedColor;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Display;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

#[derive(Clone)]
pub struct AdvancementDisplay {
    pub title: &'static str,
    pub description: &'static str,
    pub item_icon: ItemStack,
    pub frame_type: FrameType,
    pub background_texture: Option<&'static str>,
    pub show_toast: bool,
    pub hidden: bool,
    pub announce_to_chat: bool,
    pub x: f32,
    pub y: f32,
    /// A plugin advancement's own title, used instead of the `title` translation key.
    pub title_text: Option<TextComponent>,
    /// A plugin advancement's own description, used instead of the `description` key.
    pub description_text: Option<TextComponent>,
}

impl AdvancementDisplay {
    #[allow(deprecated)]
    pub fn get_title(&self) -> TextComponent {
        self.title_text
            .clone()
            .unwrap_or_else(|| TextComponent::translate(self.title, []))
    }

    #[allow(deprecated)]
    pub fn get_description(&self) -> TextComponent {
        self.description_text
            .clone()
            .unwrap_or_else(|| TextComponent::translate(self.description, []))
    }

    pub fn has_background(&self) -> bool {
        self.background_texture.is_some()
    }
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        title: &'static str,
        description: &'static str,
        item_icon: ItemStack,
        frame_type: FrameType,
        background_texture: Option<&'static str>,
        show_toast: bool,
        hidden: bool,
        announce_to_chat: bool,
        x: f32,
        y: f32,
    ) -> Self {
        Self {
            title,
            description,
            frame_type,
            item_icon,
            background_texture,
            show_toast,
            hidden,
            announce_to_chat,
            x,
            y,
            title_text: None,
            description_text: None,
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize, Default, Debug)]
#[repr(i32)]
#[serde(rename_all = "lowercase")]
pub enum FrameType {
    #[default]
    Task = 0,
    Challenge = 1,
    Goal = 2,
}

impl FrameType {
    pub fn get_color(&self) -> NamedColor {
        match self {
            FrameType::Task => NamedColor::Green,
            FrameType::Challenge => NamedColor::DarkPurple,
            FrameType::Goal => NamedColor::Green,
        }
    }

    pub fn get_translation(&self) -> &'static str {
        match self {
            FrameType::Task => CHAT_TYPE_ADVANCEMENT_TASK,
            FrameType::Challenge => CHAT_TYPE_ADVANCEMENT_CHALLENGE,
            FrameType::Goal => CHAT_TYPE_ADVANCEMENT_GOAL,
        }
    }
}

#[derive(Clone)]
pub struct AdvancementReward {
    pub experience: i32,
    /// Loot tables rolled for the player on completion (vanilla `AdvancementRewards.loot`).
    pub loot: &'static [&'static str],
    /// Recipe ids the player learns on completion (vanilla `AdvancementRewards.recipes`).
    pub recipes: &'static [&'static str],
    /// Function run as the player on completion (vanilla `AdvancementRewards.function`).
    pub function: Option<&'static str>,
}

pub struct AdvancementNode {
    pub children: Vec<usize>,
    pub parent: Option<usize>,
    pub value: &'static Advancement,
}

impl AdvancementNode {
    pub fn add_child(&mut self, child: usize) {
        self.children.push(child);
    }

    #[must_use]
    pub fn new(value: &'static Advancement, parent: Option<usize>) -> Self {
        Self {
            value,
            parent,
            children: Vec::new(),
        }
    }

    #[inline]
    #[must_use]
    pub const fn has_display(&self) -> bool {
        self.value.display.is_some()
    }

    pub fn root(&self) -> &AdvancementNode {
        let mut advancement_node = self;
        while let Some(parent) = &advancement_node.parent {
            advancement_node = &advancement_tree().nodes_vector[*parent];
        }
        advancement_node
    }
}

impl PartialEq<Self> for AdvancementNode {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for AdvancementNode {}

impl Display for AdvancementNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.value.id)
    }
}
impl Hash for AdvancementNode {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

#[derive(Default)]
pub struct AdvancementTree {
    pub nodes: BTreeMap<Identifier, usize>,
    pub nodes_vector: Vec<AdvancementNode>,
    pub roots: Vec<usize>,
    pub tasks: Vec<usize>,
}

impl AdvancementTree {
    pub fn get_node_from_id(&self, id: &Identifier) -> Option<&AdvancementNode> {
        if let Some(idx) = self.nodes.get(id) {
            self.nodes_vector.get(*idx)
        } else {
            None
        }
    }

    pub fn get_node_from_idx(&self, idx: usize) -> Option<&AdvancementNode> {
        self.nodes_vector.get(idx)
    }

    pub fn get_idx(&self, id: &Identifier) -> Option<usize> {
        self.nodes.get(id).copied()
    }
}

#[derive(Serialize)]
pub struct AdvancementProgressData {
    pub id: Identifier,
    pub progress: Vec<Criteria>,
}

#[derive(Serialize)]
pub struct Criteria {
    pub criterion_id: Arc<str>,
    pub achieve_date: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdvancementCriterion {
    pub name: &'static str,
    pub trigger: &'static str,
    pub conditions: AdvancementCondition,
    /// The criterion's `conditions` as vanilla wrote them, parsed like a datapack's.
    pub conditions_json: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum AdvancementCondition {
    #[default]
    Empty,
    InventoryChanged(&'static InventoryChangedCondition),
    RecipeUnlocked(&'static str),
    RecipeCrafted(&'static str),
    PlayerGeneratesContainerLoot(&'static str),
    ChangedDimension {
        from: Option<&'static str>,
        to: Option<&'static str>,
    },
    ConsumeItem(ItemCondition),
    PlacedBlock {
        block: Option<&'static str>,
        item: Option<&'static str>,
    },
    EnterBlock(&'static str),
    SlideDownBlock(&'static str),
    PlayerKilledEntity(EntityCondition),
    BredAnimals(&'static BredAnimalsCondition),
    TameAnimal(EntityCondition),
    FilledBucket(&'static str),
    FishingRodHooked(ItemCondition),
    UsingItem {
        item: ItemCondition,
        looking_at: Option<&'static str>,
    },
    UsedTotem(ItemCondition),
    EntityHurtPlayer(DamageCondition),
    PlayerHurtEntity(DamageCondition),
    TargetHit(TargetHitCondition),
    ConstructBeacon(BeaconCondition),
    AllayDropItemOnBlock(&'static ItemUsedOnBlockCondition),
    ThrownItemPickedUpByPlayer(EntityCondition),
    ItemUsedOnBlock(&'static ItemUsedOnBlockCondition),
    Location(&'static LocationCondition),
    KilledByArrow,
    SleptInBed,
    EntityKilledPlayer,
    UsedEnderEye,
    CuredZombieVillager,
    VillagerTrade,
    EnchantedItem,
    BrewedPotion,
    ItemDurabilityChanged {
        item: ItemCondition,
        vehicle_type: Option<&'static str>,
    },
    Levitation {
        distance_y_min: Option<f64>,
    },
    FallFromHeight {
        distance_y_min: Option<f64>,
    },
    FallAfterExplosion {
        distance_y_min: Option<f64>,
        cause_entity: Option<&'static str>,
    },
    NetherTravel {
        distance_horizontal_min: Option<f64>,
    },
    RideEntityInLava {
        distance_horizontal_min: Option<f64>,
        dimension: Option<&'static str>,
        vehicle_type: Option<&'static str>,
    },
    ShotCrossbow(ItemCondition),
    AvoidVibration,
    BeeNestDestroyed {
        block: Option<&'static str>,
        num_bees_inside: Option<i32>,
    },
    ChanneledLightning {
        victim_type: Option<&'static str>,
    },
    LightningStrike {
        bystander_type: Option<&'static str>,
        blocks_set_on_fire: Option<i32>,
        distance_max: Option<f64>,
    },
    KillMobNearSculkCatalyst,
    HeroOfTheVillage,
    PlayerInteractedWithEntity {
        entity: Option<EntityCondition>,
        item: Option<ItemCondition>,
        player: Option<EntityCondition>,
    },
    ThrownItemPickedUpByEntity {
        entity: Option<EntityCondition>,
        item: Option<ItemCondition>,
        player: Option<EntityCondition>,
    },
    PlayerShearedEquipment {
        entity: Option<EntityCondition>,
        item: Option<ItemCondition>,
    },
    StartedRiding(Option<EntityCondition>),
    SummonedEntity(EntityCondition),
    CrafterRecipeCrafted(&'static str),
    EffectsChanged {
        effects: &'static [MobEffectCondition],
        source: Option<EntityCondition>,
    },
    SpearMobs {
        count: Option<i32>,
    },
    Impossible,
    Tick,
    Custom(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct InventoryChangedCondition {
    pub items: &'static [ItemCondition],
    pub slots: Option<InventorySlotsCondition>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ItemCondition {
    pub items: &'static [&'static str],
    pub tag: Option<&'static str>,
    pub count_min: Option<i64>,
    pub count_max: Option<i64>,
    pub durability_min: Option<i64>,
    pub durability_max: Option<i64>,
    pub enchantments: &'static [EnchantmentCondition],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnchantmentCondition {
    pub enchantment: &'static str,
    pub min_level: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct InventorySlotsCondition {
    pub empty_min: Option<i64>,
    pub empty_max: Option<i64>,
    pub full_min: Option<i64>,
    pub full_max: Option<i64>,
    pub occupied_min: Option<i64>,
    pub occupied_max: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ItemUsedOnBlockCondition {
    pub blocks: &'static [&'static str],
    pub block_tag: Option<&'static str>,
    pub items: &'static [&'static str],
    pub item_tag: Option<&'static str>,
    pub state_key: Option<&'static str>,
    pub state_value: Option<&'static str>,
    pub smokey: Option<bool>,
    pub biome: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct LocationCondition {
    pub biome: Option<&'static str>,
    pub dimension: Option<&'static str>,
    pub block: Option<&'static str>,
    pub can_see_sky: Option<bool>,
    pub smokey: Option<bool>,
    pub structure: Option<&'static str>,
    pub stepping_on: Option<&'static str>,
    pub feet_item: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct EntityCondition {
    pub entity_type: Option<&'static str>,
    pub tag: Option<&'static str>,
    pub is_baby: Option<bool>,
    pub distance_horizontal_min: Option<f64>,
    pub distance_horizontal_max: Option<f64>,
    pub distance_absolute_min: Option<f64>,
    pub distance_absolute_max: Option<f64>,
    pub vehicle_type: Option<&'static str>,
    pub vehicle_tag: Option<&'static str>,
    pub passenger_type: Option<&'static str>,
    pub stepping_on: Option<&'static str>,
    pub looking_at: Option<&'static str>,
    pub feet_item: Option<&'static str>,
    pub safe_armor_disallowed: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MobEffectCondition {
    pub effect: &'static str,
    pub amplifier_min: Option<i32>,
    pub amplifier_max: Option<i32>,
    pub duration_min: Option<i32>,
    pub duration_max: Option<i32>,
    pub ambient: Option<bool>,
    pub visible: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BredAnimalsCondition {
    pub parent: Option<EntityCondition>,
    pub partner: Option<EntityCondition>,
    pub child: Option<EntityCondition>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DamageCondition {
    pub blocked: Option<bool>,
    pub is_projectile: Option<bool>,
    pub is_mace_smash: Option<bool>,
    pub direct_entity: Option<&'static str>,
    pub dealt_min: Option<f64>,
    pub taken_min: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct TargetHitCondition {
    pub signal_strength: Option<i32>,
    pub distance_min: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BeaconCondition {
    pub level_min: Option<i32>,
}
/// Represents the requirements needed to complete an advancement.
/// To mark as done, at least one criterion from each requirement group must be satisfied.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AdvancementRequirement {
    pub requirements: Vec<Vec<Arc<str>>>,
}

impl AdvancementRequirement {
    pub fn from_const(static_requirements: &[&[&str]]) -> Self {
        let requirements = static_requirements
            .iter()
            .map(|inner| inner.iter().map(|s| Arc::from(*s)).collect())
            .collect();
        AdvancementRequirement { requirements }
    }

    /// test if the requirements is complete
    pub fn test(&self, predicate: impl Fn(&str) -> bool) -> bool {
        if self.requirements.is_empty() {
            false
        } else {
            for requirement in &self.requirements {
                if !Self::any_match(requirement, &predicate) {
                    return false;
                }
            }
            true
        }
    }

    /// check if any test pass
    fn any_match(requirements: &Vec<Arc<str>>, predicate: impl Fn(&str) -> bool) -> bool {
        for requirement in requirements {
            if predicate(requirement) {
                return true;
            }
        }
        false
    }

    pub fn names(&self) -> Vec<Arc<str>> {
        self.requirements.iter().flatten().cloned().collect()
    }
}
pub trait Criterion {}

/// The tree in use once plugins added or removed advancements; `None` is the vanilla tree.
static CURRENT_TREE: RwLock<Option<&'static AdvancementTree>> = RwLock::new(None);
/// Plugin advancements in registration order (a parent always before its children).
static PLUGIN_ADVANCEMENTS: Mutex<Vec<&'static Advancement>> = Mutex::new(Vec::new());
/// Advancements from datapacks (new ids and overrides of vanilla ones), set on every datapack
/// load like vanilla `ServerAdvancementManager`. Lock order: plugins, then datapacks.
static DATAPACK_ADVANCEMENTS: Mutex<Vec<&'static Advancement>> = Mutex::new(Vec::new());

/// The advancement tree in use: vanilla's, plus the advancements plugins registered.
#[must_use]
pub fn advancement_tree() -> &'static AdvancementTree {
    CURRENT_TREE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .unwrap_or(&ADVANCEMENT_TREE)
}

/// Finds an advancement (vanilla or plugin) by its id; no namespace means `minecraft`.
#[must_use]
pub fn find_advancement(id: &str) -> Option<&'static Advancement> {
    let id = Identifier::parse(id).ok()?;
    advancement_tree()
        .get_node_from_id(&id)
        .map(|node| node.value)
}

/// Every advancement id in the tree in use (vanilla and plugin).
#[must_use]
pub fn advancement_ids() -> Vec<Identifier> {
    advancement_tree().nodes.keys().cloned().collect()
}

/// Display of a plugin advancement.
pub struct PluginAdvancementDisplay {
    pub title: TextComponent,
    pub description: TextComponent,
    pub icon: ItemStack,
    pub frame: FrameType,
    pub background: Option<String>,
    pub show_toast: bool,
    pub hidden: bool,
    pub announce_to_chat: bool,
    pub x: f32,
    pub y: f32,
}

/// An advancement a plugin adds without a datapack (Paper `UnsafeValues#loadAdvancement`).
pub struct PluginAdvancement {
    pub id: Identifier,
    pub parent: Option<Identifier>,
    pub display: Option<PluginAdvancementDisplay>,
    /// Criterion names; plugins grant them (vanilla `minecraft:impossible` trigger).
    pub criteria: Vec<String>,
    /// Groups of criteria where one per group is needed; empty means every criterion.
    pub requirements: Vec<Vec<String>>,
    /// Experience given on completion.
    pub experience: i32,
    /// Recipe ids learned on completion (vanilla `AdvancementRewards.recipes`).
    pub recipes: Vec<String>,
}

/// An advancement from a datapack `advancement/` folder (vanilla `Advancement.CODEC`).
pub struct DatapackAdvancement {
    pub id: Identifier,
    pub parent: Option<Identifier>,
    /// Its position is computed with the rest of its tab (vanilla `TreeNodePosition`).
    pub display: Option<PluginAdvancementDisplay>,
    /// Criterion names with their trigger ids, in file order.
    pub criteria: Vec<(String, String)>,
    /// Groups of criteria where one per group is needed; empty means every criterion.
    pub requirements: Vec<Vec<String>>,
    pub experience: i32,
    pub loot: Vec<String>,
    pub recipes: Vec<String>,
    pub function: Option<String>,
    pub sends_telemetry_event: bool,
}

fn leak_str(value: &str) -> &'static str {
    Box::leak(value.to_owned().into_boxed_str())
}

fn leak_strs(values: &[String]) -> &'static [&'static str] {
    Box::leak(
        values
            .iter()
            .map(|value| leak_str(value))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    )
}

fn leak_display(display: PluginAdvancementDisplay) -> &'static AdvancementDisplay {
    Box::leak(Box::new(AdvancementDisplay {
        title: "",
        description: "",
        item_icon: display.icon,
        frame_type: display.frame,
        background_texture: display.background.as_deref().map(leak_str),
        show_toast: display.show_toast,
        hidden: display.hidden,
        announce_to_chat: display.announce_to_chat,
        x: display.x,
        y: display.y,
        title_text: Some(display.title),
        description_text: Some(display.description),
    }))
}

fn leak_datapack_advancement(def: DatapackAdvancement) -> &'static Advancement {
    let names: Vec<String> = def.criteria.iter().map(|(name, _)| name.clone()).collect();
    let criteria = leak_strs(&names);
    let requirements: Vec<&'static [&'static str]> = if def.requirements.is_empty() {
        // Vanilla `AdvancementRequirements.allOf(criteria.keySet())`.
        criteria
            .iter()
            .map(|c| -> &'static [&'static str] { Box::leak(Box::new([*c])) })
            .collect()
    } else {
        def.requirements
            .iter()
            .map(|group| leak_strs(group))
            .collect()
    };
    let criteria_definitions: &'static [AdvancementCriterion] = Box::leak(
        criteria
            .iter()
            .zip(&def.criteria)
            .map(|(name, (_, trigger))| AdvancementCriterion {
                name,
                trigger: leak_str(trigger),
                conditions: AdvancementCondition::Empty,
                conditions_json: "{}",
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    Box::leak(Box::new(Advancement {
        id: def.id,
        parent: def.parent,
        send_telemetry: def.sends_telemetry_event,
        display: def.display.map(leak_display),
        reward: Box::leak(Box::new(AdvancementReward {
            experience: def.experience,
            loot: leak_strs(&def.loot),
            recipes: leak_strs(&def.recipes),
            function: def.function.as_deref().map(leak_str),
        })),
        requirements: Box::leak(requirements.into_boxed_slice()),
        criteria,
        criteria_definitions,
    }))
}

fn leak_plugin_advancement(def: PluginAdvancement) -> &'static Advancement {
    let criteria: &'static [&'static str] = Box::leak(
        def.criteria
            .iter()
            .map(|c| leak_str(c))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let requirements: Vec<&'static [&'static str]> = if def.requirements.is_empty() {
        criteria
            .iter()
            .map(|c| -> &'static [&'static str] { Box::leak(Box::new([*c])) })
            .collect()
    } else {
        def.requirements
            .iter()
            .map(|group| {
                &*Box::leak(
                    group
                        .iter()
                        .map(|c| leak_str(c))
                        .collect::<Vec<_>>()
                        .into_boxed_slice(),
                )
            })
            .collect()
    };
    let criteria_definitions: &'static [AdvancementCriterion] = Box::leak(
        criteria
            .iter()
            .map(|name| AdvancementCriterion {
                name,
                trigger: "minecraft:impossible",
                conditions: AdvancementCondition::Empty,
                conditions_json: "{}",
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let display = def.display.map(leak_display);
    Box::leak(Box::new(Advancement {
        id: def.id,
        parent: def.parent,
        send_telemetry: false,
        display,
        reward: Box::leak(Box::new(AdvancementReward {
            experience: def.experience,
            loot: &[],
            function: None,
            recipes: Box::leak(
                def.recipes
                    .iter()
                    .map(|recipe| leak_str(recipe))
                    .collect::<Vec<_>>()
                    .into_boxed_slice(),
            ),
        })),
        requirements: Box::leak(requirements.into_boxed_slice()),
        criteria,
        criteria_definitions,
    }))
}

/// Builds the tree in use like vanilla `AdvancementTree.addAll`: vanilla's advancements (a
/// datapack one with the same id replaces it), then the other datapack advancements, each
/// inserted once its parent is in (the rest are dropped and returned), then the plugin
/// advancements. Tabs that hold datapack advancements are laid out again (vanilla
/// `TreeNodePosition`); plugin advancements keep their own position.
///
/// Each rebuilt tree is leaked, since players and packets hold `'static` references into it;
/// datapacks and plugins change advancements rarely (start-up, `/reload`).
fn rebuild_tree(plugins: &[&'static Advancement]) -> Vec<Identifier> {
    let datapack = DATAPACK_ADVANCEMENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let vanilla = &*ADVANCEMENT_TREE;
    if datapack.is_empty() && plugins.is_empty() {
        *CURRENT_TREE.write().unwrap_or_else(PoisonError::into_inner) = None;
        return Vec::new();
    }
    let mut tree = AdvancementTree::default();
    let mut dropped = Vec::new();
    if datapack.is_empty() {
        tree.nodes = vanilla.nodes.clone();
        tree.nodes_vector = vanilla
            .nodes_vector
            .iter()
            .map(|node| AdvancementNode {
                children: node.children.clone(),
                parent: node.parent,
                value: node.value,
            })
            .collect();
        tree.roots = vanilla.roots.clone();
        tree.tasks = vanilla.tasks.clone();
    } else {
        let overrides: BTreeMap<&Identifier, &'static Advancement> =
            datapack.iter().map(|a| (&a.id, *a)).collect();
        let mut pending: Vec<&'static Advancement> = vanilla
            .nodes_vector
            .iter()
            .map(|node| overrides.get(&node.value.id).copied().unwrap_or(node.value))
            .collect();
        pending.extend(
            datapack
                .iter()
                .filter(|a| !vanilla.nodes.contains_key(&a.id))
                .copied(),
        );
        // Vanilla `addAll`: insert whatever has its parent in, until nothing more fits.
        loop {
            let before = pending.len();
            pending.retain(|advancement| !try_insert(&mut tree, advancement, false));
            if pending.is_empty() || pending.len() == before {
                break;
            }
        }
        dropped = pending.iter().map(|a| a.id.clone()).collect();
    }
    let datapack_roots: Vec<usize> = {
        let mut roots = Vec::new();
        for advancement in &datapack {
            if let Some(mut idx) = tree.get_idx(&advancement.id) {
                while let Some(parent) = tree.nodes_vector[idx].parent {
                    idx = parent;
                }
                if !roots.contains(&idx) {
                    roots.push(idx);
                }
            }
        }
        roots
    };
    let plugin_start = tree.nodes_vector.len();
    for advancement in plugins {
        // A plugin advancement whose parent is gone (a datapack reload) becomes a root.
        try_insert(&mut tree, advancement, true);
    }
    for root in datapack_roots {
        if tree.nodes_vector[root].has_display() {
            for (idx, x, y) in TreeNodePosition::run(&tree, root) {
                if idx < plugin_start {
                    set_location(&mut tree, idx, x, y);
                }
            }
        }
    }
    *CURRENT_TREE.write().unwrap_or_else(PoisonError::into_inner) = Some(Box::leak(Box::new(tree)));
    dropped
}

/// Vanilla `AdvancementTree.tryInsert`; with `orphan_as_root` a missing parent makes a root
/// instead of failing.
fn try_insert(
    tree: &mut AdvancementTree,
    advancement: &'static Advancement,
    orphan_as_root: bool,
) -> bool {
    let parent = match &advancement.parent {
        Some(parent) => match tree.nodes.get(parent) {
            Some(idx) => Some(*idx),
            None if orphan_as_root => None,
            None => return false,
        },
        None => None,
    };
    let idx = tree.nodes_vector.len();
    tree.nodes_vector
        .push(AdvancementNode::new(advancement, parent));
    tree.nodes.insert(advancement.id.clone(), idx);
    if let Some(parent) = parent {
        tree.nodes_vector[parent].add_child(idx);
        tree.tasks.push(idx);
    } else {
        tree.roots.push(idx);
    }
    true
}

/// Moves a node to its laid-out position, with a copy of its advancement when it changes.
fn set_location(tree: &mut AdvancementTree, idx: usize, x: f32, y: f32) {
    let advancement = tree.nodes_vector[idx].value;
    let Some(display) = advancement.display else {
        return;
    };
    #[expect(clippy::float_cmp, reason = "same layout, nothing to copy")]
    if display.x == x && display.y == y {
        return;
    }
    let mut moved = display.clone();
    moved.x = x;
    moved.y = y;
    tree.nodes_vector[idx].value = Box::leak(Box::new(Advancement {
        id: advancement.id.clone(),
        parent: advancement.parent.clone(),
        send_telemetry: advancement.send_telemetry,
        display: Some(Box::leak(Box::new(moved))),
        reward: advancement.reward,
        requirements: advancement.requirements,
        criteria: advancement.criteria,
        criteria_definitions: advancement.criteria_definitions,
    }));
}

/// Vanilla `TreeNodePosition` (the Buchheim/Walker tree layout of one advancement tab), the
/// same as the codegen that placed vanilla's advancements; advancements without a display are
/// skipped and their children placed under the nearest shown ancestor.
struct TreeNodePosition {
    node: usize,
    parent: Option<usize>,
    previous_sibling: Option<usize>,
    child_index: usize,
    children: Vec<usize>,
    ancestor: usize,
    thread: Option<usize>,
    x: i32,
    y: f32,
    mod_field: f32,
    change: f32,
    shift: f32,
}

impl TreeNodePosition {
    const fn new(
        node: usize,
        parent: Option<usize>,
        previous_sibling: Option<usize>,
        child_index: usize,
        own_idx: usize,
        x: i32,
    ) -> Self {
        Self {
            node,
            parent,
            previous_sibling,
            child_index,
            children: Vec::new(),
            ancestor: own_idx,
            thread: None,
            x,
            y: -1.0,
            mod_field: 0.0,
            change: 0.0,
            shift: 0.0,
        }
    }

    /// Vanilla `TreeNodePosition.run`: the positions (tree index, x, y) of every shown
    /// advancement under `root`.
    fn run(tree: &AdvancementTree, root: usize) -> Vec<(usize, f32, f32)> {
        let mut nodes = vec![Self::new(root, None, None, 1, 0, 0)];
        let mut previous = None;
        for &child in &tree.nodes_vector[root].children {
            previous = Self::add_child(&mut nodes, tree, 0, child, previous);
        }
        Self::first_walk(&mut nodes, 0);
        let root_y = nodes[0].y;
        let min = Self::second_walk(&mut nodes, 0, 0.0, 0, root_y);
        if min < 0.0 {
            for node in &mut nodes {
                node.y -= min;
            }
        }
        #[expect(clippy::cast_precision_loss, reason = "tree depth")]
        nodes
            .iter()
            .map(|node| (node.node, node.x as f32, node.y))
            .collect()
    }

    fn add_child(
        nodes: &mut Vec<Self>,
        tree: &AdvancementTree,
        parent: usize,
        tree_idx: usize,
        mut previous: Option<usize>,
    ) -> Option<usize> {
        let tree_node = &tree.nodes_vector[tree_idx];
        if tree_node.has_display() {
            let idx = nodes.len();
            let child_index = nodes[parent].children.len() + 1;
            let x = nodes[parent].x + 1;
            nodes[parent].children.push(idx);
            nodes.push(Self::new(
                tree_idx,
                Some(parent),
                previous,
                child_index,
                idx,
                x,
            ));
            let mut child_previous = None;
            for &child in &tree_node.children {
                child_previous = Self::add_child(nodes, tree, idx, child, child_previous);
            }
            Some(idx)
        } else {
            for &child in &tree_node.children {
                previous = Self::add_child(nodes, tree, parent, child, previous);
            }
            previous
        }
    }

    fn first_walk(nodes: &mut [Self], idx: usize) {
        let num_children = nodes[idx].children.len();
        if num_children == 0 {
            nodes[idx].y = nodes[idx]
                .previous_sibling
                .map_or(0.0, |previous| nodes[previous].y + 1.0);
            return;
        }
        let mut default_ancestor: Option<usize> = None;
        for i in 0..num_children {
            let child = nodes[idx].children[i];
            Self::first_walk(nodes, child);
            let ancestor = default_ancestor.unwrap_or(child);
            default_ancestor = Some(Self::apportion(nodes, child, ancestor));
        }
        Self::execute_shifts(nodes, idx);
        let first = nodes[idx].children[0];
        let last = nodes[idx].children[num_children - 1];
        let midpoint = (nodes[first].y + nodes[last].y) / 2.0;
        if let Some(previous) = nodes[idx].previous_sibling {
            nodes[idx].y = nodes[previous].y + 1.0;
            nodes[idx].mod_field = nodes[idx].y - midpoint;
        } else {
            nodes[idx].y = midpoint;
        }
    }

    fn second_walk(nodes: &mut [Self], idx: usize, mod_sum: f32, depth: i32, mut min: f32) -> f32 {
        nodes[idx].y += mod_sum;
        nodes[idx].x = depth;
        if nodes[idx].y < min {
            min = nodes[idx].y;
        }
        let current_mod = nodes[idx].mod_field;
        for i in 0..nodes[idx].children.len() {
            let child = nodes[idx].children[i];
            min = Self::second_walk(nodes, child, mod_sum + current_mod, depth + 1, min);
        }
        min
    }

    fn execute_shifts(nodes: &mut [Self], idx: usize) {
        let mut shift = 0.0;
        let mut change = 0.0;
        for i in (0..nodes[idx].children.len()).rev() {
            let child = nodes[idx].children[i];
            nodes[child].y += shift;
            nodes[child].mod_field += shift;
            change += nodes[child].change;
            shift += nodes[child].shift + change;
        }
    }

    fn previous_or_thread(nodes: &[Self], idx: usize) -> Option<usize> {
        nodes[idx]
            .thread
            .or_else(|| nodes[idx].children.first().copied())
    }

    fn next_or_thread(nodes: &[Self], idx: usize) -> Option<usize> {
        nodes[idx]
            .thread
            .or_else(|| nodes[idx].children.last().copied())
    }

    fn apportion(nodes: &mut [Self], idx: usize, mut default_ancestor: usize) -> usize {
        let Some(previous) = nodes[idx].previous_sibling else {
            return default_ancestor;
        };
        let Some(parent) = nodes[idx].parent else {
            return default_ancestor;
        };
        let mut inner_right = idx;
        let mut outer_right = idx;
        let mut inner_left = previous;
        let mut outer_left = nodes[parent].children[0];
        let mut shift_inner_right = nodes[idx].mod_field;
        let mut shift_outer_right = nodes[idx].mod_field;
        let mut shift_inner_left = nodes[inner_left].mod_field;
        let mut shift_outer_left = nodes[outer_left].mod_field;
        while let Some(next_inner_left) = Self::next_or_thread(nodes, inner_left)
            && let Some(next_inner_right) = Self::previous_or_thread(nodes, inner_right)
        {
            inner_left = next_inner_left;
            inner_right = next_inner_right;
            // Both exist whenever the inner contours do (vanilla dereferences them).
            let (Some(next_outer_left), Some(next_outer_right)) = (
                Self::previous_or_thread(nodes, outer_left),
                Self::next_or_thread(nodes, outer_right),
            ) else {
                break;
            };
            outer_left = next_outer_left;
            outer_right = next_outer_right;
            nodes[outer_right].ancestor = idx;
            let shift = (nodes[inner_left].y + shift_inner_left)
                - (nodes[inner_right].y + shift_inner_right)
                + 1.0;
            if shift > 0.0 {
                let ancestor = Self::get_ancestor(nodes, inner_left, idx, default_ancestor);
                Self::move_subtree(nodes, ancestor, idx, shift);
                shift_inner_right += shift;
                shift_outer_right += shift;
            }
            shift_inner_left += nodes[inner_left].mod_field;
            shift_inner_right += nodes[inner_right].mod_field;
            shift_outer_left += nodes[outer_left].mod_field;
            shift_outer_right += nodes[outer_right].mod_field;
        }
        if let Some(next_inner_left) = Self::next_or_thread(nodes, inner_left)
            && Self::next_or_thread(nodes, outer_right).is_none()
        {
            nodes[outer_right].thread = Some(next_inner_left);
            nodes[outer_right].mod_field += shift_inner_left - shift_outer_right;
        } else {
            if let Some(next_inner_right) = Self::previous_or_thread(nodes, inner_right)
                && Self::previous_or_thread(nodes, outer_left).is_none()
            {
                nodes[outer_left].thread = Some(next_inner_right);
                nodes[outer_left].mod_field += shift_inner_right - shift_outer_left;
            }
            default_ancestor = idx;
        }
        default_ancestor
    }

    fn move_subtree(nodes: &mut [Self], left: usize, right: usize, shift: f32) {
        #[expect(clippy::cast_precision_loss, reason = "sibling counts")]
        let subtrees = nodes[right].child_index as f32 - nodes[left].child_index as f32;
        if subtrees != 0.0 {
            nodes[right].change -= shift / subtrees;
            nodes[left].change += shift / subtrees;
        }
        nodes[right].shift += shift;
        nodes[right].y += shift;
        nodes[right].mod_field += shift;
    }

    fn get_ancestor(nodes: &[Self], idx: usize, other: usize, default_ancestor: usize) -> usize {
        let ancestor = nodes[idx].ancestor;
        let in_same_parent = nodes[other]
            .parent
            .is_some_and(|parent| nodes[parent].children.contains(&ancestor));
        if in_same_parent {
            ancestor
        } else {
            default_ancestor
        }
    }
}

/// Sets the datapack advancements (vanilla `ServerAdvancementManager` on load and `/reload`)
/// and rebuilds the tree in use. Returns the advancements dropped because their parent is
/// missing (vanilla logs them as "Couldn't load advancements"). Online players then need
/// their advancements resent.
pub fn set_datapack_advancements(defs: Vec<DatapackAdvancement>) -> Vec<Identifier> {
    let leaked: Vec<&'static Advancement> =
        defs.into_iter().map(leak_datapack_advancement).collect();
    *DATAPACK_ADVANCEMENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = leaked;
    let plugins = PLUGIN_ADVANCEMENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    rebuild_tree(&plugins)
}

/// Whether `id` is an advancement a datapack defines (a new one or a vanilla override).
#[must_use]
pub fn is_datapack_advancement(id: &Identifier) -> bool {
    DATAPACK_ADVANCEMENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|a| &a.id == id)
}

/// Adds (or replaces) a plugin advancement. Its parent must already exist; vanilla
/// advancements cannot be replaced. Online players then need their advancements resent.
pub fn register_plugin_advancement(def: PluginAdvancement) -> Result<(), String> {
    if ADVANCEMENT_TREE.nodes.contains_key(&def.id) {
        return Err(format!("{} is a vanilla advancement", def.id));
    }
    if is_datapack_advancement(&def.id) {
        return Err(format!("{} is a datapack advancement", def.id));
    }
    if def.criteria.is_empty() {
        return Err("an advancement needs at least one criterion".to_string());
    }
    for group in &def.requirements {
        if let Some(unknown) = group.iter().find(|c| !def.criteria.contains(c)) {
            return Err(format!("requirement {unknown} is not one of the criteria"));
        }
    }
    let mut plugins = PLUGIN_ADVANCEMENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let existing = plugins.iter().position(|a| a.id == def.id);
    if let Some(parent) = &def.parent {
        let known = ADVANCEMENT_TREE.nodes.contains_key(parent)
            || is_datapack_advancement(parent)
            || plugins[..existing.unwrap_or(plugins.len())]
                .iter()
                .any(|a| &a.id == parent);
        if !known {
            return Err(format!(
                "parent {parent} is not registered (register it first)"
            ));
        }
    }
    let advancement = leak_plugin_advancement(def);
    if let Some(index) = existing {
        plugins[index] = advancement;
    } else {
        plugins.push(advancement);
    }
    rebuild_tree(&plugins);
    Ok(())
}

/// Removes a plugin advancement and the plugin advancements under it; returns the ids removed.
pub fn unregister_plugin_advancement(id: &Identifier) -> Vec<Identifier> {
    let mut plugins = PLUGIN_ADVANCEMENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let mut removed: Vec<Identifier> = Vec::new();
    if plugins.iter().any(|a| &a.id == id) {
        removed.push(id.clone());
        // Registration order puts parents first, so one pass finds every descendant.
        for advancement in plugins.iter() {
            if advancement
                .parent
                .as_ref()
                .is_some_and(|parent| removed.contains(parent))
            {
                removed.push(advancement.id.clone());
            }
        }
    }
    if !removed.is_empty() {
        plugins.retain(|a| !removed.contains(&a.id));
        rebuild_tree(&plugins);
    }
    removed
}

#[cfg(test)]
mod plugin_advancement_tests {
    use super::*;

    /// The tree in use is global; tests that change it run one at a time.
    static TREE_LOCK: Mutex<()> = Mutex::new(());

    fn def(id: &str, parent: Option<&str>) -> PluginAdvancement {
        PluginAdvancement {
            id: Identifier::parse(id).unwrap(),
            parent: parent.map(|p| Identifier::parse(p).unwrap()),
            display: None,
            criteria: vec!["done".to_string()],
            requirements: Vec::new(),
            experience: 0,
            recipes: vec!["minecraft:oak_planks".to_string()],
        }
    }

    #[test]
    fn plugin_advancements_join_and_leave_the_tree() {
        let _guard = TREE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let vanilla_len = ADVANCEMENT_TREE.nodes_vector.len();
        assert!(
            register_plugin_advancement(def("test:missing_parent", Some("test:nope"))).is_err()
        );
        assert!(register_plugin_advancement(def("minecraft:story/root", None)).is_err());
        register_plugin_advancement(def("test:root", None)).unwrap();
        register_plugin_advancement(def("test:child", Some("test:root"))).unwrap();
        register_plugin_advancement(def("test:under_vanilla", Some("minecraft:story/root")))
            .unwrap();

        let tree = advancement_tree();
        assert_eq!(tree.nodes_vector.len(), vanilla_len + 3);
        let child = find_advancement("test:child").unwrap();
        assert_eq!(child.requirements, &[&["done"][..]]);
        assert_eq!(child.reward.recipes, &["minecraft:oak_planks"]);
        let root_idx = tree
            .get_idx(&Identifier::parse("test:root").unwrap())
            .unwrap();
        assert!(tree.roots.contains(&root_idx));
        assert_eq!(
            tree.get_node_from_id(&child.id).unwrap().root().value.id,
            Identifier::parse("test:root").unwrap()
        );
        assert!(find_advancement("story/mine_stone").is_some());

        let removed = unregister_plugin_advancement(&Identifier::parse("test:root").unwrap());
        assert_eq!(removed.len(), 2);
        assert!(find_advancement("test:child").is_none());
        assert!(find_advancement("test:under_vanilla").is_some());
        assert_eq!(advancement_tree().nodes_vector.len(), vanilla_len + 1);
        unregister_plugin_advancement(&Identifier::parse("test:under_vanilla").unwrap());
    }

    #[test]
    fn runtime_layout_matches_vanilla_positions() {
        let tree = &*ADVANCEMENT_TREE;
        let mut mismatches = Vec::new();
        for &root in &tree.roots {
            if !tree.nodes_vector[root].has_display() {
                continue;
            }
            for (idx, x, y) in TreeNodePosition::run(tree, root) {
                let node = &tree.nodes_vector[idx];
                let display = node.value.display.unwrap();
                if (display.x - x).abs() > f32::EPSILON || (display.y - y).abs() > f32::EPSILON {
                    mismatches.push(format!(
                        "{} at ({}, {}), laid out at ({x}, {y})",
                        node.value.id, display.x, display.y
                    ));
                }
            }
        }
        assert!(mismatches.is_empty(), "{mismatches:#?}");
    }

    fn datapack_def(id: &str, parent: Option<&str>, shown: bool) -> DatapackAdvancement {
        DatapackAdvancement {
            id: Identifier::parse(id).unwrap(),
            parent: parent.map(|p| Identifier::parse(p).unwrap()),
            display: shown.then(|| PluginAdvancementDisplay {
                title: TextComponent::text(id.to_string()),
                description: TextComponent::text(""),
                icon: ItemStack::EMPTY.clone(),
                frame: FrameType::Task,
                background: None,
                show_toast: true,
                hidden: false,
                announce_to_chat: true,
                x: 0.0,
                y: 0.0,
            }),
            criteria: vec![("tick".to_string(), "minecraft:tick".to_string())],
            requirements: Vec::new(),
            experience: 5,
            loot: vec!["minecraft:chests/simple_dungeon".to_string()],
            recipes: Vec::new(),
            function: Some("test:reward".to_string()),
            sends_telemetry_event: false,
        }
    }

    #[test]
    fn datapack_advancements_join_the_tree_like_vanilla() {
        let _guard = TREE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let vanilla_len = ADVANCEMENT_TREE.nodes_vector.len();
        // Children before parents and an orphan: vanilla `addAll` still inserts the first two.
        let dropped = set_datapack_advancements(vec![
            datapack_def("dp:child", Some("dp:root"), true),
            datapack_def("dp:root", None, true),
            datapack_def("dp:orphan", Some("dp:missing"), true),
            datapack_def("dp:under_story", Some("minecraft:story/root"), true),
            datapack_def(
                "minecraft:story/mine_stone",
                Some("minecraft:story/root"),
                false,
            ),
        ]);
        assert_eq!(dropped, vec![Identifier::parse("dp:orphan").unwrap()]);
        let tree = advancement_tree();
        assert_eq!(tree.nodes_vector.len(), vanilla_len + 3);
        let child = find_advancement("dp:child").unwrap();
        assert_eq!(child.criteria_definitions[0].trigger, "minecraft:tick");
        assert_eq!(child.requirements, &[&["tick"][..]]);
        assert_eq!(child.reward.loot, &["minecraft:chests/simple_dungeon"]);
        assert_eq!(child.reward.function, Some("test:reward"));
        // Laid out like vanilla: the root at (0, 0), its child one column to the right.
        let root = find_advancement("dp:root").unwrap().display.unwrap();
        let child_display = child.display.unwrap();
        assert!(root.x.abs() < f32::EPSILON && root.y.abs() < f32::EPSILON);
        assert!((child_display.x - 1.0).abs() < f32::EPSILON);
        // The override replaces vanilla's (no display now) and keeps its place in the tree.
        let mine_stone = find_advancement("story/mine_stone").unwrap();
        assert!(mine_stone.display.is_none());
        assert!(
            tree.get_node_from_id(&mine_stone.id)
                .is_some_and(|node| !node.children.is_empty())
        );
        assert!(
            find_advancement("dp:under_story")
                .unwrap()
                .display
                .is_some()
        );
        // A plugin advancement may hang under a datapack one.
        register_plugin_advancement(def("test:under_datapack", Some("dp:root"))).unwrap();
        assert!(find_advancement("test:under_datapack").is_some());
        unregister_plugin_advancement(&Identifier::parse("test:under_datapack").unwrap());

        assert!(set_datapack_advancements(Vec::new()).is_empty());
        assert!(find_advancement("dp:root").is_none());
        assert!(
            find_advancement("story/mine_stone")
                .unwrap()
                .display
                .is_some()
        );
        assert_eq!(advancement_tree().nodes_vector.len(), vanilla_len);
    }
}
