use pumpkin_data::data_component::DataComponent;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::packet::clientbound::play::{PLACE_GHOST_RECIPE, RECIPE_BOOK_ADD};
use pumpkin_data::recipes::{
    CookingRecipeType, CraftingRecipeTypes, RECIPES_COOKING, RECIPES_CRAFTING,
    RECIPES_CRAFTING_IDS, RECIPES_SMITHING_TRANSFORM, RECIPES_SMITHING_TRANSFORM_IDS,
    RECIPES_SMITHING_TRIM, RECIPES_SMITHING_TRIM_IDS, RECIPES_STONECUTTING,
    RECIPES_STONECUTTING_IDS, RecipeCategoryTypes, RecipeIngredientTypes, RecipeResultStruct,
    SpecialCraftingRecipe,
};
use pumpkin_data::trim_pattern::TrimPattern;
use pumpkin_macros::java_packet;
use pumpkin_util::version::JavaMinecraftVersion;
use std::borrow::Cow;
use std::{collections::HashMap, io::Write, sync::LazyLock};

use crate::codec::item_stack_seralizer::ItemStackTemplateSerializer;
use crate::{ClientPacket, VarInt, WritingError, ser::NetworkWriteExt};

// Recipe Display type IDs
const RECIPE_DISPLAY_SHAPELESS: i32 = 0;
const RECIPE_DISPLAY_SHAPED: i32 = 1;
const RECIPE_DISPLAY_FURNACE: i32 = 2;
const RECIPE_DISPLAY_STONECUTTER: i32 = 3;
const RECIPE_DISPLAY_SMITHING: i32 = 4;

// Slot Display base type IDs (26.2)
const SLOT_DISPLAY_EMPTY: u32 = 0;
const SLOT_DISPLAY_ANY_FUEL: u32 = 1;
// Vanilla 26.3 `SlotDisplays`; only written for 26.3 clients.
const SLOT_DISPLAY_WITH_ANY_POTION: u32 = 2;
const SLOT_DISPLAY_ONLY_WITH_COMPONENT: u32 = 3;
const SLOT_DISPLAY_ITEM: u32 = 4;
const SLOT_DISPLAY_ITEM_STACK: u32 = 5;
const SLOT_DISPLAY_DYED: u32 = 7;
const SLOT_DISPLAY_SMITHING_TRIM: u32 = 8;
const SLOT_DISPLAY_COMPOSITE: u32 = 10;

const ENTRY_FLAG_NOTIFICATION: u8 = 0x01;
const ENTRY_FLAG_HIGHLIGHT: u8 = 0x02;

// RecipeBookCategory IDs
const CATEGORY_CRAFTING_BUILDING: i32 = 0;
const CATEGORY_CRAFTING_REDSTONE: i32 = 1;
const CATEGORY_CRAFTING_EQUIPMENT: i32 = 2;
const CATEGORY_CRAFTING_MISC: i32 = 3;
const CATEGORY_FURNACE_FOOD: i32 = 4;
const CATEGORY_FURNACE_BLOCKS: i32 = 5;
const CATEGORY_FURNACE_MISC: i32 = 6;
const CATEGORY_BLAST_FURNACE_BLOCKS: i32 = 7;
const CATEGORY_BLAST_FURNACE_MISC: i32 = 8;
const CATEGORY_SMOKER_FOOD: i32 = 9;
const CATEGORY_STONECUTTER: i32 = 10;
const CATEGORY_SMITHING: i32 = 11;
const CATEGORY_CAMPFIRE: i32 = 12;

use crate::codec::recipe::{
    DynamicRecipe, OwnedCraftingRecipe, ShapelessKind, recipe_order, replaces_vanilla,
};

/// Clientbound packet that adds recipes to the client's recipe book.
/// `replace = true` means the client replaces its current recipe list.
#[java_packet(RECIPE_BOOK_ADD)]
pub struct CRecipeBookAdd<'a> {
    pub replace: bool,
    pub dynamic_recipes: &'a [DynamicRecipe],
}

impl<'a> CRecipeBookAdd<'a> {
    #[must_use]
    pub const fn new(replace: bool, dynamic_recipes: &'a [DynamicRecipe]) -> Self {
        Self {
            replace,
            dynamic_recipes,
        }
    }

    /// Only the displays in `entries` (display id to entry flags), like vanilla
    /// `ServerRecipeBook` sends only the player's known recipes.
    #[must_use]
    pub const fn with_entries(
        replace: bool,
        dynamic_recipes: &'a [DynamicRecipe],
        entries: &'a HashMap<i32, u8>,
    ) -> CRecipeBookAddEntries<'a> {
        CRecipeBookAddEntries {
            replace,
            dynamic_recipes,
            entries,
        }
    }
}

/// The recipe book add packet with only some displays.
///
/// Each display has its entry flags (`0x01` notification, `0x02` highlight). Kept apart from
/// [`CRecipeBookAdd`] so the plugin packet mapping, which cannot express the entries, stays as
/// it is.
pub struct CRecipeBookAddEntries<'a> {
    pub replace: bool,
    pub dynamic_recipes: &'a [DynamicRecipe],
    pub entries: &'a HashMap<i32, u8>,
}

impl crate::packet::MultiVersionJavaPacket for CRecipeBookAddEntries<'_> {
    #[inline]
    fn to_id(version: JavaMinecraftVersion) -> i32 {
        RECIPE_BOOK_ADD.to_id(version)
    }
}

impl ClientPacket for CRecipeBookAddEntries<'_> {
    fn write_packet_data(
        &self,
        write: impl Write,
        version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        write_recipe_book_add(
            write,
            *version,
            self.replace,
            self.dynamic_recipes,
            Some(self.entries),
        )
    }
}

impl ClientPacket for CRecipeBookAdd<'_> {
    fn write_packet_data(
        &self,
        write: impl Write,
        version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        write_recipe_book_add(write, *version, self.replace, self.dynamic_recipes, None)
    }
}

/// The flags of a display, or `None` when it is not sent.
fn flags_for(entries: Option<&HashMap<i32, u8>>, display_id: i32, default_flags: u8) -> Option<u8> {
    entries.map_or(Some(default_flags), |entries| {
        entries.get(&display_id).copied()
    })
}

/// Recipe book entry flag: show the "new recipe" toast.
pub const RECIPE_ENTRY_NOTIFICATION: u8 = ENTRY_FLAG_NOTIFICATION;
/// Recipe book entry flag: highlight the recipe as new.
pub const RECIPE_ENTRY_HIGHLIGHT: u8 = ENTRY_FLAG_HIGHLIGHT;

fn write_item_slot_display(
    write: &mut impl Write,
    item: &Item,
    _version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    write.write_var_int(&VarInt(SLOT_DISPLAY_ITEM as i32))?;
    write.write_var_int(&VarInt(item.id as i32))?;
    Ok(())
}

fn write_item_stack_slot_display(
    write: &mut impl Write,
    item: &Item,
    count: u8,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    let static_item = Item::from_id(item.id)
        .ok_or_else(|| WritingError::Message(format!("item id {} must exist", item.id)))?;
    let stack = ItemStack::new(count, static_item);
    // A result without an `id` lowers to air, which vanilla rejects as an item stack
    if stack.is_empty() {
        return write_empty_slot_display(write, version);
    }
    write.write_var_int(&VarInt(SLOT_DISPLAY_ITEM_STACK as i32))?;
    ItemStackTemplateSerializer::from(stack).write_with_version(write, &version)
}

fn write_empty_slot_display(
    write: &mut impl Write,
    _version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    write.write_var_int(&VarInt(SLOT_DISPLAY_EMPTY as i32))?;
    Ok(())
}

fn write_any_fuel_slot_display(
    write: &mut impl Write,
    _version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    write.write_var_int(&VarInt(SLOT_DISPLAY_ANY_FUEL as i32))?;
    Ok(())
}

fn resolve_item_tag(tag: &str) -> Option<Vec<&'static Item>> {
    let tag = tag.strip_prefix('#').unwrap_or(tag);
    let full_tag = if tag.contains(':') {
        Cow::Borrowed(tag)
    } else {
        Cow::Owned(format!("minecraft:{tag}"))
    };

    let item_names =
        pumpkin_data::tag::get_tag_values(pumpkin_data::tag::RegistryKey::Item, full_tag.as_ref())?;

    let mut items = Vec::new();
    for name in item_names {
        let key = name.strip_prefix("minecraft:").unwrap_or(name);
        if let Some(item) = Item::from_registry_key(key) {
            items.push(item);
        }
    }
    if items.is_empty() { None } else { Some(items) }
}

fn write_ingredient_slot_display(
    write: &mut impl Write,
    ingredient: &RecipeIngredientTypes,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    match ingredient {
        RecipeIngredientTypes::Simple(id) => {
            let key = id.strip_prefix("minecraft:").unwrap_or(id);
            if let Some(item) = Item::from_registry_key(key) {
                write_item_slot_display(write, item, version)?;
            } else {
                write_empty_slot_display(write, version)?;
            }
        }
        RecipeIngredientTypes::Tagged(tag) => {
            if let Some(items) = resolve_item_tag(tag) {
                if items.len() == 1 {
                    write_item_slot_display(write, items[0], version)?;
                } else {
                    write.write_var_int(&VarInt(SLOT_DISPLAY_COMPOSITE as i32))?;
                    write.write_var_int(&VarInt(items.len() as i32))?;
                    for item in &items {
                        write_item_slot_display(write, item, version)?;
                    }
                }
            } else {
                write_empty_slot_display(write, version)?;
            }
        }
        RecipeIngredientTypes::OneOf(ids) => {
            let mut items: Vec<&Item> = Vec::new();
            for id in *ids {
                let key = id.strip_prefix("minecraft:").unwrap_or(id);
                if let Some(item) = Item::from_registry_key(key) {
                    items.push(item);
                }
            }
            if items.is_empty() {
                write_empty_slot_display(write, version)?;
            } else if items.len() == 1 {
                write_item_slot_display(write, items[0], version)?;
            } else {
                write.write_var_int(&VarInt(SLOT_DISPLAY_COMPOSITE as i32))?;
                write.write_var_int(&VarInt(items.len() as i32))?;
                for item in &items {
                    write_item_slot_display(write, item, version)?;
                }
            }
        }
    }
    Ok(())
}

