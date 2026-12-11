//! Custom (plugin) item ids.
//!
//! Clients only know vanilla items, so a plugin item is a vanilla item stack with components
//! (`item_model`, `custom_data`, a name ...). Registering it under an id lets commands
//! (`/give`, `/clear`, item arguments) and pick block refer to it by that id.

use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;

use crate::item::Item;
use crate::item_stack::ItemStack;
use crate::recipes::RecipeIngredientTypes;

static ITEMS: RwLock<BTreeMap<String, ItemStack>> = RwLock::new(BTreeMap::new());

/// Registers (or replaces) the item `id` (`namespace:path`, not `minecraft`).
pub fn register(id: &str, stack: ItemStack) -> Result<(), String> {
    let valid = id.split_once(':').is_some_and(|(namespace, path)| {
        !namespace.is_empty() && namespace != "minecraft" && !path.is_empty()
    });
    if !valid {
        return Err(format!("invalid custom item id `{id}`"));
    }
    if stack.is_empty() {
        return Err(format!("custom item `{id}` is empty"));
    }
    let mut template = stack;
    template.item_count = 1;
    crate::bedrock_item::set_template(id, Some(&template));
    if let Some(rule) = RULES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_mut(id)
    {
        rule.template = template.clone();
    }
    ITEMS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.to_string(), template);
    Ok(())
}

/// Removes the item `id`. Returns whether it existed.
pub fn unregister(id: &str) -> bool {
    crate::bedrock_item::set_template(id, None);
    RULES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(id);
    ITEMS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(id)
        .is_some()
}

/// A copy (count 1) of the item `id`.
#[must_use]
pub fn get(id: &str) -> Option<ItemStack> {
    ITEMS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(id)
        .cloned()
}

/// Every registered id, sorted.
#[must_use]
pub fn ids() -> Vec<String> {
    ITEMS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .keys()
        .cloned()
        .collect()
}

// --- recipe rules ---

/// What one custom item leaves behind when a recipe uses it up.
#[derive(Clone)]
pub enum CraftingRemainder {
    /// This stack.
    Item(ItemStack),
    /// The item itself with this much more damage, or nothing once that breaks it.
    Damaged(i32),
    /// Nothing, even when the vanilla item it is made of leaves something.
    Nothing,
}

/// How recipes treat the stacks of one custom item.
struct RecipeRule {
    template: ItemStack,
    remainder: Option<CraftingRemainder>,
    substitutes: RecipeSubstitutes,
}

/// What a stack counts as in recipes besides, or instead of, its own item.
#[derive(Clone, Default)]
pub struct RecipeSubstitutes {
    /// The vanilla items it also counts as.
    pub items: Vec<&'static Item>,
    /// It does not count as its own item: only as `items`, and where a recipe names the custom
    /// item itself.
    pub only: bool,
}

impl RecipeSubstitutes {
    /// The same without the items, for the pass that tries a stack's own recipes first.
    #[must_use]
    pub const fn own(&self) -> Self {
        Self {
            items: Vec::new(),
            only: self.only,
        }
    }

    /// Whether `matches` takes the stack's own item or one it stands in for.
    pub fn any(&self, item: &Item, matches: impl Fn(&Item) -> bool) -> bool {
        (!self.only && matches(item)) || self.items.iter().any(|item| matches(item))
    }
}

static RULES: RwLock<BTreeMap<String, RecipeRule>> = RwLock::new(BTreeMap::new());
/// Set once any rule exists, so servers without rules never take the lock.
static ANY_RULE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn edit_rule(id: &str, change: impl FnOnce(&mut RecipeRule)) -> Result<(), String> {
    let template = get(id).ok_or_else(|| format!("unknown custom item `{id}`"))?;
    if template.patch.is_empty() {
        return Err(format!(
            "custom item `{id}` has no components to tell it from its vanilla item"
        ));
    }
    let mut rules = RULES.write().unwrap_or_else(PoisonError::into_inner);
    let rule = rules.entry(id.to_string()).or_insert_with(|| RecipeRule {
        template,
        remainder: None,
        substitutes: RecipeSubstitutes::default(),
    });
    change(rule);
    if rule.remainder.is_none() && rule.substitutes.items.is_empty() && !rule.substitutes.only {
        rules.remove(id);
    }
    ANY_RULE.store(!rules.is_empty(), std::sync::atomic::Ordering::Release);
    Ok(())
}

