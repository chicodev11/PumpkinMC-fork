use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU8, Ordering};

use crate::crafting::recipe_provider::{RecipeProvider, comes_before_vanilla};
use crate::player::player_inventory::PlayerInventory;
use crate::screen_handler::{
    InventoryPlayer, ScreenHandler, ScreenHandlerBehaviour, ScreenProperty,
};
use crate::slot::Slot;
use crate::window_property::PropertyDelegate;

use crate::inventory::Inventory;
use crate::inventory::SimpleInventory;
use pumpkin_data::custom_item::RecipeSubstitutes;
use pumpkin_data::data_component_impl::{ProvidesTrimMaterialImpl, TrimImpl};
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::recipes::{
    RECIPES_SMITHING_TRANSFORM, RECIPES_SMITHING_TRANSFORM_IDS, RECIPES_SMITHING_TRIM,
    RECIPES_SMITHING_TRIM_IDS, RecipeIngredientTypes, SmithingTransformRecipe, SmithingTrimRecipe,
};
use pumpkin_data::screen::WindowType;
use pumpkin_data::statistic::StatisticCategory;
use pumpkin_data::world::WorldEvent;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::codec::recipe::{DynamicRecipe, OwnedRecipeIngredient, replaces_vanilla};
use pumpkin_protocol::java::server::play::SlotActionType;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SmithingInputSlotKind {
    Template,
    Base,
    Addition,
}

/// Vanilla `RecipePropertySet.SMITHING_*`: whether a recipe takes `stack` in the slot the getters
/// name.
fn is_smithing_part(
    stack: &ItemStack,
    provider: Option<&dyn RecipeProvider>,
    transform_part: fn(&SmithingTransformRecipe) -> &RecipeIngredientTypes,
    trim_part: fn(&SmithingTrimRecipe) -> &RecipeIngredientTypes,
    dynamic_part: fn(&DynamicRecipe) -> Option<&OwnedRecipeIngredient>,
) -> bool {
    let substitutes = pumpkin_data::custom_item::recipe_substitutes(stack);
    let dynamic = provider.map_or_else(Vec::new, RecipeProvider::get_dynamic_recipes);
    let fits = |part: &RecipeIngredientTypes, id: &str| {
        part.match_item_or(stack.item, &substitutes) && !replaces_vanilla(&dynamic, id)
    };
    RECIPES_SMITHING_TRANSFORM
        .iter()
        .zip(RECIPES_SMITHING_TRANSFORM_IDS)
        .any(|(recipe, id)| fits(transform_part(recipe), id))
        || RECIPES_SMITHING_TRIM
            .iter()
            .zip(RECIPES_SMITHING_TRIM_IDS)
            .any(|(recipe, id)| fits(trim_part(recipe), id))
        || dynamic
            .iter()
            .filter_map(dynamic_part)
            .any(|part| part.match_item(stack.item) || part.match_stack_or(stack, &substitutes))
}

#[must_use]
pub fn is_smithing_template_item(stack: &ItemStack, provider: Option<&dyn RecipeProvider>) -> bool {
    is_smithing_part(
        stack,
        provider,
        |recipe| &recipe.template,
        |recipe| &recipe.template,
        |recipe| match recipe {
            DynamicRecipe::SmithingTransform(r) => r.template.as_ref(),
            DynamicRecipe::SmithingTrim(r) => Some(&r.template),
            _ => None,
        },
    )
}

#[must_use]
pub fn is_smithing_base_item(stack: &ItemStack, provider: Option<&dyn RecipeProvider>) -> bool {
    is_smithing_part(
        stack,
        provider,
        |recipe| &recipe.base,
        |recipe| &recipe.base,
        |recipe| match recipe {
            DynamicRecipe::SmithingTransform(r) => Some(&r.base),
            DynamicRecipe::SmithingTrim(r) => Some(&r.base),
            _ => None,
        },
    )
}

#[must_use]
pub fn is_smithing_addition_item(stack: &ItemStack, provider: Option<&dyn RecipeProvider>) -> bool {
    is_smithing_part(
        stack,
        provider,
        |recipe| &recipe.addition,
        |recipe| &recipe.addition,
        |recipe| match recipe {
            DynamicRecipe::SmithingTransform(r) => r.addition.as_ref(),
            DynamicRecipe::SmithingTrim(r) => Some(&r.addition),
            _ => None,
        },
    )
}

pub struct SmithingErrorDelegate(Arc<AtomicI32>);

impl PropertyDelegate for SmithingErrorDelegate {
    fn get_property(&self, index: i32) -> i32 {
        if index == 0 {
            self.0.load(Ordering::Relaxed)
        } else {
            0
        }
    }