/// Write a single Ingredient as a `HolderSet`<Item> for craftingRequirements.
///
/// Vanilla wire format for `ByteBufCodecs.holderSet(Registries.ITEM)`:
///   VarInt(0)     -> named tag reference (followed by `ResourceLocation`)
///   VarInt(n + 1) -> direct list of n item IDs
fn write_ingredient_holderset(
    write: &mut impl Write,
    ingredient: &RecipeIngredientTypes,
) -> Result<(), WritingError> {
    match ingredient {
        RecipeIngredientTypes::Simple(id) => {
            let key = id.strip_prefix("minecraft:").unwrap_or(id);
            // 1 item -> VarInt(1 + 1) = VarInt(2)
            write.write_var_int(&VarInt(2))?;
            if let Some(item) = Item::from_registry_key(key) {
                write.write_var_int(&VarInt(item.id as i32))?;
            } else {
                // Non-empty fallback item to prevent client UnsupportedOperationException
                write.write_var_int(&VarInt(0))?;
            }
        }
        RecipeIngredientTypes::Tagged(tag) => {
            if let Some(items) = resolve_item_tag(tag) {
                write.write_var_int(&VarInt(items.len() as i32 + 1))?;
                for item in &items {
                    write.write_var_int(&VarInt(item.id as i32))?;
                }
            } else {
                let tag = tag.strip_prefix('#').unwrap_or(tag);
                let full_tag = if tag.contains(':') {
                    tag.to_string()
                } else {
                    format!("minecraft:{tag}")
                };
                write.write_var_int(&VarInt(0))?;
                write.write_string(&full_tag)?;
            }
        }
        RecipeIngredientTypes::OneOf(ids) => {
            let items: Vec<i32> = ids
                .iter()
                .filter_map(|id| {
                    let key = id.strip_prefix("minecraft:").unwrap_or(id);
                    Item::from_registry_key(key).map(|item| item.id as i32)
                })
                .collect();
            if items.is_empty() {
                write.write_var_int(&VarInt(2))?;
                write.write_var_int(&VarInt(0))?;
            } else {
                write.write_var_int(&VarInt(items.len() as i32 + 1))?;
                for id in &items {
                    write.write_var_int(&VarInt(*id))?;
                }
            }
        }
    }
    Ok(())
}

/// Write the `craftingRequirements: Option<List<Ingredient>>` field (present).
fn write_crafting_requirements(
    write: &mut impl Write,
    slots: &[&RecipeIngredientTypes],
) -> Result<(), WritingError> {
    write.write_bool(true)?; // present
    write.write_var_int(&VarInt(slots.len() as i32))?;
    for slot in slots {
        write_ingredient_holderset(write, slot)?;
    }
    Ok(())
}

fn write_result_slot_display(
    write: &mut impl Write,
    result: &RecipeResultStruct,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    let key = result.id.strip_prefix("minecraft:").unwrap_or(result.id);
    if let Some(item) = Item::from_registry_key(key) {
        write_full_stack_slot_display(write, &result_stack(result, item, result.count), version)?;
    } else {
        write_empty_slot_display(write, version)?;
    }
    Ok(())
}

/// `count` of `item` with the components of a vanilla recipe result.
fn result_stack(result: &RecipeResultStruct, item: &'static Item, count: u8) -> ItemStack {
    let mut stack = ItemStack::new(count, item);
    for (component, value) in result.components {
        stack.apply_component(*component, Some(value.clone_dyn()));
    }
    stack
}

/// Vanilla `TransmuteRecipe.display` for one material count: the input and that many
/// materials. A result without an item keeps the input's (`resultDisplay`).
fn write_transmute_display(
    write: &mut impl Write,
    entry: Option<EntryInfo>,
    version: JavaMinecraftVersion,
    crafting_table: &Item,
    recipe: &CraftingRecipeTypes,
    materials: u8,
) -> Result<bool, WritingError> {
    let CraftingRecipeTypes::CraftingTransmute {
        category,
        input,
        material,
        material_count,
        add_material_count_to_result,
        result,
        ..
    } = recipe
    else {
        return Ok(false);
    };
    write_display_header(write, entry, RECIPE_DISPLAY_SHAPELESS)?;
    write.write_var_int(&VarInt(1 + i32::from(materials)))?;
    write_ingredient_slot_display(write, input, version)?;
    for _ in 0..materials {
        write_ingredient_slot_display(write, material, version)?;
    }

    let count = if *add_material_count_to_result {
        result.count + materials
    } else {
        result.count
    };
    let key = result.id.strip_prefix("minecraft:").unwrap_or(result.id);
    match Item::from_registry_key(key) {
        Some(item) if item.id != Item::AIR.id => {
            write_full_stack_slot_display(write, &result_stack(result, item, count), version)?;
        }
        _ => {
            let items: Vec<&'static Item> = vanilla_ingredient_items(input)
                .into_iter()
                .filter_map(Item::from_id)
                .collect();
            write.write_var_int(&VarInt(SLOT_DISPLAY_COMPOSITE as i32))?;
            write.write_var_int(&VarInt(items.len() as i32))?;
            for item in items {
                write_full_stack_slot_display(write, &result_stack(result, item, count), version)?;
            }
        }
    }
    write_item_slot_display(write, crafting_table, version)?;
    let Some(entry) = entry else {
        return Ok(true);
    };
    write_optional_var_int(write, entry.group_id)?;
    write.write_var_int(&VarInt(crafting_category(category)))?;
    // Vanilla `TransmuteRecipe.createPlacementInfo`: always the most material it takes.
    let mut slots = vec![input];
    slots.extend(std::iter::repeat_n(material, usize::from(material_count.1)));
    write_crafting_requirements(write, &slots)?;
    write.write_u8(entry.flags)?;
    Ok(true)
}

fn write_optional_var_int(write: &mut impl Write, value: Option<i32>) -> Result<(), WritingError> {
    let encoded = value.map_or(Ok(0), |v| {
        v.checked_add(1)
            .ok_or_else(|| WritingError::Message(format!("group id {v} overflow")))
    })?;
    write.write_var_int(&VarInt(encoded))?;
    Ok(())
}
const fn entry_flags(replace: bool, notification: bool, highlight: bool) -> u8 {
    if replace {
        return 0;
    }

    (if notification {
        ENTRY_FLAG_NOTIFICATION
    } else {
        0
    }) | (if highlight { ENTRY_FLAG_HIGHLIGHT } else { 0 })
}

const fn crafting_category(cat: &RecipeCategoryTypes) -> i32 {
    match cat {
        RecipeCategoryTypes::Equipment => CATEGORY_CRAFTING_EQUIPMENT,
        RecipeCategoryTypes::Building | RecipeCategoryTypes::Blocks => CATEGORY_CRAFTING_BUILDING,
        RecipeCategoryTypes::Restone => CATEGORY_CRAFTING_REDSTONE,
        RecipeCategoryTypes::Food | RecipeCategoryTypes::Misc => CATEGORY_CRAFTING_MISC,
    }
}

/// Where one recipe book display comes from. The display id is its index in
/// [`recipe_book_displays`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeBookDisplay {
    /// Index into `RECIPES_CRAFTING`.
    Crafting(usize),
    /// Index of a transmute recipe in `RECIPES_CRAFTING`, which has a display for every
    /// material count it takes.
    Transmute { index: usize, materials: u8 },
    /// Index into `RECIPES_COOKING`.
    Cooking(usize),
    /// Index into `RECIPES_STONECUTTING`.
    Stonecutting(usize),
    /// Index into `RECIPES_SMITHING_TRANSFORM`.
    SmithingTransform(usize),
    /// Index into `RECIPES_SMITHING_TRIM`.
    SmithingTrim(usize),
    /// Index into the dynamic (plugin and datapack) recipes.
    Dynamic(usize),
    /// Index of a dynamic transmute recipe, which also has a display for every material count.
    DynamicTransmute { index: usize, materials: u8 },
}

/// Whether a vanilla crafting recipe has a recipe book display: vanilla `CustomRecipe`s have
/// none, `DyeRecipe` and `ImbueRecipe` (normal crafting recipes) have one.
#[must_use]
pub const fn crafting_has_display(recipe: &CraftingRecipeTypes) -> bool {
    match recipe {
        CraftingRecipeTypes::CraftingShaped { .. }
        | CraftingRecipeTypes::CraftingShapeless { .. }
        | CraftingRecipeTypes::CraftingTransmute { .. }
        | CraftingRecipeTypes::CraftingSpecial(
            SpecialCraftingRecipe::Dye { .. } | SpecialCraftingRecipe::Imbue { .. },
        ) => true,
        CraftingRecipeTypes::CraftingDecoratedPot { .. }
        | CraftingRecipeTypes::CraftingSpecial(_) => false,
    }
}

/// Every recipe book display, in display id order (vanilla `RecipeManager.allDisplays`).
///
/// Vanilla crafting, cooking, stonecutting, smithing transform and trim, then the dynamic
/// recipes with a display. The packet, the server recipe book and place recipe all use it.
#[must_use]
pub fn recipe_book_displays(dynamic: &[DynamicRecipe]) -> Vec<RecipeBookDisplay> {
    static VANILLA: LazyLock<Vec<RecipeBookDisplay>> = LazyLock::new(|| collect_displays(&[]));
    if dynamic.is_empty() {
        VANILLA.clone()
    } else {
        collect_displays(dynamic)
    }
}