/// Sets what the custom item `id` leaves when a recipe uses it up; `None` goes back to what
/// its vanilla item leaves.
pub fn set_crafting_remainder(
    id: &str,
    remainder: Option<CraftingRemainder>,
) -> Result<(), String> {
    edit_rule(id, |rule| rule.remainder = remainder)
}

/// Makes the custom item `id` count as each of `items` in recipes (an empty list: none), and
/// with `only` no longer as its own vanilla item.
pub fn set_recipe_substitutes(id: &str, items: &[String], only: bool) -> Result<(), String> {
    let items = items
        .iter()
        .map(|item| {
            Item::from_registry_key(item.strip_prefix("minecraft:").unwrap_or(item))
                .ok_or_else(|| format!("unknown item `{item}`"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    edit_rule(id, |rule| {
        rule.substitutes = RecipeSubstitutes { items, only };
    })
}

/// Whether `actual` holds everything in `expected` (vanilla `NbtUtils.compareNbt`, lists whole).
fn holds(actual: &NbtCompound, expected: &NbtCompound) -> bool {
    expected
        .child_tags
        .iter()
        .all(|(key, value)| match (actual.child_tags.get(key), value) {
            (Some(NbtTag::Compound(actual)), NbtTag::Compound(expected)) => holds(actual, expected),
            (actual, expected) => actual == Some(expected),
        })
}

/// Whether `stack` is the custom item made from `template`: the same item holding all of the
/// template's custom data, or, for a template without any, all of its components.
#[must_use]
pub fn is_made_from(stack: &ItemStack, template: &ItemStack) -> bool {
    use crate::data_component_impl::CustomDataImpl;
    if stack.is_empty() || stack.item.id != template.item.id || template.patch.is_empty() {
        return false;
    }
    if let Some(expected) = template.get_data_component::<CustomDataImpl>()
        && !expected.data.is_empty()
    {
        return stack
            .get_data_component::<CustomDataImpl>()
            .is_some_and(|actual| holds(&actual.data, &expected.data));
    }
    template.patch.iter().all(|(id, expected)| {
        stack
            .patch
            .iter()
            .any(|(other, actual)| match (expected, actual) {
                (Some(expected), Some(actual)) => id == other && expected.equal(actual.as_ref()),
                (None, None) => id == other,
                _ => false,
            })
    })
}

fn with_rule<T>(stack: &ItemStack, read: impl Fn(&RecipeRule) -> Option<T>) -> Option<T> {
    if !ANY_RULE.load(std::sync::atomic::Ordering::Acquire) || stack.patch.is_empty() {
        return None;
    }
    RULES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .values()
        .filter(|rule| is_made_from(stack, &rule.template))
        .find_map(read)
}

/// The remainder rule of the custom item `stack` is, if it has one.
#[must_use]
pub fn crafting_remainder(stack: &ItemStack) -> Option<CraftingRemainder> {
    with_rule(stack, |rule| rule.remainder.clone())
}

/// What `stack` counts as in recipes.
#[must_use]
pub fn recipe_substitutes(stack: &ItemStack) -> RecipeSubstitutes {
    with_rule(stack, |rule| {
        (rule.substitutes.only || !rule.substitutes.items.is_empty())
            .then(|| rule.substitutes.clone())
    })
    .unwrap_or_default()
}

impl RecipeIngredientTypes {
    /// Whether the ingredient takes `stack`, as its own item or as one it stands in for.
    #[must_use]
    pub fn match_stack(&self, stack: &ItemStack) -> bool {
        self.match_item_or(stack.item, &recipe_substitutes(stack))
    }

    /// Like [`Self::match_stack`], with the stack's [`recipe_substitutes`] already looked up.
    #[must_use]
    pub fn match_item_or(&self, item: &Item, substitutes: &RecipeSubstitutes) -> bool {
        substitutes.any(item, |item| self.match_item(item))
    }
}

// --- client views ---

/// What clients see for stacks whose `custom_data` holds `value` at `key` (a structured,
/// per-component rewrite applied natively to every outgoing Java item, without a plugin call).
static CLIENT_VIEWS: RwLock<BTreeMap<(String, String), ItemStack>> = RwLock::new(BTreeMap::new());
static CLIENT_VIEW_KEYS: RwLock<Vec<String>> = RwLock::new(Vec::new());
static ANY_CLIENT_VIEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn refresh_view_keys(views: &BTreeMap<(String, String), ItemStack>) {
    let mut keys: Vec<String> = views.keys().map(|(key, _)| key.clone()).collect();
    keys.dedup();
    ANY_CLIENT_VIEW.store(!keys.is_empty(), std::sync::atomic::Ordering::Release);
    *CLIENT_VIEW_KEYS
        .write()
        .unwrap_or_else(PoisonError::into_inner) = keys;
}

/// Shows clients `view` (its item and components, with the real stack's count and custom
/// data) for every stack whose `custom_data` has the string `value` at `key`.
pub fn set_client_view(key: &str, value: &str, view: ItemStack) {
    let mut views = CLIENT_VIEWS.write().unwrap_or_else(PoisonError::into_inner);
    views.insert((key.to_string(), value.to_string()), view);
    refresh_view_keys(&views);
}

/// Removes a client view. Returns whether it existed.
pub fn remove_client_view(key: &str, value: &str) -> bool {
    let mut views = CLIENT_VIEWS.write().unwrap_or_else(PoisonError::into_inner);
    let removed = views
        .remove(&(key.to_string(), value.to_string()))
        .is_some();
    refresh_view_keys(&views);
    removed
}

/// The stack clients see for `stack` under the registered views, if one matches.
#[must_use]
pub fn client_view(stack: &ItemStack) -> Option<ItemStack> {
    use crate::data_component_impl::CustomDataImpl;
    if !ANY_CLIENT_VIEW.load(std::sync::atomic::Ordering::Acquire) || stack.is_empty() {
        return None;
    }
    let custom = stack.get_data_component::<CustomDataImpl>()?;
    let keys = CLIENT_VIEW_KEYS
        .read()
        .unwrap_or_else(PoisonError::into_inner);
    let views = CLIENT_VIEWS.read().unwrap_or_else(PoisonError::into_inner);
    for key in keys.iter() {
        let Some(value) = custom.data.get_string(key) else {
            continue;
        };
        if let Some(view) = views.get(&(key.clone(), value.to_string())) {
            let mut shown = view.clone();
            shown.item_count = stack.item_count;
            shown.set_data_component(custom.clone());
            return Some(shown);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::Item;

    #[test]
    fn registers_and_copies_items() {
        let mut stack = ItemStack::new(5, &Item::PAPER);
        stack.item_count = 5;
        assert!(register("minecraft:paper2", stack.clone()).is_err());
        register("pumpkin_test:ruby", stack).unwrap();
        let copy = get("pumpkin_test:ruby").unwrap();
        assert_eq!(copy.item_count, 1);
        assert_eq!(copy.item.id, Item::PAPER.id);
        assert!(ids().contains(&"pumpkin_test:ruby".to_string()));
        assert!(unregister("pumpkin_test:ruby"));
        assert!(get("pumpkin_test:ruby").is_none());
    }

    #[test]
    fn recipe_rules_follow_the_custom_item() {
        use crate::data_component_impl::CustomDataImpl;
        let mut data = NbtCompound::new();
        data.put_string("pumpkin_test:rule", "plank".to_string());
        let mut plank = ItemStack::new(1, &Item::PAPER);
        plank.set_data_component(CustomDataImpl::new(data.clone()));
        let oak = RecipeIngredientTypes::Simple("minecraft:oak_planks");

        assert!(set_crafting_remainder("pumpkin_test:plank", None).is_err());
        register("pumpkin_test:plank", plank).unwrap();
        // A real stack may hold more custom data than the registered one.
        data.put_int("pumpkin_test:uses", 3);
        let mut stack = ItemStack::new(8, &Item::PAPER);
        stack.set_data_component(CustomDataImpl::new(data));
        assert!(!oak.match_stack(&stack));

        assert!(
            set_recipe_substitutes("pumpkin_test:plank", &["nope".to_string()], false).is_err()
        );
        let planks = ["minecraft:oak_planks".to_string()];
        let paper = RecipeIngredientTypes::Simple("minecraft:paper");
        set_recipe_substitutes("pumpkin_test:plank", &planks, true).unwrap();
        assert!(oak.match_stack(&stack));
        assert!(!paper.match_stack(&stack));
        set_recipe_substitutes("pumpkin_test:plank", &planks, false).unwrap();
        assert!(oak.match_stack(&stack));
        assert!(paper.match_stack(&stack));
        assert!(!oak.match_stack(&ItemStack::new(1, &Item::PAPER)));

        assert!(stack.crafting_remainder().is_none());
        set_crafting_remainder(
            "pumpkin_test:plank",
            Some(CraftingRemainder::Item(ItemStack::new(1, &Item::BOWL))),
        )
        .unwrap();
        assert_eq!(stack.crafting_remainder().unwrap().item.id, Item::BOWL.id);

        assert!(unregister("pumpkin_test:plank"));
        assert!(!oak.match_stack(&stack));
        assert!(stack.crafting_remainder().is_none());
    }

    #[test]
    fn damaged_remainder_breaks() {
        use crate::data_component_impl::CustomDataImpl;
        let mut data = NbtCompound::new();
        data.put_string("pumpkin_test:rule", "saw".to_string());
        let mut saw = ItemStack::new(1, &Item::IRON_AXE);
        saw.set_data_component(CustomDataImpl::new(data));
        register("pumpkin_test:saw", saw.clone()).unwrap();
        set_crafting_remainder("pumpkin_test:saw", Some(CraftingRemainder::Damaged(1))).unwrap();
        assert_eq!(saw.crafting_remainder().unwrap().get_damage(), 1);
        saw.set_damage(saw.get_max_damage().unwrap() - 1);
        assert!(saw.crafting_remainder().is_none());
        unregister("pumpkin_test:saw");
    }

    #[test]
    fn client_views_match_custom_data() {
        use crate::data_component_impl::CustomDataImpl;
        use pumpkin_nbt::compound::NbtCompound;
        let mut data = NbtCompound::new();
        data.put_string("pumpkin_test:id", "ruby".to_string());
        let mut real = ItemStack::new(7, &Item::PAPER);
        real.set_data_component(CustomDataImpl::new(data));
        assert!(client_view(&real).is_none());

        set_client_view("pumpkin_test:id", "ruby", ItemStack::new(1, &Item::EMERALD));
        let shown = client_view(&real).unwrap();
        assert_eq!(shown.item.id, Item::EMERALD.id);
        assert_eq!(shown.item_count, 7);
        assert!(shown.get_data_component::<CustomDataImpl>().is_some());
        assert!(client_view(&ItemStack::new(1, &Item::PAPER)).is_none());
        assert!(remove_client_view("pumpkin_test:id", "ruby"));
        assert!(client_view(&real).is_none());
    }

    #[test]
    fn repairable_keeps_and_matches_custom_items() {
        use crate::data_component_impl::{DataComponentImpl, RepairableImpl};
        let id = "pumpkin_test:repair_ruby";
        let mut items = NbtCompound::new();
        items.put_string("items", id.to_string());
        let repairable = RepairableImpl::read_data(&NbtTag::Compound(items)).unwrap();

        let mut ruby = ItemStack::new(1, &Item::PAPER);
        ruby.set_custom_name("Ruby".to_string());
        assert!(
            !repairable.is_valid_repair_item(&ruby),
            "not registered yet"
        );
        register(id, ruby.clone()).unwrap();
        assert!(repairable.is_valid_repair_item(&ruby));
        assert!(!repairable.is_valid_repair_item(&ItemStack::new(1, &Item::PAPER)));
        unregister(id);

        let mixed = NbtTag::List(vec![
            NbtTag::String("minecraft:iron_ingot".into()),
            NbtTag::String(id.into()),
        ]);
        let mixed = RepairableImpl::read_data(&mixed).unwrap();
        assert!(mixed.is_valid_repair_item(&ItemStack::new(1, &Item::IRON_INGOT)));
        let again = RepairableImpl::read_data(&mixed.write_data()).unwrap();
        assert_eq!(mixed.custom_items, again.custom_items);
        assert!(again.is_valid_repair_item(&ItemStack::new(1, &Item::IRON_INGOT)));

        let unknown = NbtTag::String("minecraft:no_such_item".into());
        assert!(RepairableImpl::read_data(&unknown).is_none());
    }
}