    fn set_property(&self, index: i32, value: i32) {
        if index == 0 {
            self.0.store(value, Ordering::Relaxed);
        }
    }

    fn get_properties_size(&self) -> i32 {
        1
    }
}

pub struct SmithingInputSlot {
    pub inventory: Arc<dyn Inventory>,
    pub index: usize,
    pub id: AtomicU8,
    pub kind: SmithingInputSlotKind,
    pub recipe_provider: Option<Arc<dyn RecipeProvider>>,
}

impl SmithingInputSlot {
    pub fn new(
        inventory: Arc<dyn Inventory>,
        index: usize,
        kind: SmithingInputSlotKind,
        recipe_provider: Option<Arc<dyn RecipeProvider>>,
    ) -> Self {
        Self {
            inventory,
            index,
            id: AtomicU8::new(0),
            kind,
            recipe_provider,
        }
    }
}

impl Slot for SmithingInputSlot {
    fn get_inventory(&self) -> Arc<dyn Inventory> {
        self.inventory.clone()
    }

    fn get_index(&self) -> usize {
        self.index
    }

    fn set_id(&self, id: usize) {
        self.id.store(id as u8, Ordering::Relaxed);
    }

    fn can_insert(&self, stack: &ItemStack) -> bool {
        let provider = self.recipe_provider.as_deref();
        match self.kind {
            SmithingInputSlotKind::Template => is_smithing_template_item(stack, provider),
            SmithingInputSlotKind::Base => is_smithing_base_item(stack, provider),
            SmithingInputSlotKind::Addition => is_smithing_addition_item(stack, provider),
        }
    }

    fn mark_dirty(&self) {
        self.inventory.mark_dirty();
    }
}

pub struct SmithingTableScreenHandler {
    behaviour: ScreenHandlerBehaviour,
    pub input_inventory: Arc<SimpleInventory>,
    pub output_inventory: Arc<SimpleInventory>,
    pub has_recipe_error: Arc<AtomicI32>,
    pub recipe_provider: Option<Arc<dyn RecipeProvider>>,
    /// The recipe behind the current result (vanilla `ResultContainer.recipeUsed`).
    pub recipe_used: Arc<std::sync::Mutex<Option<String>>>,
}

/// Vanilla `Ingredient.testOptionalIngredient`: a part the recipe leaves out has to be empty.
fn matches_optional(
    ingredient: Option<&OwnedRecipeIngredient>,
    stack: &ItemStack,
    substitutes: &RecipeSubstitutes,
) -> bool {
    ingredient.map_or_else(
        || stack.is_empty(),
        |ingredient| ingredient.match_stack_or(stack, substitutes),
    )
}

impl SmithingTableScreenHandler {
    pub fn new(
        sync_id: u8,
        player_inventory: &Arc<PlayerInventory>,
        recipe_provider: Option<Arc<dyn RecipeProvider>>,
    ) -> Self {
        let behaviour = ScreenHandlerBehaviour::new(sync_id, Some(WindowType::Smithing));
        let input_inventory = Arc::new(SimpleInventory::new(3));
        let output_inventory = Arc::new(SimpleInventory::new(1));
        let has_recipe_error = Arc::new(AtomicI32::new(0));

        let mut handler = Self {
            behaviour,
            input_inventory,
            output_inventory,
            has_recipe_error: has_recipe_error.clone(),
            recipe_provider: recipe_provider.clone(),
            recipe_used: Arc::new(std::sync::Mutex::new(None)),
        };

        handler.add_slot(Arc::new(SmithingInputSlot::new(
            handler.input_inventory.clone(),
            0,
            SmithingInputSlotKind::Template,
            recipe_provider.clone(),
        )));
        handler.add_slot(Arc::new(SmithingInputSlot::new(
            handler.input_inventory.clone(),
            1,
            SmithingInputSlotKind::Base,
            recipe_provider.clone(),
        )));
        handler.add_slot(Arc::new(SmithingInputSlot::new(
            handler.input_inventory.clone(),
            2,
            SmithingInputSlotKind::Addition,
            recipe_provider,
        )));
        let mut output_slot = SmithingOutputSlot::new(
            handler.output_inventory.clone(),
            handler.input_inventory.clone(),
            0,
        );
        output_slot.recipe_used = handler.recipe_used.clone();
        handler.add_slot(Arc::new(output_slot));

        let player_inventory: Arc<dyn Inventory> = player_inventory.clone();
        handler.add_player_slots(&player_inventory);
        handler.add_property(ScreenProperty::new(
            Arc::new(SmithingErrorDelegate(has_recipe_error)),
            0,
        ));

        handler
    }