impl RecipeBookDisplay {
    /// The recipe this display shows.
    #[must_use]
    pub fn recipe_id(self, dynamic: &[DynamicRecipe]) -> Option<&str> {
        match self {
            Self::Crafting(index) | Self::Transmute { index, .. } => {
                Some(RECIPES_CRAFTING_IDS[index])
            }
            Self::Cooking(index) => Some(cooking_recipe_id(&RECIPES_COOKING[index])),
            Self::Stonecutting(index) => Some(RECIPES_STONECUTTING_IDS[index]),
            Self::SmithingTransform(index) => Some(RECIPES_SMITHING_TRANSFORM_IDS[index]),
            Self::SmithingTrim(index) => Some(RECIPES_SMITHING_TRIM_IDS[index]),
            Self::Dynamic(index) | Self::DynamicTransmute { index, .. } => {
                dynamic[index].recipe_id()
            }
        }
    }
}

#[must_use]
pub const fn cooking_recipe_id(recipe: &CookingRecipeType) -> &'static str {
    match recipe {
        CookingRecipeType::Smelting(r)
        | CookingRecipeType::Blasting(r)
        | CookingRecipeType::Smoking(r)
        | CookingRecipeType::CampfireCooking(r) => r.recipe_id,
    }
}

/// Every display, in the order of vanilla's recipe registry.
fn collect_displays(dynamic: &[DynamicRecipe]) -> Vec<RecipeBookDisplay> {
    let mut displays: Vec<RecipeBookDisplay> = RECIPES_CRAFTING
        .iter()
        .enumerate()
        .filter(|(_, recipe)| crafting_has_display(recipe))
        .flat_map(|(index, recipe)| match recipe {
            CraftingRecipeTypes::CraftingTransmute { material_count, .. } => (material_count.0
                ..=material_count.1)
                .map(|materials| RecipeBookDisplay::Transmute { index, materials })
                .collect::<Vec<_>>(),
            _ => vec![RecipeBookDisplay::Crafting(index)],
        })
        .collect();
    displays.extend((0..RECIPES_COOKING.len()).map(RecipeBookDisplay::Cooking));
    displays.extend((0..RECIPES_STONECUTTING.len()).map(RecipeBookDisplay::Stonecutting));
    displays
        .extend((0..RECIPES_SMITHING_TRANSFORM.len()).map(RecipeBookDisplay::SmithingTransform));
    displays.extend((0..RECIPES_SMITHING_TRIM.len()).map(RecipeBookDisplay::SmithingTrim));
    displays.extend(
        dynamic
            .iter()
            .enumerate()
            .filter(|(_, recipe)| {
                !matches!(
                    recipe,
                    DynamicRecipe::Brewing(_)
                        | DynamicRecipe::SpecialCrafting(_)
                        | DynamicRecipe::Removed(_)
                )
            })
            .flat_map(|(index, recipe)| match recipe {
                DynamicRecipe::Crafting(OwnedCraftingRecipe::Shapeless {
                    kind:
                        ShapelessKind::Transmute {
                            min_materials,
                            max_materials,
                            ..
                        },
                    ..
                }) => (*min_materials..=*max_materials)
                    .map(|materials| RecipeBookDisplay::DynamicTransmute { index, materials })
                    .collect::<Vec<_>>(),
                _ => vec![RecipeBookDisplay::Dynamic(index)],
            }),
    );
    displays.retain(|display| {
        matches!(
            display,
            RecipeBookDisplay::Dynamic(_) | RecipeBookDisplay::DynamicTransmute { .. }
        ) || !display
            .recipe_id(dynamic)
            .is_some_and(|id| replaces_vanilla(dynamic, id))
    });
    displays.sort_by_key(|display| recipe_order(display.recipe_id(dynamic).unwrap_or_default()));
    displays
}

/// The group and `showNotification` of a display's recipe.
fn display_group(
    display: RecipeBookDisplay,
    dynamic: &[DynamicRecipe],
) -> (Option<Cow<'_, str>>, bool) {
    use crate::codec::recipe::OwnedCookingRecipeType;
    match display {
        RecipeBookDisplay::Crafting(index) | RecipeBookDisplay::Transmute { index, .. } => {
            match &RECIPES_CRAFTING[index] {
                CraftingRecipeTypes::CraftingShaped {
                    group,
                    show_notification,
                    ..
                } => (group.map(Cow::Borrowed), *show_notification),
                CraftingRecipeTypes::CraftingShapeless { group, .. }
                | CraftingRecipeTypes::CraftingTransmute { group, .. }
                | CraftingRecipeTypes::CraftingSpecial(
                    SpecialCraftingRecipe::Dye { group, .. }
                    | SpecialCraftingRecipe::Imbue { group, .. },
                ) => (group.map(Cow::Borrowed), true),
                CraftingRecipeTypes::CraftingDecoratedPot { .. }
                | CraftingRecipeTypes::CraftingSpecial(_) => (None, true),
            }
        }
        RecipeBookDisplay::Cooking(index) => match &RECIPES_COOKING[index] {
            CookingRecipeType::Smelting(r)
            | CookingRecipeType::Blasting(r)
            | CookingRecipeType::Smoking(r)
            | CookingRecipeType::CampfireCooking(r) => (r.group.map(Cow::Borrowed), true),
        },
        // Vanilla `StonecutterRecipe.group` and `SimpleSmithingRecipe.group` are always empty.
        RecipeBookDisplay::Stonecutting(_)
        | RecipeBookDisplay::SmithingTransform(_)
        | RecipeBookDisplay::SmithingTrim(_) => (None, true),
        RecipeBookDisplay::Dynamic(index) | RecipeBookDisplay::DynamicTransmute { index, .. } => {
            let recipe = &dynamic[index];
            let group = match recipe {
                DynamicRecipe::Crafting(
                    OwnedCraftingRecipe::Shaped { group, .. }
                    | OwnedCraftingRecipe::Shapeless { group, .. },
                ) => group.as_deref(),
                DynamicRecipe::Cooking(
                    OwnedCookingRecipeType::Smelting(r)
                    | OwnedCookingRecipeType::Blasting(r)
                    | OwnedCookingRecipeType::Smoking(r)
                    | OwnedCookingRecipeType::CampfireCooking(r),
                ) => r.group.as_deref(),
                _ => None,
            };
            (group.map(Cow::Borrowed), recipe.show_notification())
        }
    }
}

/// The slot displays vanilla 26.3 added for demos (`with_any_potion`, `only_with_component`,
/// `dyed`, `smithing_trim` at their 26.3 ids). Older clients get plain displays instead.
fn has_demo_slot_displays(version: JavaMinecraftVersion) -> bool {
    version >= JavaMinecraftVersion::V_26_3
}

/// `SlotDisplay.OnlyWithComponent(dye, DataComponents.DYE)`.
fn write_only_with_dye(
    write: &mut impl Write,
    dye: &RecipeIngredientTypes,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    write.write_var_int(&VarInt(SLOT_DISPLAY_ONLY_WITH_COMPONENT as i32))?;
    write_ingredient_slot_display(write, dye, version)?;
    write.write_var_int(&VarInt(i32::from(DataComponent::Dye.to_id())))?;
    Ok(())
}

/// What a recipe book entry adds around its display. A display on its own (the ghost recipe
/// packet) has none.
#[derive(Clone, Copy)]
struct EntryInfo {
    display_id: i32,
    group_id: Option<i32>,
    flags: u8,
}

fn write_entry_id(write: &mut impl Write, entry: Option<EntryInfo>) -> Result<(), WritingError> {
    if let Some(entry) = entry {
        write.write_var_int(&VarInt(entry.display_id))?;
    }
    Ok(())
}

fn write_display_header(
    write: &mut impl Write,
    entry: Option<EntryInfo>,
    display_type: i32,
) -> Result<(), WritingError> {
    write_entry_id(write, entry)?;
    write.write_var_int(&VarInt(display_type))?;
    Ok(())
}

/// Vanilla `SmithingTrimRecipe.display` result.
///
/// `SmithingTrimDemoSlotDisplay(base, material, pattern)`, or the base for clients without it.
fn write_smithing_trim_demo<W: Write>(
    write: &mut W,
    version: JavaMinecraftVersion,
    base: impl Fn(&mut W) -> Result<(), WritingError>,
    material: impl Fn(&mut W) -> Result<(), WritingError>,
    pattern: &str,
) -> Result<(), WritingError> {
    match TrimPattern::from_name(pattern) {
        Some(pattern) if has_demo_slot_displays(version) => {
            write.write_var_int(&VarInt(SLOT_DISPLAY_SMITHING_TRIM as i32))?;
            base(write)?;
            material(write)?;
            // Holder<TrimPattern>: registry reference, id + 1
            write.write_var_int(&VarInt(pattern.id() as i32 + 1))?;
            Ok(())
        }
        _ => base(write),
    }
}

/// The station items of the recipe book displays.
#[derive(Clone, Copy)]
struct DisplayStations<'a> {
    crafting_table: &'a Item,
    furnace: &'a Item,
    blast_furnace: &'a Item,
    smoker: &'a Item,
    campfire: &'a Item,
    stonecutter: &'a Item,
    smithing_table: &'a Item,
}

