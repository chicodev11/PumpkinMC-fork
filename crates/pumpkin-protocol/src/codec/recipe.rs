use pumpkin_data::recipes::RecipeCategoryTypes;

use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::Taggable;

#[derive(Clone, Debug)]
pub enum OwnedRecipeIngredient {
    Simple(String),
    Tagged(String),
    OneOf(Vec<String>),
    /// Paper `RecipeChoice.ExactChoice`: the same item with the same components (count
    /// ignored), for plugin items that share a vanilla item.
    Exact(RecipeStack),
    /// A custom item by its id: the same vanilla item holding the registered custom data,
    /// whatever its other components are (worn, enchanted or renamed).
    Custom(String),
}

/// An item stack held by a plugin recipe (an exact ingredient or a result with components).
#[derive(Clone)]
pub struct RecipeStack(pub ItemStack);

impl std::fmt::Debug for RecipeStack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecipeStack")
            .field("item", &self.0.item.registry_key)
            .field("count", &self.0.item_count)
            .field("components", &self.0.patch.len())
            .finish()
    }
}

impl OwnedRecipeIngredient {
    /// Matches by item only. Clients see an `Exact` ingredient as its item, so code that must
    /// agree with the client (recipe indexes) uses this; crafting checks use `match_stack`.
    #[must_use]
    pub fn match_item(&self, item: &Item) -> bool {
        match self {
            Self::Exact(stack) => stack.0.item.id == item.id,
            Self::Custom(id) => {
                pumpkin_data::custom_item::get(id).is_some_and(|stack| stack.item.id == item.id)
            }
            Self::Simple(id) => {
                let name = format!("minecraft:{}", item.registry_key);
                name == *id
            }
            Self::Tagged(tag) => item.is_tagged_with(tag).unwrap_or(false),
            Self::OneOf(ids) => {
                let name = format!("minecraft:{}", item.registry_key);
                ids.contains(&name)
            }
        }
    }

    /// Matches a whole stack: `Exact` also compares components, and a custom item counts as
    /// the items it stands in for.
    #[must_use]
    pub fn match_stack(&self, stack: &ItemStack) -> bool {
        self.match_stack_or(stack, &pumpkin_data::custom_item::recipe_substitutes(stack))
    }

    /// Matches a whole stack that also counts as each of `substitutes`.
    #[must_use]
    pub fn match_stack_or(
        &self,
        stack: &ItemStack,
        substitutes: &pumpkin_data::custom_item::RecipeSubstitutes,
    ) -> bool {
        match self {
            Self::Exact(expected) => expected.0.are_items_and_components_equal(stack),
            Self::Custom(id) => pumpkin_data::custom_item::get(id)
                .is_some_and(|custom| pumpkin_data::custom_item::is_made_from(stack, &custom)),
            _ => substitutes.any(stack.item, |item| self.match_item(item)),
        }
    }