    fn find_transform_result(
        &self,
        template: &ItemStack,
        base: &ItemStack,
        addition: &ItemStack,
        substitutes: &[RecipeSubstitutes; 3],
    ) -> Option<ItemStack> {
        let dynamic = self.dynamic_recipes();
        let plugin_recipes = self
            .recipe_provider
            .as_ref()
            .map_or(0, |provider| provider.plugin_recipe_count());
        let vanilla = RECIPES_SMITHING_TRANSFORM
            .iter()
            .zip(RECIPES_SMITHING_TRANSFORM_IDS)
            .find(|(recipe, id)| {
                recipe
                    .template
                    .match_item_or(template.item, &substitutes[0])
                    && recipe.base.match_item_or(base.item, &substitutes[1])
                    && recipe
                        .addition
                        .match_item_or(addition.item, &substitutes[2])
                    && !replaces_vanilla(&dynamic, id)
            });
        let added = dynamic.iter().enumerate().find_map(|(index, recipe)| {
            if let DynamicRecipe::SmithingTransform(recipe) = recipe
                && matches_optional(recipe.template.as_ref(), template, &substitutes[0])
                && recipe.base.match_stack_or(base, &substitutes[1])
                && matches_optional(recipe.addition.as_ref(), addition, &substitutes[2])
                && recipe.result.item().is_some()
            {
                Some((index, recipe))
            } else {
                None
            }
        });
        if let Some((index, recipe)) = added
            && vanilla.is_none_or(|(_, id)| {
                comes_before_vanilla(index, Some(&recipe.recipe_id), plugin_recipes, id)
            })
        {
            self.set_recipe_used(Some(recipe.recipe_id.clone()));
            return Some(recipe.result.transmute(base, 0));
        }
        let (recipe, id) = vanilla?;
        self.set_recipe_used(Some((*id).to_string()));
        let key = recipe
            .result
            .id
            .strip_prefix("minecraft:")
            .unwrap_or(recipe.result.id);
        let mut result = base.transmute_copy(Item::from_registry_key(key)?, recipe.result.count);
        for (component, value) in recipe.result.components {
            result.apply_component(*component, Some(value.clone_dyn()));
        }
        Some(result)
    }

    fn find_trim_pattern(
        &self,
        template: &ItemStack,
        base: &ItemStack,
        addition: &ItemStack,
        substitutes: &[RecipeSubstitutes; 3],
    ) -> Option<String> {
        let dynamic = self.dynamic_recipes();
        let plugin_recipes = self
            .recipe_provider
            .as_ref()
            .map_or(0, |provider| provider.plugin_recipe_count());
        let vanilla = RECIPES_SMITHING_TRIM
            .iter()
            .zip(RECIPES_SMITHING_TRIM_IDS)
            .find(|(recipe, id)| {
                recipe
                    .template
                    .match_item_or(template.item, &substitutes[0])
                    && recipe.base.match_item_or(base.item, &substitutes[1])
                    && recipe
                        .addition
                        .match_item_or(addition.item, &substitutes[2])
                    && !replaces_vanilla(&dynamic, id)
            });
        let added = dynamic.iter().enumerate().find_map(|(index, recipe)| {
            if let DynamicRecipe::SmithingTrim(recipe) = recipe
                // Clients cannot be sent a trim whose pattern they do not know.
                && pumpkin_data::dynamic_registry::raw_id("trim_pattern", &recipe.pattern).is_some()
                && recipe.template.match_stack_or(template, &substitutes[0])
                && recipe.base.match_stack_or(base, &substitutes[1])
                && recipe.addition.match_stack_or(addition, &substitutes[2])
            {
                Some((index, recipe))
            } else {
                None
            }
        });
        if let Some((index, recipe)) = added
            && vanilla.is_none_or(|(_, id)| {
                comes_before_vanilla(index, Some(&recipe.recipe_id), plugin_recipes, id)
            })
        {
            self.set_recipe_used(Some(recipe.recipe_id.clone()));
            return Some(recipe.pattern.clone());
        }
        let (recipe, id) = vanilla?;
        self.set_recipe_used(Some((*id).to_string()));
        Some(recipe.pattern.to_string())
    }

    fn dynamic_recipes(&self) -> Vec<DynamicRecipe> {
        self.recipe_provider
            .as_ref()
            .map_or_else(Vec::new, |provider| provider.get_dynamic_recipes())
    }