/// Writes the display of a plugin or datapack recipe. Returns `Ok(false)` for recipes
/// without one.
#[allow(clippy::too_many_lines)]
fn write_dynamic_display(
    write: &mut impl Write,
    entry: Option<EntryInfo>,
    version: JavaMinecraftVersion,
    recipe: &DynamicRecipe,
    stations: DisplayStations<'_>,
) -> Result<bool, WritingError> {
    use crate::codec::recipe::OwnedCookingRecipeType;
    match recipe {
        DynamicRecipe::Crafting(crafting) => {
            write_dynamic_crafting_entry(write, entry, version, stations.crafting_table, crafting)?;
        }
        DynamicRecipe::Cooking(cooking) => {
            let (book_category, station, owned_cooking) = match cooking {
                OwnedCookingRecipeType::Smelting(r) => (
                    match r.category {
                        RecipeCategoryTypes::Food => CATEGORY_FURNACE_FOOD,
                        RecipeCategoryTypes::Blocks => CATEGORY_FURNACE_BLOCKS,
                        _ => CATEGORY_FURNACE_MISC,
                    },
                    stations.furnace,
                    r,
                ),
                OwnedCookingRecipeType::Blasting(r) => (
                    match r.category {
                        RecipeCategoryTypes::Blocks => CATEGORY_BLAST_FURNACE_BLOCKS,
                        _ => CATEGORY_BLAST_FURNACE_MISC,
                    },
                    stations.blast_furnace,
                    r,
                ),
                OwnedCookingRecipeType::Smoking(r) => (CATEGORY_SMOKER_FOOD, stations.smoker, r),
                OwnedCookingRecipeType::CampfireCooking(r) => {
                    (CATEGORY_CAMPFIRE, stations.campfire, r)
                }
            };
            write_dynamic_cooking_entry(
                write,
                entry,
                version,
                station,
                owned_cooking,
                book_category,
            )?;
        }
        DynamicRecipe::Stonecutting(r) => {
            write_display_header(write, entry, RECIPE_DISPLAY_STONECUTTER)?;
            write_dynamic_ingredient_slot_display(write, &r.ingredient, version)?;
            write_dynamic_result_slot_display(write, &r.result, version)?;
            write_item_slot_display(write, stations.stonecutter, version)?;
            let Some(entry) = entry else {
                return Ok(true);
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(CATEGORY_STONECUTTER))?;
            write.write_bool(true)?;
            write.write_var_int(&VarInt(1))?;
            write_dynamic_ingredient_holderset(write, &r.ingredient)?;
            write.write_u8(entry.flags)?;
        }
        DynamicRecipe::SmithingTransform(r) => {
            write_display_header(write, entry, RECIPE_DISPLAY_SMITHING)?;
            write_optional_dynamic_ingredient(write, r.template.as_ref(), version)?;
            write_dynamic_ingredient_slot_display(write, &r.base, version)?;
            write_optional_dynamic_ingredient(write, r.addition.as_ref(), version)?;
            write_dynamic_result_slot_display(write, &r.result, version)?;
            write_item_slot_display(write, stations.smithing_table, version)?;
            let Some(entry) = entry else {
                return Ok(true);
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(CATEGORY_SMITHING))?;
            write.write_bool(true)?;
            let parts = [r.template.as_ref(), Some(&r.base), r.addition.as_ref()];
            write.write_var_int(&VarInt(parts.iter().flatten().count() as i32))?;
            for ingredient in parts.into_iter().flatten() {
                write_dynamic_ingredient_holderset(write, ingredient)?;
            }
            write.write_u8(entry.flags)?;
        }
        DynamicRecipe::SmithingTrim(r) => {
            write_display_header(write, entry, RECIPE_DISPLAY_SMITHING)?;
            write_dynamic_ingredient_slot_display(write, &r.template, version)?;
            write_dynamic_ingredient_slot_display(write, &r.base, version)?;
            write_dynamic_ingredient_slot_display(write, &r.addition, version)?;
            write_smithing_trim_demo(
                write,
                version,
                |w| write_dynamic_ingredient_slot_display(w, &r.base, version),
                |w| write_dynamic_ingredient_slot_display(w, &r.addition, version),
                &r.pattern,
            )?;
            write_item_slot_display(write, stations.smithing_table, version)?;
            let Some(entry) = entry else {
                return Ok(true);
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(CATEGORY_SMITHING))?;
            write.write_bool(true)?;
            write.write_var_int(&VarInt(3))?;
            for ingredient in [&r.template, &r.base, &r.addition] {
                write_dynamic_ingredient_holderset(write, ingredient)?;
            }
            write.write_u8(entry.flags)?;
        }
        DynamicRecipe::Brewing(_)
        | DynamicRecipe::SpecialCrafting(_)
        | DynamicRecipe::Removed(_) => return Ok(false),
    }
    Ok(true)
}

/// Write a single `RecipeDisplayEntry` + flags byte.
/// Returns `Ok(true)` if written, `Ok(false)` if skipped (special recipe).
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn write_entry(
    write: &mut impl Write,
    entry: Option<EntryInfo>,
    version: JavaMinecraftVersion,
    crafting_table: &Item,
    furnace: &Item,
    blast_furnace: &Item,
    smoker: &Item,
    campfire: &Item,
    crafting_recipe: Option<&CraftingRecipeTypes>,
    cooking_recipe: Option<(&CookingRecipeType, i32)>,
) -> Result<bool, WritingError> {
    if let Some(recipe) = crafting_recipe {
        match recipe {
            CraftingRecipeTypes::CraftingShaped {
                category,
                pattern,
                key,
                result,
                ..
            } => {
                // Compute width and height from pattern
                let height = pattern.len() as i32;
                let width = pattern.first().map_or(0, |r| r.len()) as i32;

                // RecipeDisplayId
                write_entry_id(write, entry)?;
                // RecipeDisplay type = shaped (1)
                write.write_var_int(&VarInt(RECIPE_DISPLAY_SHAPED))?;
                // width, height
                write.write_var_int(&VarInt(width))?;
                write.write_var_int(&VarInt(height))?;
                // ingredients: flat list, row by row
                write.write_var_int(&VarInt(width * height))?;
                for row in *pattern {
                    for ch in row.chars() {
                        if ch == ' ' {
                            write_empty_slot_display(write, version)?;
                        } else if let Some((_, ingredient)) = key.iter().find(|(k, _)| *k == ch) {
                            write_ingredient_slot_display(write, ingredient, version)?;
                        } else {
                            write_empty_slot_display(write, version)?;
                        }
                    }
                }
                // result
                write_result_slot_display(write, result, version)?;
                // craftingStation
                write_item_slot_display(write, crafting_table, version)?;
                // group: OptionalVarInt
                let Some(entry) = entry else {
                    return Ok(true);
                };
                write_optional_var_int(write, entry.group_id)?;
                // category
                write.write_var_int(&VarInt(crafting_category(category)))?;
                // craftingRequirements: one HolderSet per non-empty grid slot
                // (Ingredient cannot be empty, so empty slots must be excluded)
                {
                    let mut slots: Vec<&RecipeIngredientTypes> = Vec::new();
                    for row in *pattern {
                        for ch in row.chars() {
                            if ch != ' '
                                && let Some((_, ing)) = key.iter().find(|(k, _)| *k == ch)
                            {
                                slots.push(ing);
                            }
                        }
                    }
                    write_crafting_requirements(write, &slots)?;
                };
                write.write_u8(entry.flags)?;
            }
            CraftingRecipeTypes::CraftingShapeless {
                category,
                ingredients,
                result,
                ..
            } => {
                // RecipeDisplayId
                write_entry_id(write, entry)?;
                // RecipeDisplay type = shapeless (0)
                write.write_var_int(&VarInt(RECIPE_DISPLAY_SHAPELESS))?;
                // ingredients list
                write.write_var_int(&VarInt(ingredients.len() as i32))?;
                for ing in *ingredients {
                    write_ingredient_slot_display(write, ing, version)?;
                }
                // result
                write_result_slot_display(write, result, version)?;
                // craftingStation
                write_item_slot_display(write, crafting_table, version)?;
                // group: OptionalVarInt
                let Some(entry) = entry else {
                    return Ok(true);
                };
                write_optional_var_int(write, entry.group_id)?;
                // category
                write.write_var_int(&VarInt(crafting_category(category)))?;
                // craftingRequirements: one HolderSet per ingredient
                {
                    let slots: Vec<&RecipeIngredientTypes> = ingredients.iter().collect();
                    write_crafting_requirements(write, &slots)?;
                };
                write.write_u8(entry.flags)?;
            }
            // Vanilla `DyeRecipe.display`: shapeless target + dye, the result a dyed demo.
            CraftingRecipeTypes::CraftingSpecial(SpecialCraftingRecipe::Dye {
                category,
                target,
                dye,
                result,
                ..
            }) => {
                write_entry_id(write, entry)?;
                write.write_var_int(&VarInt(RECIPE_DISPLAY_SHAPELESS))?;
                write.write_var_int(&VarInt(2))?;
                write_ingredient_slot_display(write, target, version)?;
                if has_demo_slot_displays(version) {
                    write_only_with_dye(write, dye, version)?;
                    write.write_var_int(&VarInt(SLOT_DISPLAY_DYED as i32))?;
                    write_only_with_dye(write, dye, version)?;
                    write_ingredient_slot_display(write, target, version)?;
                } else {
                    write_ingredient_slot_display(write, dye, version)?;
                    write_result_slot_display(write, result, version)?;
                }
                write_item_slot_display(write, crafting_table, version)?;
                let Some(entry) = entry else {
                    return Ok(true);
                };
                write_optional_var_int(write, entry.group_id)?;
                write.write_var_int(&VarInt(crafting_category(category)))?;
                write_crafting_requirements(write, &[target, dye])?;
                write.write_u8(entry.flags)?;
            }
            // Vanilla `ImbueRecipe.display`: 3x3 of material around any potion of `source`.
            CraftingRecipeTypes::CraftingSpecial(SpecialCraftingRecipe::Imbue {
                category,
                source,
                material,
                result,
                ..
            }) => {
                let demo = has_demo_slot_displays(version);
                write_entry_id(write, entry)?;
                write.write_var_int(&VarInt(RECIPE_DISPLAY_SHAPED))?;
                write.write_var_int(&VarInt(3))?;
                write.write_var_int(&VarInt(3))?;
                write.write_var_int(&VarInt(9))?;
                for slot in 0..9 {
                    if slot == 4 {
                        if demo {
                            write.write_var_int(&VarInt(SLOT_DISPLAY_WITH_ANY_POTION as i32))?;
                        }
                        write_ingredient_slot_display(write, source, version)?;
                    } else {
                        write_ingredient_slot_display(write, material, version)?;
                    }
                }
                if demo {
                    write.write_var_int(&VarInt(SLOT_DISPLAY_WITH_ANY_POTION as i32))?;
                }
                write_result_slot_display(write, result, version)?;
                write_item_slot_display(write, crafting_table, version)?;
                let Some(entry) = entry else {
                    return Ok(true);
                };
                write_optional_var_int(write, entry.group_id)?;
                write.write_var_int(&VarInt(crafting_category(category)))?;
                write_crafting_requirements(
                    write,
                    &[
                        material, material, material, material, source, material, material,
                        material, material,
                    ],
                )?;
                write.write_u8(entry.flags)?;
            }
            // Other special recipes and decorated pots have no display (vanilla `CustomRecipe`);
            // transmute recipes are written by `write_transmute_display`.
            CraftingRecipeTypes::CraftingDecoratedPot { .. }
            | CraftingRecipeTypes::CraftingTransmute { .. }
            | CraftingRecipeTypes::CraftingSpecial(_) => {
                return Ok(false);
            }
        }
        return Ok(true);
    }

    if let Some((recipe, book_category)) = cooking_recipe {
        let (cooking, station) = match recipe {
            CookingRecipeType::Smelting(r) => (r, furnace),
            CookingRecipeType::Blasting(r) => (r, blast_furnace),
            CookingRecipeType::Smoking(r) => (r, smoker),
            CookingRecipeType::CampfireCooking(r) => (r, campfire),
        };

        write_entry_id(write, entry)?;
        // RecipeDisplay type = furnace (2)
        write.write_var_int(&VarInt(RECIPE_DISPLAY_FURNACE))?;
        // ingredient
        write_ingredient_slot_display(write, &cooking.ingredient, version)?;
        // fuel: AnyFuel
        write_any_fuel_slot_display(write, version)?;
        // result
        write_result_slot_display(write, &cooking.result, version)?;
        // craftingStation
        write_item_slot_display(write, station, version)?;
        // duration
        write.write_var_int(&VarInt(cooking.cookingtime))?;
        // experience
        write.write_f32_be(cooking.experience)?;
        // group: OptionalVarInt
        let Some(entry) = entry else {
            return Ok(true);
        };
        write_optional_var_int(write, entry.group_id)?;
        // category
        write.write_var_int(&VarInt(book_category))?;
        // craftingRequirements: the single ingredient
        write_crafting_requirements(write, &[&cooking.ingredient])?;
        write.write_u8(entry.flags)?;
        return Ok(true);
    }

    Ok(false)
}