    /// The single item this ingredient names, if it names exactly one by id.
    #[must_use]
    pub fn simple_item(&self) -> Option<&'static Item> {
        match self {
            Self::Simple(id) => {
                Item::from_registry_key(id.strip_prefix("minecraft:").unwrap_or(id))
            }
            Self::Exact(stack) => Some(stack.0.item),
            Self::Custom(id) => pumpkin_data::custom_item::get(id).map(|stack| stack.item),
            Self::Tagged(_) | Self::OneOf(_) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OwnedRecipeResult {
    pub item_id: String,
    pub count: u8,
    /// The full result with its components when a plugin registered one (custom items);
    /// `item_id` and `count` still describe it for code that only needs those.
    pub stack: Option<RecipeStack>,
}

impl OwnedRecipeResult {
    /// The item of the result; `None` when a transmute recipe keeps the input's item.
    #[must_use]
    pub fn item(&self) -> Option<&'static Item> {
        Item::from_registry_key(
            self.item_id
                .strip_prefix("minecraft:")
                .unwrap_or(&self.item_id),
        )
    }

    /// Vanilla `TransmuteRecipe.createWithOriginalComponents`: the result with the changed
    /// components of `input`, on which its own go last.
    #[must_use]
    pub fn transmute(&self, input: &ItemStack, extra_count: u8) -> ItemStack {
        let mut result = input.transmute_copy(
            self.item().unwrap_or(input.item),
            self.count.saturating_add(extra_count),
        );
        self.apply_components(&mut result);
        result
    }

    /// Puts the recipe's own components on `stack`.
    pub fn apply_components(&self, stack: &mut ItemStack) {
        if let Some(template) = &self.stack {
            for (component, value) in &template.0.patch {
                stack.patch.retain(|(existing, _)| existing != component);
                stack.patch.push((*component, value.clone()));
            }
        }
    }

    /// The result as a stack: the plugin's full stack, or `count` of `item_id`.
    #[must_use]
    pub fn to_stack(&self) -> ItemStack {
        if let Some(stack) = &self.stack {
            return stack.0.clone();
        }
        Item::from_registry_key(
            self.item_id
                .strip_prefix("minecraft:")
                .unwrap_or(&self.item_id),
        )
        .map_or_else(
            || ItemStack::EMPTY.clone(),
            |item| ItemStack::new(self.count, item),
        )
    }
}

#[derive(Clone, Debug)]
pub enum OwnedCraftingRecipe {
    Shaped {
        recipe_id: Option<String>,
        category: RecipeCategoryTypes,
        group: Option<String>,
        show_notification: bool,
        key: Vec<(char, OwnedRecipeIngredient)>,
        pattern: Vec<String>,
        result: OwnedRecipeResult,
        /// Vanilla `ImbueRecipe`: the result takes the potion of the item in the middle.
        imbue: bool,
    },
    Shapeless {
        recipe_id: Option<String>,
        category: RecipeCategoryTypes,
        group: Option<String>,
        show_notification: bool,
        /// For [`ShapelessKind::Transmute`] the input, then the most material it takes; for
        /// [`ShapelessKind::Dye`] the target and the dye.
        ingredients: Vec<OwnedRecipeIngredient>,
        result: OwnedRecipeResult,
        kind: ShapelessKind,
    },
}

/// What a shapeless recipe does with its ingredients.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapelessKind {
    Plain,
    /// Vanilla `TransmuteRecipe`: the result keeps the input's components.
    Transmute {
        min_materials: u8,
        max_materials: u8,
        add_material_count_to_result: bool,
    },
    /// Vanilla `DyeRecipe`: the result keeps the target's components and mixes in the dyes.
    Dye,
}

#[derive(Clone, Debug)]
pub struct OwnedCookingRecipe {
    pub recipe_id: String,
    pub category: RecipeCategoryTypes,
    pub group: Option<String>,
    pub show_notification: bool,
    pub ingredient: OwnedRecipeIngredient,
    pub cooking_time: i32,
    pub experience: f32,
    pub result: OwnedRecipeResult,
}

#[derive(Clone, Debug)]
pub enum OwnedCookingRecipeType {
    Blasting(OwnedCookingRecipe),
    Smelting(OwnedCookingRecipe),
    Smoking(OwnedCookingRecipe),
    CampfireCooking(OwnedCookingRecipe),
}

#[derive(Clone, Debug)]
pub struct OwnedBrewingRecipe {
    pub recipe_id: String,
    pub input_item: String,
    pub input_potion: Option<String>,
    pub reagent: String,
    pub output_item: String,
    pub output_potion: Option<String>,
    /// Plugin recipes: the bottle input must equal this stack (item and components).
    pub input_exact: Option<RecipeStack>,
    /// Plugin recipes: the reagent must equal this stack (item and components, e.g. custom data).
    pub reagent_exact: Option<RecipeStack>,
    /// Plugin recipes: the full output stack, replacing `output_item`/`output_potion`.
    pub output_stack: Option<RecipeStack>,
}

impl OwnedBrewingRecipe {
    /// Whether `stack` is this recipe's reagent.
    #[must_use]
    pub fn matches_reagent(&self, stack: &ItemStack) -> bool {
        self.reagent_exact.as_ref().map_or_else(
            || format!("minecraft:{}", stack.item.registry_key) == self.reagent,
            |exact| exact.0.are_items_and_components_equal(stack),
        )
    }