    fn can_move_into_input_slots(&self, stack: &ItemStack) -> bool {
        let provider = self.recipe_provider.as_deref();
        (is_smithing_template_item(stack, provider) && self.input_inventory.get_stack(0).is_empty())
            || (is_smithing_base_item(stack, provider)
                && self.input_inventory.get_stack(1).is_empty())
            || (is_smithing_addition_item(stack, provider)
                && self.input_inventory.get_stack(2).is_empty())
    }

    fn set_recipe_used(&self, recipe_id: Option<String>) {
        *self
            .recipe_used
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = recipe_id;
    }

    pub fn update_output(&self) {
        self.set_recipe_used(None);
        let template_stack = self.input_inventory.get_stack(0);
        let base_stack = self.input_inventory.get_stack(1);
        let addition_stack = self.input_inventory.get_stack(2);

        let all_inputs_present =
            !template_stack.is_empty() && !base_stack.is_empty() && !addition_stack.is_empty();
        if base_stack.is_empty() {
            self.output_inventory.set_stack(0, ItemStack::EMPTY.clone());
            self.has_recipe_error.store(0, Ordering::Relaxed);
            return;
        }

        // The stacks' own recipes win over those a custom item only fits as a stand-in.
        let find = |substitutes: &[RecipeSubstitutes; 3]| {
            let result = self.find_transform_result(
                &template_stack,
                &base_stack,
                &addition_stack,
                substitutes,
            );
            let pattern = if result.is_none() {
                self.find_trim_pattern(&template_stack, &base_stack, &addition_stack, substitutes)
            } else {
                None
            };
            (result, pattern)
        };
        let substitutes = [&template_stack, &base_stack, &addition_stack]
            .map(pumpkin_data::custom_item::recipe_substitutes);
        let mut found = find(&substitutes.each_ref().map(RecipeSubstitutes::own));
        if matches!(found, (None, None)) && substitutes.iter().any(|s| !s.items.is_empty()) {
            found = find(&substitutes);
        }
        let (transformed, pattern) = found;

        if let Some(result) = transformed {
            let err = i32::from(result.is_empty());
            self.output_inventory.set_stack(0, result);
            self.has_recipe_error.store(err, Ordering::Relaxed);
            return;
        }

        if let Some(pattern) = pattern
            && let Some(provides) = addition_stack.get_data_component::<ProvidesTrimMaterialImpl>()
        {
            let material = provides.material.as_ref();
            let norm_mat = material.strip_prefix("minecraft:").unwrap_or(material);
            let norm_pat = pattern.strip_prefix("minecraft:").unwrap_or(&pattern);
            if let Some(trim) = base_stack.get_data_component::<TrimImpl>() {
                let curr_mat = match &trim.material {
                    NbtTag::String(s) => s.strip_prefix("minecraft:").unwrap_or(s.as_ref()),
                    _ => "",
                };
                let curr_pat = match &trim.pattern {
                    NbtTag::String(s) => s.strip_prefix("minecraft:").unwrap_or(s.as_ref()),
                    _ => "",
                };
                if curr_mat == norm_mat && curr_pat == norm_pat {
                    self.output_inventory.set_stack(0, ItemStack::EMPTY.clone());
                    self.has_recipe_error.store(1, Ordering::Relaxed);
                    return;
                }
            }

            let mut result = base_stack.copy_with_count(1);
            result.set_data_component(TrimImpl {
                material: NbtTag::String(material.to_string().into()),
                pattern: NbtTag::String(pattern.into()),
            });

            self.output_inventory.set_stack(0, result);
            self.has_recipe_error.store(0, Ordering::Relaxed);
            return;
        }

        self.output_inventory.set_stack(0, ItemStack::EMPTY.clone());
        // Vanilla `SmithingMenu.hasRecipeError`: only once all three slots are filled.
        self.has_recipe_error
            .store(i32::from(all_inputs_present), Ordering::Relaxed);
    }
}

impl ScreenHandler for SmithingTableScreenHandler {
    fn can_take_item_for_pick_all(&self, slot_index: usize) -> bool {
        slot_index != 3
    }

    fn get_behaviour(&self) -> &ScreenHandlerBehaviour {
        &self.behaviour
    }