/// The station items (these ids are stable across all versions we support).
fn display_stations() -> Result<DisplayStations<'static>, WritingError> {
    // Station items (these IDs are stable across all versions we support)
    let crafting_table = Item::from_registry_key("crafting_table")
        .ok_or_else(|| WritingError::Message("crafting_table item must exist".into()))?;
    let furnace = Item::from_registry_key("furnace")
        .ok_or_else(|| WritingError::Message("furnace item must exist".into()))?;
    let blast_furnace = Item::from_registry_key("blast_furnace")
        .ok_or_else(|| WritingError::Message("blast_furnace item must exist".into()))?;
    let smoker = Item::from_registry_key("smoker")
        .ok_or_else(|| WritingError::Message("smoker item must exist".into()))?;
    let campfire = Item::from_registry_key("campfire")
        .ok_or_else(|| WritingError::Message("campfire item must exist".into()))?;

    let stonecutter = Item::from_registry_key("stonecutter")
        .ok_or_else(|| WritingError::Message("stonecutter item must exist".into()))?;
    let smithing_table = Item::from_registry_key("smithing_table")
        .ok_or_else(|| WritingError::Message("smithing_table item must exist".into()))?;

    Ok(DisplayStations {
        crafting_table,
        furnace,
        blast_furnace,
        smoker,
        campfire,
        stonecutter,
        smithing_table,
    })
}

/// Writes one display, as a recipe book entry when `entry` is given. Returns `Ok(false)` for
/// recipes without a display.
#[allow(clippy::too_many_lines)]
fn write_display(
    write: &mut Vec<u8>,
    display: RecipeBookDisplay,
    dynamic_recipes: &[DynamicRecipe],
    entry: Option<EntryInfo>,
    version: JavaMinecraftVersion,
    stations: DisplayStations<'_>,
) -> Result<bool, WritingError> {
    let DisplayStations {
        crafting_table,
        furnace,
        blast_furnace,
        smoker,
        campfire,
        stonecutter,
        smithing_table,
    } = stations;
    let written = match display {
        RecipeBookDisplay::Crafting(index) => write_entry(
            write,
            entry,
            version,
            crafting_table,
            furnace,
            blast_furnace,
            smoker,
            campfire,
            Some(&RECIPES_CRAFTING[index]),
            None,
        )?,
        RecipeBookDisplay::Transmute { index, materials } => write_transmute_display(
            write,
            entry,
            version,
            crafting_table,
            &RECIPES_CRAFTING[index],
            materials,
        )?,
        RecipeBookDisplay::Cooking(index) => {
            let recipe = &RECIPES_COOKING[index];
            let book_category = match recipe {
                CookingRecipeType::Smelting(r) => match r.category {
                    RecipeCategoryTypes::Food => CATEGORY_FURNACE_FOOD,
                    RecipeCategoryTypes::Blocks => CATEGORY_FURNACE_BLOCKS,
                    _ => CATEGORY_FURNACE_MISC,
                },
                CookingRecipeType::Blasting(r) => match r.category {
                    RecipeCategoryTypes::Blocks => CATEGORY_BLAST_FURNACE_BLOCKS,
                    _ => CATEGORY_BLAST_FURNACE_MISC,
                },
                CookingRecipeType::Smoking(_) => CATEGORY_SMOKER_FOOD,
                CookingRecipeType::CampfireCooking(_) => CATEGORY_CAMPFIRE,
            };
            write_entry(
                write,
                entry,
                version,
                crafting_table,
                furnace,
                blast_furnace,
                smoker,
                campfire,
                None,
                Some((recipe, book_category)),
            )?
        }
        RecipeBookDisplay::Stonecutting(index) => {
            let recipe = &RECIPES_STONECUTTING[index];
            write_display_header(write, entry, RECIPE_DISPLAY_STONECUTTER)?;
            write_ingredient_slot_display(write, &recipe.ingredient, version)?;
            write_result_slot_display(write, &recipe.result, version)?;
            write_item_slot_display(write, stonecutter, version)?;
            let Some(entry) = entry else {
                return Ok(true);
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(CATEGORY_STONECUTTER))?;
            write_crafting_requirements(write, &[&recipe.ingredient])?;
            write.write_u8(entry.flags)?;
            true
        }
        RecipeBookDisplay::SmithingTransform(index) => {
            let recipe = &RECIPES_SMITHING_TRANSFORM[index];
            write_display_header(write, entry, RECIPE_DISPLAY_SMITHING)?;
            write_ingredient_slot_display(write, &recipe.template, version)?;
            write_ingredient_slot_display(write, &recipe.base, version)?;
            write_ingredient_slot_display(write, &recipe.addition, version)?;
            write_result_slot_display(write, &recipe.result, version)?;
            write_item_slot_display(write, smithing_table, version)?;
            let Some(entry) = entry else {
                return Ok(true);
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(CATEGORY_SMITHING))?;
            write_crafting_requirements(
                write,
                &[&recipe.template, &recipe.base, &recipe.addition],
            )?;
            write.write_u8(entry.flags)?;
            true
        }
        RecipeBookDisplay::SmithingTrim(index) => {
            let recipe = &RECIPES_SMITHING_TRIM[index];
            write_display_header(write, entry, RECIPE_DISPLAY_SMITHING)?;
            write_ingredient_slot_display(write, &recipe.template, version)?;
            write_ingredient_slot_display(write, &recipe.base, version)?;
            write_ingredient_slot_display(write, &recipe.addition, version)?;
            write_smithing_trim_demo(
                write,
                version,
                |w| write_ingredient_slot_display(w, &recipe.base, version),
                |w| write_ingredient_slot_display(w, &recipe.addition, version),
                recipe.pattern,
            )?;
            write_item_slot_display(write, smithing_table, version)?;
            let Some(entry) = entry else {
                return Ok(true);
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(CATEGORY_SMITHING))?;
            write_crafting_requirements(
                write,
                &[&recipe.template, &recipe.base, &recipe.addition],
            )?;
            write.write_u8(entry.flags)?;
            true
        }
        RecipeBookDisplay::Dynamic(index) => {
            write_dynamic_display(write, entry, version, &dynamic_recipes[index], stations)?
        }
        RecipeBookDisplay::DynamicTransmute { index, materials } => {
            write_dynamic_transmute_display(
                write,
                entry,
                version,
                crafting_table,
                &dynamic_recipes[index],
                materials,
            )?
        }
    };
    Ok(written)
}

/// Vanilla `ClientboundPlaceGhostRecipePacket` since 1.21.2: the display of the recipe the
/// player lacks the ingredients for. Older clients get the recipe id.
///
/// Kept apart from [`super::CPlaceGhostRecipe`] so the plugin packet mapping stays as it is.
pub struct CPlaceGhostRecipeDisplay<'a> {
    pub window_id: u8,
    pub display: RecipeBookDisplay,
    pub dynamic_recipes: &'a [DynamicRecipe],
    pub recipe_id: &'a str,
}

impl crate::packet::MultiVersionJavaPacket for CPlaceGhostRecipeDisplay<'_> {
    #[inline]
    fn to_id(version: JavaMinecraftVersion) -> i32 {
        PLACE_GHOST_RECIPE.to_id(version)
    }
}

impl ClientPacket for CPlaceGhostRecipeDisplay<'_> {
    fn write_packet_data(
        &self,
        mut write: impl Write,
        version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        write.write_container_id(&VarInt(i32::from(self.window_id)), version)?;
        if *version < JavaMinecraftVersion::V_1_21_2 {
            return write.write_string(self.recipe_id);
        }
        let mut display = Vec::new();
        write_display(
            &mut display,
            self.display,
            self.dynamic_recipes,
            None,
            *version,
            display_stations()?,
        )?;
        write
            .write_all(&display)
            .map_err(|err| WritingError::Message(err.to_string()))
    }
}