    /// Whether `stack` is this recipe's bottle input (ignoring the potion, checked separately).
    #[must_use]
    pub fn matches_input(&self, stack: &ItemStack) -> bool {
        self.input_exact.as_ref().map_or_else(
            || format!("minecraft:{}", stack.item.registry_key) == self.input_item,
            |exact| exact.0.are_items_and_components_equal(stack),
        )
    }
}

#[derive(Clone, Debug)]
pub struct OwnedStonecutterRecipe {
    pub recipe_id: String,
    pub group: Option<String>,
    pub show_notification: bool,
    pub ingredient: OwnedRecipeIngredient,
    pub result: OwnedRecipeResult,
}

#[derive(Clone, Debug)]
pub struct OwnedSmithingTransformRecipe {
    pub recipe_id: String,
    pub show_notification: bool,
    /// `None` when the slot has to stay empty, like `addition`.
    pub template: Option<OwnedRecipeIngredient>,
    pub base: OwnedRecipeIngredient,
    pub addition: Option<OwnedRecipeIngredient>,
    pub result: OwnedRecipeResult,
}

#[derive(Clone, Debug)]
pub struct OwnedSmithingTrimRecipe {
    pub recipe_id: String,
    pub show_notification: bool,
    pub template: OwnedRecipeIngredient,
    pub base: OwnedRecipeIngredient,
    pub addition: OwnedRecipeIngredient,
    pub pattern: String,
}

#[derive(Clone, Debug)]
pub struct OwnedSpecialCraftingRecipe {
    pub recipe_id: String,
    pub category: RecipeCategoryTypes,
}

#[derive(Clone, Debug)]
pub enum DynamicRecipe {
    Crafting(OwnedCraftingRecipe),
    Cooking(OwnedCookingRecipeType),
    Brewing(OwnedBrewingRecipe),
    Stonecutting(OwnedStonecutterRecipe),
    SmithingTransform(OwnedSmithingTransformRecipe),
    SmithingTrim(OwnedSmithingTrimRecipe),
    SpecialCrafting(OwnedSpecialCraftingRecipe),
}

impl DynamicRecipe {
    /// Vanilla `Recipe.showNotification`.
    #[must_use]
    pub const fn show_notification(&self) -> bool {
        match self {
            Self::Crafting(
                OwnedCraftingRecipe::Shaped {
                    show_notification, ..
                }
                | OwnedCraftingRecipe::Shapeless {
                    show_notification, ..
                },
            ) => *show_notification,
            Self::Cooking(
                OwnedCookingRecipeType::Blasting(r)
                | OwnedCookingRecipeType::Smelting(r)
                | OwnedCookingRecipeType::Smoking(r)
                | OwnedCookingRecipeType::CampfireCooking(r),
            ) => r.show_notification,
            Self::Stonecutting(r) => r.show_notification,
            Self::SmithingTransform(r) => r.show_notification,
            Self::SmithingTrim(r) => r.show_notification,
            Self::Brewing(_) | Self::SpecialCrafting(_) => true,
        }
    }

    #[must_use]
    pub fn recipe_id(&self) -> Option<&str> {
        match self {
            Self::Crafting(
                OwnedCraftingRecipe::Shaped { recipe_id, .. }
                | OwnedCraftingRecipe::Shapeless { recipe_id, .. },
            ) => recipe_id.as_deref(),
            Self::Cooking(
                OwnedCookingRecipeType::Blasting(r)
                | OwnedCookingRecipeType::Smelting(r)
                | OwnedCookingRecipeType::Smoking(r)
                | OwnedCookingRecipeType::CampfireCooking(r),
            ) => Some(&r.recipe_id),
            Self::Brewing(r) => Some(&r.recipe_id),
            Self::Stonecutting(r) => Some(&r.recipe_id),
            Self::SmithingTransform(r) => Some(&r.recipe_id),
            Self::SmithingTrim(r) => Some(&r.recipe_id),
            Self::SpecialCrafting(r) => Some(&r.recipe_id),
        }
    }
}