    fn get_behaviour_mut(&mut self) -> &mut ScreenHandlerBehaviour {
        &mut self.behaviour
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_slot_click(
        &mut self,
        slot_index: i32,
        button: i32,
        action_type: SlotActionType,
        player: &dyn InventoryPlayer,
    ) {
        self.internal_on_slot_click(slot_index, button, action_type, player);
        self.update_output();
    }

    fn quick_move(&mut self, player: &dyn InventoryPlayer, slot_index: i32) -> ItemStack {
        let Some(slot) = self.get_behaviour().slots.get(slot_index as usize).cloned() else {
            return ItemStack::EMPTY.clone();
        };
        if !slot.has_stack() {
            return ItemStack::EMPTY.clone();
        }

        let mut stack = slot.get_cloned_stack();
        let clicked = stack.clone();
        match slot_index.cmp(&3) {
            std::cmp::Ordering::Equal => {
                if !self.insert_item(&mut stack, 4, 40, true) {
                    return ItemStack::EMPTY.clone();
                }
                slot.on_quick_move_crafted(stack.clone(), clicked.clone());
            }
            std::cmp::Ordering::Less => {
                if !self.insert_item(&mut stack, 4, 40, false) {
                    return ItemStack::EMPTY.clone();
                }
            }
            std::cmp::Ordering::Greater => {
                if self.can_move_into_input_slots(&stack) && (4..40).contains(&slot_index) {
                    if !self.insert_item(&mut stack, 0, 3, false) {
                        return ItemStack::EMPTY.clone();
                    }
                } else if (4..31).contains(&slot_index) {
                    if !self.insert_item(&mut stack, 31, 40, false) {
                        return ItemStack::EMPTY.clone();
                    }
                } else if (31..40).contains(&slot_index)
                    && !self.insert_item(&mut stack, 4, 31, false)
                {
                    return ItemStack::EMPTY.clone();
                }
            }
        }

        slot.set_stack(if stack.is_empty() {
            ItemStack::EMPTY.clone()
        } else {
            stack.clone()
        });
        slot.mark_dirty();
        self.update_output();

        if stack.item_count == clicked.item_count {
            return ItemStack::EMPTY.clone();
        }

        slot.on_take_item(player, &stack);
        self.update_output();

        clicked
    }

    fn on_closed(&mut self, player: &dyn InventoryPlayer) {
        self.default_on_closed(player);
        self.drop_inventory(player, self.input_inventory.clone());
    }
}

pub struct SmithingOutputSlot {
    pub inventory: Arc<dyn Inventory>,
    pub input_inventory: Arc<dyn Inventory>,
    pub index: usize,
    pub id: AtomicU8,
    /// Shared with the screen handler: the recipe behind the current result.
    pub recipe_used: Arc<std::sync::Mutex<Option<String>>>,
}

impl SmithingOutputSlot {
    pub fn new(
        inventory: Arc<dyn Inventory>,
        input_inventory: Arc<dyn Inventory>,
        index: usize,
    ) -> Self {
        Self {
            inventory,
            input_inventory,
            index,
            id: AtomicU8::new(0),
            recipe_used: Arc::new(std::sync::Mutex::new(None)),
        }
    }
}

impl Slot for SmithingOutputSlot {
    fn get_inventory(&self) -> Arc<dyn Inventory> {
        self.inventory.clone()
    }

    fn get_index(&self) -> usize {
        self.index
    }

    fn set_id(&self, id: usize) {
        self.id.store(id as u8, Ordering::Relaxed);
    }

    fn on_take_item(&self, player: &dyn InventoryPlayer, stack: &ItemStack) {
        player.increment_stat(
            StatisticCategory::Crafted,
            stack.item.id as i32,
            stack.item_count as i32,
        );
        player.on_recipe_crafted(stack);
        // Vanilla `ResultContainer.awardUsedRecipes`.
        let recipe_used = self
            .recipe_used
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(recipe_id) = recipe_used {
            // Vanilla `getRelevantItems`: template, base and addition.
            let relevant: Vec<_> = (0..3)
                .map(|slot| self.input_inventory.get_stack(slot))
                .collect();
            player.trigger_recipe_crafted(&recipe_id, &relevant);
            player.award_recipes(&[&recipe_id]);
        }
        self.input_inventory.remove_stack_specific(0, 1);
        self.input_inventory.remove_stack_specific(1, 1);
        self.input_inventory.remove_stack_specific(2, 1);
        player.sync_container_world_event(WorldEvent::SoundSmithingTableUsed);
        self.mark_dirty();
    }

    fn can_insert(&self, _stack: &ItemStack) -> bool {
        false
    }

    fn get_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn get_cloned_stack(&self) -> ItemStack {
        self.inventory.get_stack(self.index)
    }

    fn has_stack(&self) -> bool {
        !self.inventory.get_stack(self.index).is_empty()
    }

    fn set_stack(&self, stack: ItemStack) {
        self.inventory.set_stack(self.index, stack);
    }

    fn set_stack_prev(&self, _stack: ItemStack, _previous_stack: ItemStack) {}

    fn mark_dirty(&self) {
        self.inventory.mark_dirty();
    }
}