fn write_recipe_book_add(
    write: impl Write,
    version: JavaMinecraftVersion,
    replace: bool,
    dynamic_recipes: &[DynamicRecipe],
    entries: Option<&HashMap<i32, u8>>,
) -> Result<(), WritingError> {
    {
        let mut out = write;
        // Entries go to a buffer first: with `entries` only some displays are written, and the
        // count comes before them.
        let mut body: Vec<u8> = Vec::new();
        let mut written_count: i32 = 0;
        let write = &mut body;

        let stations = display_stations()?;

        let mut group_ids: HashMap<Cow<'_, str>, i32> = HashMap::new();
        let mut next_group_id: i32 = 0;
        let highlight = !replace;

        for (display_id, display) in recipe_book_displays(dynamic_recipes)
            .into_iter()
            .enumerate()
        {
            let display_id = display_id as i32;
            let (group, notification) = display_group(display, dynamic_recipes);
            // Group ids are resolved for every display, sent or not, so they stay the same in
            // every packet.
            let group_id = resolve_group_id_owned(&mut group_ids, &mut next_group_id, group);
            let Some(flags) = flags_for(
                entries,
                display_id,
                entry_flags(replace, notification, highlight),
            ) else {
                continue;
            };
            let entry = EntryInfo {
                display_id,
                group_id,
                flags,
            };
            let written = write_display(
                write,
                display,
                dynamic_recipes,
                Some(entry),
                version,
                stations,
            )?;
            if written {
                written_count += 1;
            }
        }

        out.write_var_int(&VarInt(written_count))?;
        out.write_all(&body)
            .map_err(|err| WritingError::Message(err.to_string()))?;
        // replace flag
        out.write_bool(replace)?;
        Ok(())
    }
}

fn resolve_group_id_owned<'a>(
    group_ids: &mut HashMap<Cow<'a, str>, i32>,
    next_group_id: &mut i32,
    group: Option<Cow<'a, str>>,
) -> Option<i32> {
    let key = group?;
    Some(*group_ids.entry(key).or_insert_with(|| {
        let id = *next_group_id;
        *next_group_id += 1;
        id
    }))
}

fn write_dynamic_ingredient_slot_display(
    write: &mut impl Write,
    ingredient: &crate::codec::recipe::OwnedRecipeIngredient,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    match ingredient {
        crate::codec::recipe::OwnedRecipeIngredient::Simple(id) => {
            let key = id.strip_prefix("minecraft:").unwrap_or(id);
            if let Some(item) = Item::from_registry_key(key) {
                write_item_slot_display(write, item, version)?;
            } else {
                write_empty_slot_display(write, version)?;
            }
        }
        crate::codec::recipe::OwnedRecipeIngredient::Tagged(tag) => {
            if let Some(items) = resolve_item_tag(tag) {
                if items.len() == 1 {
                    write_item_slot_display(write, items[0], version)?;
                } else {
                    write.write_var_int(&VarInt(SLOT_DISPLAY_COMPOSITE as i32))?;
                    write.write_var_int(&VarInt(items.len() as i32))?;
                    for item in &items {
                        write_item_slot_display(write, item, version)?;
                    }
                }
            } else {
                write_empty_slot_display(write, version)?;
            }
        }
        crate::codec::recipe::OwnedRecipeIngredient::OneOf(ids) => {
            let items: Vec<&Item> = ids
                .iter()
                .filter_map(|id| {
                    let key = id.strip_prefix("minecraft:").unwrap_or(id);
                    Item::from_registry_key(key)
                })
                .collect();

            if items.is_empty() {
                write_empty_slot_display(write, version)?;
            } else if items.len() == 1 {
                write_item_slot_display(write, items[0], version)?;
            } else {
                write.write_var_int(&VarInt(SLOT_DISPLAY_COMPOSITE as i32))?;
                write.write_var_int(&VarInt(items.len() as i32))?;
                for item in &items {
                    write_item_slot_display(write, item, version)?;
                }
            }
        }
        crate::codec::recipe::OwnedRecipeIngredient::Exact(stack) => {
            write_full_stack_slot_display(write, &stack.0, version)?;
        }
        crate::codec::recipe::OwnedRecipeIngredient::Custom(id) => {
            if let Some(stack) = pumpkin_data::custom_item::get(id) {
                write_full_stack_slot_display(write, &stack, version)?;
            } else {
                write_empty_slot_display(write, version)?;
            }
        }
    }
    Ok(())
}

fn write_dynamic_ingredient_holderset(
    write: &mut impl Write,
    ingredient: &crate::codec::recipe::OwnedRecipeIngredient,
) -> Result<(), WritingError> {
    match ingredient {
        crate::codec::recipe::OwnedRecipeIngredient::Simple(id) => {
            let key = id.strip_prefix("minecraft:").unwrap_or(id);
            write.write_var_int(&VarInt(2))?;
            if let Some(item) = Item::from_registry_key(key) {
                write.write_var_int(&VarInt(item.id as i32))?;
            } else {
                write.write_var_int(&VarInt(0))?;
            }
        }
        crate::codec::recipe::OwnedRecipeIngredient::Tagged(tag) => {
            if let Some(items) = resolve_item_tag(tag) {
                write.write_var_int(&VarInt(items.len() as i32 + 1))?;
                for item in &items {
                    write.write_var_int(&VarInt(item.id as i32))?;
                }
            } else {
                let tag = tag.strip_prefix('#').unwrap_or(tag);
                let full_tag = if tag.contains(':') {
                    tag.to_string()
                } else {
                    format!("minecraft:{tag}")
                };
                write.write_var_int(&VarInt(0))?;
                write.write_string(&full_tag)?;
            }
        }
        crate::codec::recipe::OwnedRecipeIngredient::OneOf(ids) => {
            let items: Vec<i32> = ids
                .iter()
                .filter_map(|id| {
                    let key = id.strip_prefix("minecraft:").unwrap_or(id);
                    Item::from_registry_key(key).map(|item| item.id as i32)
                })
                .collect();
            if items.is_empty() {
                write.write_var_int(&VarInt(2))?;
                write.write_var_int(&VarInt(0))?;
            } else {
                write.write_var_int(&VarInt(items.len() as i32 + 1))?;
                for id in &items {
                    write.write_var_int(&VarInt(*id))?;
                }
            }
        }
        crate::codec::recipe::OwnedRecipeIngredient::Exact(stack) => {
            // The client matches ingredients by item; components are checked by the server.
            write.write_var_int(&VarInt(2))?;
            write.write_var_int(&VarInt(i32::from(stack.0.item.id)))?;
        }
        crate::codec::recipe::OwnedRecipeIngredient::Custom(id) => {
            let item = pumpkin_data::custom_item::get(id).map_or(0, |stack| stack.item.id);
            write.write_var_int(&VarInt(2))?;
            write.write_var_int(&VarInt(i32::from(item)))?;
        }
    }
    Ok(())
}

/// A `minecraft:item_stack` slot display carrying the stack's components (plugin items).
fn write_full_stack_slot_display(
    write: &mut impl Write,
    stack: &ItemStack,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    if stack.is_empty() {
        return write_empty_slot_display(write, version);
    }
    write.write_var_int(&VarInt(SLOT_DISPLAY_ITEM_STACK as i32))?;
    ItemStackTemplateSerializer::from(stack.clone()).write_with_version(write, &version)
}

fn write_dynamic_result_slot_display(
    write: &mut impl Write,
    result: &crate::codec::recipe::OwnedRecipeResult,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    if let Some(stack) = &result.stack {
        return write_full_stack_slot_display(write, &stack.0, version);
    }
    let key = result
        .item_id
        .strip_prefix("minecraft:")
        .unwrap_or(&result.item_id);
    if let Some(item) = Item::from_registry_key(key) {
        write_item_stack_slot_display(write, item, result.count, version)?;
    } else {
        write_empty_slot_display(write, version)?;
    }
    Ok(())
}

/// A slot a smithing recipe leaves out shows nothing.
fn write_optional_dynamic_ingredient(
    write: &mut impl Write,
    ingredient: Option<&crate::codec::recipe::OwnedRecipeIngredient>,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    match ingredient {
        Some(ingredient) => write_dynamic_ingredient_slot_display(write, ingredient, version),
        None => write_empty_slot_display(write, version),
    }
}

/// [`write_transmute_display`] for a data pack recipe.
fn write_dynamic_transmute_display(
    write: &mut impl Write,
    entry: Option<EntryInfo>,
    version: JavaMinecraftVersion,
    crafting_table: &Item,
    recipe: &DynamicRecipe,
    materials: u8,
) -> Result<bool, WritingError> {
    let DynamicRecipe::Crafting(OwnedCraftingRecipe::Shapeless {
        category,
        ingredients,
        result,
        kind:
            ShapelessKind::Transmute {
                add_material_count_to_result,
                ..
            },
        ..
    }) = recipe
    else {
        return Ok(false);
    };
    let shown = &ingredients[..ingredients.len().min(1 + usize::from(materials))];
    write_display_header(write, entry, RECIPE_DISPLAY_SHAPELESS)?;
    write.write_var_int(&VarInt(shown.len() as i32))?;
    for ingredient in shown {
        write_dynamic_ingredient_slot_display(write, ingredient, version)?;
    }

    let extra = if *add_material_count_to_result {
        materials
    } else {
        0
    };
    let stack_of = |item: &'static Item| {
        let mut stack = ItemStack::new(result.count.saturating_add(extra), item);
        result.apply_components(&mut stack);
        stack
    };
    if let Some(item) = result.item() {
        write_full_stack_slot_display(write, &stack_of(item), version)?;
    } else {
        let items: Vec<&'static Item> = ingredients
            .first()
            .map(owned_ingredient_items)
            .unwrap_or_default()
            .into_iter()
            .filter_map(Item::from_id)
            .collect();
        write.write_var_int(&VarInt(SLOT_DISPLAY_COMPOSITE as i32))?;
        write.write_var_int(&VarInt(items.len() as i32))?;
        for item in items {
            write_full_stack_slot_display(write, &stack_of(item), version)?;
        }
    }
    write_item_slot_display(write, crafting_table, version)?;
    let Some(entry) = entry else {
        return Ok(true);
    };
    write_optional_var_int(write, entry.group_id)?;
    write.write_var_int(&VarInt(crafting_category(category)))?;
    write.write_bool(true)?;
    write.write_var_int(&VarInt(ingredients.len() as i32))?;
    for ingredient in ingredients {
        write_dynamic_ingredient_holderset(write, ingredient)?;
    }
    write.write_u8(entry.flags)?;
    Ok(true)
}

/// [`write_only_with_dye`] for a data pack recipe.
fn write_dynamic_only_with_dye(
    write: &mut impl Write,
    dye: &crate::codec::recipe::OwnedRecipeIngredient,
    version: JavaMinecraftVersion,
) -> Result<(), WritingError> {
    write.write_var_int(&VarInt(SLOT_DISPLAY_ONLY_WITH_COMPONENT as i32))?;
    write_dynamic_ingredient_slot_display(write, dye, version)?;
    write.write_var_int(&VarInt(i32::from(DataComponent::Dye.to_id())))?;
    Ok(())
}

fn write_dynamic_crafting_entry(
    write: &mut impl Write,
    entry: Option<EntryInfo>,
    version: JavaMinecraftVersion,
    crafting_table: &Item,
    recipe: &crate::codec::recipe::OwnedCraftingRecipe,
) -> Result<(), WritingError> {
    match recipe {
        crate::codec::recipe::OwnedCraftingRecipe::Shaped {
            category,
            pattern,
            key,
            result,
            imbue,
            ..
        } => {
            let any_potion = *imbue && has_demo_slot_displays(version);
            let height = pattern.len() as i32;
            let width = pattern.first().map_or(0, String::len) as i32;

            write_entry_id(write, entry)?;
            write.write_var_int(&VarInt(RECIPE_DISPLAY_SHAPED))?;
            write.write_var_int(&VarInt(width))?;
            write.write_var_int(&VarInt(height))?;
            write.write_var_int(&VarInt(width * height))?;
            for (y, row) in pattern.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    if any_potion && (x, y) == (1, 1) {
                        write.write_var_int(&VarInt(SLOT_DISPLAY_WITH_ANY_POTION as i32))?;
                    }
                    if ch == ' ' {
                        write_empty_slot_display(write, version)?;
                    } else if let Some((_, ingredient)) = key.iter().find(|(k, _)| *k == ch) {
                        write_dynamic_ingredient_slot_display(write, ingredient, version)?;
                    } else {
                        write_empty_slot_display(write, version)?;
                    }
                }
            }
            if any_potion {
                write.write_var_int(&VarInt(SLOT_DISPLAY_WITH_ANY_POTION as i32))?;
            }
            write_dynamic_result_slot_display(write, result, version)?;
            write_item_slot_display(write, crafting_table, version)?;
            let Some(entry) = entry else {
                return Ok(());
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(crafting_category(category)))?;

            let mut slots: Vec<&crate::codec::recipe::OwnedRecipeIngredient> = Vec::new();
            for row in pattern {
                for ch in row.chars() {
                    if ch != ' '
                        && let Some((_, ing)) = key.iter().find(|(k, _)| *k == ch)
                    {
                        slots.push(ing);
                    }
                }
            }
            write.write_bool(true)?; // present
            write.write_var_int(&VarInt(slots.len() as i32))?;
            for ing in slots {
                write_dynamic_ingredient_holderset(write, ing)?;
            }
            write.write_u8(entry.flags)?;
        }
        crate::codec::recipe::OwnedCraftingRecipe::Shapeless {
            category,
            ingredients,
            result,
            kind,
            ..
        } => {
            write_entry_id(write, entry)?;
            write.write_var_int(&VarInt(RECIPE_DISPLAY_SHAPELESS))?;
            write.write_var_int(&VarInt(ingredients.len() as i32))?;
            if let (ShapelessKind::Dye, true, [target, dye]) = (
                kind,
                has_demo_slot_displays(version),
                ingredients.as_slice(),
            ) {
                write_dynamic_ingredient_slot_display(write, target, version)?;
                write_dynamic_only_with_dye(write, dye, version)?;
                write.write_var_int(&VarInt(SLOT_DISPLAY_DYED as i32))?;
                write_dynamic_only_with_dye(write, dye, version)?;
                write_dynamic_ingredient_slot_display(write, target, version)?;
            } else {
                for ing in ingredients {
                    write_dynamic_ingredient_slot_display(write, ing, version)?;
                }
                write_dynamic_result_slot_display(write, result, version)?;
            }
            write_item_slot_display(write, crafting_table, version)?;
            let Some(entry) = entry else {
                return Ok(());
            };
            write_optional_var_int(write, entry.group_id)?;
            write.write_var_int(&VarInt(crafting_category(category)))?;

            write.write_bool(true)?;
            write.write_var_int(&VarInt(ingredients.len() as i32))?;
            for ing in ingredients {
                write_dynamic_ingredient_holderset(write, ing)?;
            }
            write.write_u8(entry.flags)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_dynamic_cooking_entry(
    write: &mut impl Write,
    entry: Option<EntryInfo>,
    version: JavaMinecraftVersion,
    station: &Item,
    cooking: &crate::codec::recipe::OwnedCookingRecipe,
    book_category: i32,
) -> Result<(), WritingError> {
    write_entry_id(write, entry)?;
    write.write_var_int(&VarInt(RECIPE_DISPLAY_FURNACE))?;
    write_dynamic_ingredient_slot_display(write, &cooking.ingredient, version)?;
    write_any_fuel_slot_display(write, version)?;
    write_dynamic_result_slot_display(write, &cooking.result, version)?;
    write_item_slot_display(write, station, version)?;
    write.write_var_int(&VarInt(cooking.cooking_time))?;
    write.write_f32_be(cooking.experience)?;
    let Some(entry) = entry else {
        return Ok(());
    };
    write_optional_var_int(write, entry.group_id)?;
    write.write_var_int(&VarInt(book_category))?;
    write.write_bool(true)?;
    write.write_var_int(&VarInt(1))?;
    write_dynamic_ingredient_holderset(write, &cooking.ingredient)?;
    write.write_u8(entry.flags)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_result_writes_the_empty_slot_display() {
        let result = RecipeResultStruct {
            id: "minecraft:air",
            count: 1,
            components: &[],
        };
        for version in [JavaMinecraftVersion::V_1_21_2, JavaMinecraftVersion::V_26_3] {
            let mut bytes = Vec::new();
            write_result_slot_display(&mut bytes, &result, version).unwrap();
            assert_eq!(bytes, [SLOT_DISPLAY_EMPTY as u8]);
        }
    }

    #[test]
    fn replace_packet_lists_every_display() {
        use crate::ser::NetworkReadExt;
        let displays = recipe_book_displays(&[]);
        assert!(
            displays
                .iter()
                .any(|d| matches!(d, RecipeBookDisplay::Stonecutting(_)))
        );
        assert!(
            displays
                .iter()
                .any(|d| matches!(d, RecipeBookDisplay::SmithingTrim(_)))
        );
        assert!(displays.iter().any(|d| matches!(
            d,
            RecipeBookDisplay::Crafting(index)
                if matches!(
                    RECIPES_CRAFTING[*index],
                    CraftingRecipeTypes::CraftingSpecial(SpecialCraftingRecipe::Dye { .. })
                )
        )));
        for version in [JavaMinecraftVersion::V_1_21_2, JavaMinecraftVersion::V_26_3] {
            let mut bytes = Vec::new();
            CRecipeBookAdd::new(true, &[])
                .write_packet_data(&mut bytes, &version)
                .unwrap();
            let mut read = bytes.as_slice();
            assert_eq!(read.get_var_int().unwrap().0 as usize, displays.len());
        }
    }

    #[test]
    fn entries_packet_writes_only_the_given_displays() {
        use crate::ser::NetworkReadExt;
        let displays = recipe_book_displays(&[]);
        let trim = displays
            .iter()
            .position(|d| matches!(d, RecipeBookDisplay::SmithingTrim(_)))
            .unwrap() as i32;
        let entries = HashMap::from([(0, ENTRY_FLAG_HIGHLIGHT), (trim, 0)]);
        let mut bytes = Vec::new();
        CRecipeBookAdd::with_entries(false, &[], &entries)
            .write_packet_data(&mut bytes, &JavaMinecraftVersion::V_26_3)
            .unwrap();
        let mut read = bytes.as_slice();
        assert_eq!(read.get_var_int().unwrap().0, 2);
        assert_eq!(read.get_var_int().unwrap().0, 0);
        assert_eq!(*bytes.last().unwrap(), 0, "replace flag");
    }

    #[test]
    fn vanilla_recipes_serialize_for_every_recipe_book_version() {
        let packet = CRecipeBookAdd::new(true, &[]);
        for version in [JavaMinecraftVersion::V_1_21_2, JavaMinecraftVersion::V_26_3] {
            packet.write_packet_data(Vec::new(), &version).unwrap();
        }
    }
}

/// The body of vanilla `ClientboundUpdateRecipesPacket` (1.21.2+).
///
/// It holds the recipe property sets the client uses to tell which items fit furnace, smithing
/// and brewing slots, then the stonecutter options (`RecipeManager.getSynchronizedItemProperties`
/// and `getSynchronizedStonecutterRecipes`). The stonecutter list keeps the order the server's
/// stonecutter menu filters (vanilla first, then dynamic), so the selected index means the
/// same recipe on both sides.
///
/// # Errors
/// Returns an error when a slot display cannot be written.
#[allow(clippy::too_many_lines)]
pub fn encode_update_recipes(
    dynamic: &[crate::codec::recipe::DynamicRecipe],
    version: JavaMinecraftVersion,
) -> Result<Vec<u8>, WritingError> {
    use crate::codec::recipe::{DynamicRecipe, OwnedCookingRecipeType};
    use std::collections::BTreeSet;

    let mut smithing_base = BTreeSet::new();
    let mut smithing_template = BTreeSet::new();
    let mut smithing_addition = BTreeSet::new();
    let mut furnace = BTreeSet::new();
    let mut blast_furnace = BTreeSet::new();
    let mut smoker = BTreeSet::new();
    let mut campfire = BTreeSet::new();
    let mut brewing_input = BTreeSet::new();
    let mut brewing_reagent = BTreeSet::new();

    for (recipe, _) in RECIPES_SMITHING_TRIM
        .iter()
        .zip(RECIPES_SMITHING_TRIM_IDS)
        .filter(|(_, id)| !replaces_vanilla(dynamic, id))
    {
        smithing_template.extend(vanilla_ingredient_items(&recipe.template));
        smithing_base.extend(vanilla_ingredient_items(&recipe.base));
        smithing_addition.extend(vanilla_ingredient_items(&recipe.addition));
    }
    for (recipe, _) in RECIPES_SMITHING_TRANSFORM
        .iter()
        .zip(RECIPES_SMITHING_TRANSFORM_IDS)
        .filter(|(_, id)| !replaces_vanilla(dynamic, id))
    {
        smithing_template.extend(vanilla_ingredient_items(&recipe.template));
        smithing_base.extend(vanilla_ingredient_items(&recipe.base));
        smithing_addition.extend(vanilla_ingredient_items(&recipe.addition));
    }
    for recipe in RECIPES_COOKING
        .iter()
        .filter(|recipe| !replaces_vanilla(dynamic, cooking_recipe_id(recipe)))
    {
        let (set, cooking) = match recipe {
            CookingRecipeType::Smelting(r) => (&mut furnace, r),
            CookingRecipeType::Blasting(r) => (&mut blast_furnace, r),
            CookingRecipeType::Smoking(r) => (&mut smoker, r),
            CookingRecipeType::CampfireCooking(r) => (&mut campfire, r),
        };
        set.extend(vanilla_ingredient_items(&cooking.ingredient));
    }
    for recipe in pumpkin_data::potion_brewing::BREWING_RECIPES
        .iter()
        .filter(|recipe| !replaces_vanilla(dynamic, recipe.id))
    {
        brewing_input.insert(recipe.from_item.id);
        brewing_reagent.insert(recipe.ingredient.id);
    }
    for recipe in dynamic {
        match recipe {
            DynamicRecipe::Cooking(cooking) => {
                let (set, r) = match cooking {
                    OwnedCookingRecipeType::Smelting(r) => (&mut furnace, r),
                    OwnedCookingRecipeType::Blasting(r) => (&mut blast_furnace, r),
                    OwnedCookingRecipeType::Smoking(r) => (&mut smoker, r),
                    OwnedCookingRecipeType::CampfireCooking(r) => (&mut campfire, r),
                };
                set.extend(owned_ingredient_items(&r.ingredient));
            }
            DynamicRecipe::SmithingTransform(r) => {
                smithing_template.extend(r.template.iter().flat_map(owned_ingredient_items));
                smithing_base.extend(owned_ingredient_items(&r.base));
                smithing_addition.extend(r.addition.iter().flat_map(owned_ingredient_items));
            }
            DynamicRecipe::SmithingTrim(r) => {
                smithing_template.extend(owned_ingredient_items(&r.template));
                smithing_base.extend(owned_ingredient_items(&r.base));
                smithing_addition.extend(owned_ingredient_items(&r.addition));
            }
            DynamicRecipe::Brewing(r) => {
                brewing_input.extend(owned_ingredient_items(&r.input));
                brewing_reagent.extend(owned_ingredient_items(&r.reagent));
            }
            _ => {}
        }
    }

    let sets: [(&str, BTreeSet<u16>); 9] = [
        ("minecraft:smithing_base", smithing_base),
        ("minecraft:smithing_template", smithing_template),
        ("minecraft:smithing_addition", smithing_addition),
        ("minecraft:furnace_input", furnace),
        ("minecraft:blast_furnace_input", blast_furnace),
        ("minecraft:smoker_input", smoker),
        ("minecraft:campfire_input", campfire),
        ("minecraft:brewing_input", brewing_input),
        ("minecraft:brewing_reagent", brewing_reagent),
    ];
    let mut buf = Vec::new();
    buf.write_var_int(&VarInt(sets.len() as i32))?;
    for (key, items) in &sets {
        buf.write_string(key)?;
        buf.write_var_int(&VarInt(items.len() as i32))?;
        for id in items {
            buf.write_var_int(&VarInt(i32::from(*id)))?;
        }
    }

    // In the order the stonecutter menu counts its options.
    let options: Vec<_> = recipe_book_displays(dynamic)
        .into_iter()
        .filter(|display| match display {
            RecipeBookDisplay::Stonecutting(_) => true,
            RecipeBookDisplay::Dynamic(index) => {
                matches!(dynamic[*index], DynamicRecipe::Stonecutting(_))
            }
            _ => false,
        })
        .collect();
    buf.write_var_int(&VarInt(options.len() as i32))?;
    for option in options {
        match option {
            RecipeBookDisplay::Stonecutting(index) => {
                let recipe = &RECIPES_STONECUTTING[index];
                write_ingredient_holderset(&mut buf, &recipe.ingredient)?;
                write_result_slot_display(&mut buf, &recipe.result, version)?;
            }
            RecipeBookDisplay::Dynamic(index) => {
                if let DynamicRecipe::Stonecutting(recipe) = &dynamic[index] {
                    write_dynamic_ingredient_holderset(&mut buf, &recipe.ingredient)?;
                    write_dynamic_result_slot_display(&mut buf, &recipe.result, version)?;
                }
            }
            _ => {}
        }
    }
    Ok(buf)
}

/// The items a vanilla recipe ingredient takes.
#[must_use]
pub fn vanilla_ingredient_items(ingredient: &RecipeIngredientTypes) -> Vec<u16> {
    match ingredient {
        RecipeIngredientTypes::Simple(id) => {
            Item::from_registry_key(id.strip_prefix("minecraft:").unwrap_or(id))
                .map(|item| item.id)
                .into_iter()
                .collect()
        }
        RecipeIngredientTypes::Tagged(tag) => resolve_item_tag(tag)
            .unwrap_or_default()
            .into_iter()
            .map(|item| item.id)
            .collect(),
        RecipeIngredientTypes::OneOf(ids) => ids
            .iter()
            .filter_map(|id| Item::from_registry_key(id.strip_prefix("minecraft:").unwrap_or(id)))
            .map(|item| item.id)
            .collect(),
    }
}

/// The items a plugin or datapack recipe ingredient takes.
#[must_use]
pub fn owned_ingredient_items(
    ingredient: &crate::codec::recipe::OwnedRecipeIngredient,
) -> Vec<u16> {
    use crate::codec::recipe::OwnedRecipeIngredient;
    match ingredient {
        OwnedRecipeIngredient::Simple(id) => {
            Item::from_registry_key(id.strip_prefix("minecraft:").unwrap_or(id))
                .map(|item| item.id)
                .into_iter()
                .collect()
        }
        OwnedRecipeIngredient::Tagged(tag) => resolve_item_tag(tag)
            .unwrap_or_default()
            .into_iter()
            .map(|item| item.id)
            .collect(),
        OwnedRecipeIngredient::OneOf(ids) => ids
            .iter()
            .filter_map(|id| Item::from_registry_key(id.strip_prefix("minecraft:").unwrap_or(id)))
            .map(|item| item.id)
            .collect(),
        OwnedRecipeIngredient::Exact(stack) => vec![stack.0.item.id],
        OwnedRecipeIngredient::Custom(id) => pumpkin_data::custom_item::get(id)
            .map(|stack| stack.item.id)
            .into_iter()
            .collect(),
    }
}

#[cfg(test)]
mod update_recipes_tests {
    use super::encode_update_recipes;
    use crate::VarInt;
    use crate::codec::recipe::{
        DynamicRecipe, OwnedRecipeIngredient, OwnedRecipeResult, OwnedStonecutterRecipe,
    };
    use crate::ser::NetworkReadExt;
    use pumpkin_data::recipes::RECIPES_STONECUTTING;
    use pumpkin_util::version::JavaMinecraftVersion;

    #[test]
    fn property_sets_then_stonecutter_options() {
        let dynamic = vec![DynamicRecipe::Stonecutting(OwnedStonecutterRecipe {
            recipe_id: "test:cut".into(),
            group: None,
            show_notification: true,
            ingredient: OwnedRecipeIngredient::Simple("minecraft:dirt".into()),
            result: OwnedRecipeResult {
                item_id: "minecraft:stone".into(),
                count: 2,
                stack: None,
            },
        })];
        let body = encode_update_recipes(&dynamic, JavaMinecraftVersion::V_26_3).unwrap();
        let mut read = body.as_slice();
        let sets = read.get_var_int().unwrap().0;
        assert_eq!(sets, 9);
        let mut furnace_items = 0;
        for _ in 0..sets {
            let key = read.get_str().unwrap();
            let count = read.get_var_int().unwrap().0;
            for _ in 0..count {
                read.get_var_int().unwrap();
            }
            if &*key == "minecraft:furnace_input" {
                furnace_items = count;
            }
        }
        assert!(furnace_items > 50, "furnace inputs: {furnace_items}");
        let options = read.get_var_int().unwrap();
        assert_eq!(options, VarInt((RECIPES_STONECUTTING.len() + 1) as i32));
    }
}
