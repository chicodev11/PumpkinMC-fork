use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::recipes::RecipeCategoryTypes;
use pumpkin_protocol::codec::recipe::{
    DynamicRecipe, OwnedBrewingRecipe, OwnedCookingRecipe, OwnedCookingRecipeType,
    OwnedCraftingRecipe, OwnedRecipeIngredient, OwnedRecipeResult, OwnedSmithingTransformRecipe,
    OwnedSmithingTrimRecipe, OwnedSpecialCraftingRecipe, OwnedStonecutterRecipe, RecipeStack,
    ShapelessKind,
};
use serde_json::Value;

use super::dynamic_registry_loader::json_to_nbt_tag;

pub fn parse_recipe(namespace: &str, name: &str, json_str: &str) -> Option<DynamicRecipe> {
    let value: Value = serde_json::from_str(json_str).ok()?;
    let recipe_id = format!("{namespace}:{name}");
    let raw_type = value.get("type")?.as_str()?;
    let recipe_type = raw_type.strip_prefix("minecraft:").unwrap_or(raw_type);

    match recipe_type {
        "crafting_shaped" => parse_shaped(recipe_id, &value).map(DynamicRecipe::Crafting),
        "crafting_shapeless" => parse_shapeless(recipe_id, &value).map(DynamicRecipe::Crafting),
        "crafting_transmute" => parse_transmute(recipe_id, &value).map(DynamicRecipe::Crafting),
        "crafting_dye" => parse_dye(recipe_id, &value).map(DynamicRecipe::Crafting),
        "crafting_decorated_pot" => {
            parse_decorated_pot(recipe_id, &value).map(DynamicRecipe::Crafting)
        }
        "crafting_imbue" => parse_imbue(recipe_id, &value).map(DynamicRecipe::Crafting),
        "stonecutting" => parse_stonecutting(recipe_id, &value).map(DynamicRecipe::Stonecutting),
        "smithing_transform" => {
            parse_smithing_transform(recipe_id, &value).map(DynamicRecipe::SmithingTransform)
        }
        "smithing_trim" => parse_smithing_trim(recipe_id, &value).map(DynamicRecipe::SmithingTrim),
        s if s.starts_with("crafting_special_") => {
            let category = parse_category(value.get("category"));
            Some(DynamicRecipe::SpecialCrafting(OwnedSpecialCraftingRecipe {
                recipe_id,
                category,
            }))
        }
        "smelting" => parse_cooking(recipe_id, &value)
            .map(|c| DynamicRecipe::Cooking(OwnedCookingRecipeType::Smelting(c))),
        "blasting" => parse_cooking(recipe_id, &value)
            .map(|c| DynamicRecipe::Cooking(OwnedCookingRecipeType::Blasting(c))),
        "smoking" => parse_cooking(recipe_id, &value)
            .map(|c| DynamicRecipe::Cooking(OwnedCookingRecipeType::Smoking(c))),
        "campfire_cooking" => parse_cooking(recipe_id, &value)
            .map(|c| DynamicRecipe::Cooking(OwnedCookingRecipeType::CampfireCooking(c))),
        "brewing" => parse_brewing(recipe_id, &value).map(DynamicRecipe::Brewing),
        _ => None,
    }
}

fn normalize_id(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}

fn parse_ingredient(value: &Value) -> Option<OwnedRecipeIngredient> {
    match value {
        // Vanilla `HolderSetCodec`: `#` starts a tag id.
        Value::String(s) => Some(s.strip_prefix('#').map_or_else(
            || OwnedRecipeIngredient::Simple(normalize_id(s)),
            |tag| OwnedRecipeIngredient::Tagged(normalize_id(tag)),
        )),
        Value::Object(map) => map
            .get("tag")
            .and_then(Value::as_str)
            .map(|tag| OwnedRecipeIngredient::Tagged(normalize_id(tag)))
            .or_else(|| {
                map.get("item")
                    .and_then(Value::as_str)
                    .map(|item| OwnedRecipeIngredient::Simple(normalize_id(item)))
            }),
        Value::Array(arr) => {
            let mut ids = Vec::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    ids.push(normalize_id(s));
                } else if let Some(obj_item) = item.get("item").and_then(Value::as_str) {
                    ids.push(normalize_id(obj_item));
                }
            }
            if ids.is_empty() {
                None
            } else {
                Some(OwnedRecipeIngredient::OneOf(ids))
            }
        }
        _ => None,
    }
}

fn parse_result(value: &Value) -> Option<OwnedRecipeResult> {
    match value {
        Value::String(s) => Some(OwnedRecipeResult {
            item_id: normalize_id(s),
            count: 1,
            stack: None,
        }),
        Value::Object(map) => {
            let id = map
                .get("id")
                .or_else(|| map.get("item"))
                .and_then(Value::as_str)?;
            // Vanilla `ItemStackTemplate.CODEC`: 1 to 99 items.
            let count = map.get("count").and_then(Value::as_u64).unwrap_or(1);
            let count = u8::try_from(count)
                .ok()
                .filter(|count| (1..=99).contains(count))?;
            let stack = if map.contains_key("components") {
                let stack = ItemStack::read_item_stack_template(&json_to_nbt_tag(value))?;
                Some(RecipeStack(stack))
            } else {
                None
            };
            Some(OwnedRecipeResult {
                item_id: normalize_id(id),
                count,
                stack,
            })
        }
        _ => None,
    }
}

fn parse_category(value: Option<&Value>) -> RecipeCategoryTypes {
    let Some(val) = value.and_then(Value::as_str) else {
        return RecipeCategoryTypes::Misc;
    };
    match val.to_ascii_lowercase().as_str() {
        "equipment" => RecipeCategoryTypes::Equipment,
        "building" => RecipeCategoryTypes::Building,
        "redstone" | "restone" => RecipeCategoryTypes::Restone,
        "food" => RecipeCategoryTypes::Food,
        "blocks" => RecipeCategoryTypes::Blocks,
        _ => RecipeCategoryTypes::Misc,
    }
}

/// Vanilla `ShapedRecipePattern.MAX_SIZE`.
const MAX_SIZE: usize = 3;

/// Vanilla `ShapedRecipePattern.shrink`. Returns `None` for patterns vanilla rejects: more than
/// three rows or columns, rows of different widths, or no ingredients.
#[must_use]
pub fn shrink(pattern: &[&str]) -> Option<Vec<String>> {
    if pattern.len() > MAX_SIZE {
        return None;
    }
    let rows: Vec<Vec<char>> = pattern.iter().map(|row| row.chars().collect()).collect();
    let width = rows.first()?.len();
    if width > MAX_SIZE || rows.iter().any(|row| row.len() != width) {
        return None;
    }

    let is_filled = |c: &char| *c != ' ';
    let top = rows.iter().position(|row| row.iter().any(is_filled))?;
    let bottom = rows.iter().rposition(|row| row.iter().any(is_filled))?;
    let left = rows
        .iter()
        .filter_map(|row| row.iter().position(is_filled))
        .min()?;
    let right = rows
        .iter()
        .filter_map(|row| row.iter().rposition(is_filled))
        .max()?;
    Some(
        rows[top..=bottom]
            .iter()
            .map(|row| row[left..=right].iter().collect())
            .collect(),
    )
}

/// Vanilla `Recipe.CommonInfo`.
fn show_notification(value: &Value) -> bool {
    value
        .get("show_notification")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

fn parse_shaped(recipe_id: String, value: &Value) -> Option<OwnedCraftingRecipe> {
    let pattern = value
        .get("pattern")?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<Vec<_>>>()?;
    let pattern = shrink(&pattern)?;

    let key_map = value.get("key")?.as_object()?;
    let mut key = Vec::new();
    for (k, v) in key_map {
        // Vanilla `ShapedRecipePattern.Data.SYMBOL_CODEC`: one character that is no space.
        let mut chars = k.chars();
        let ch = chars.next().filter(|ch| *ch != ' ')?;
        if chars.next().is_some() {
            return None;
        }
        key.push((ch, parse_ingredient(v)?));
    }
    // Every symbol needs an ingredient and every ingredient has to be used.
    let used = |symbol: char| pattern.iter().any(|row| row.contains(symbol));
    let known = |symbol: char| symbol == ' ' || key.iter().any(|(k, _)| *k == symbol);
    if !key.iter().all(|(symbol, _)| used(*symbol))
        || !pattern.iter().all(|row| row.chars().all(known))
    {
        return None;
    }

    let result = parse_result(value.get("result")?)?;
    let category = parse_category(value.get("category"));
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    Some(OwnedCraftingRecipe::Shaped {
        recipe_id: Some(recipe_id),
        category,
        group,
        show_notification: show_notification(value),
        key,
        pattern,
        result,
        imbue: false,
    })
}

fn parse_shapeless(recipe_id: String, value: &Value) -> Option<OwnedCraftingRecipe> {
    let ingredients_arr = value.get("ingredients")?.as_array()?;
    // Vanilla `ShapelessRecipe.MAP_CODEC`: 1 to 9 ingredients.
    if !(1..=9).contains(&ingredients_arr.len()) {
        return None;
    }
    let mut ingredients = Vec::new();
    for ing_val in ingredients_arr {
        ingredients.push(parse_ingredient(ing_val)?);
    }

    let result = parse_result(value.get("result")?)?;
    let category = parse_category(value.get("category"));
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    Some(OwnedCraftingRecipe::Shapeless {
        recipe_id: Some(recipe_id),
        category,
        group,
        show_notification: show_notification(value),
        ingredients,
        result,
        kind: ShapelessKind::Plain,
    })
}

/// Vanilla `AbstractCookingRecipe.cookingMapCodec`: `cookingtime` is required.
fn parse_cooking(recipe_id: String, value: &Value) -> Option<OwnedCookingRecipe> {
    let ingredient = parse_ingredient(value.get("ingredient")?)?;
    let result = parse_result(value.get("result")?)?;
    let category = parse_category(value.get("category"));
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let cooking_time = value.get("cookingtime")?.as_i64()? as i32;
    let experience = value
        .get("experience")
        .and_then(Value::as_f64)
        .map_or(0.0, |e| e as f32);

    Some(OwnedCookingRecipe {
        recipe_id,
        category,
        group,
        show_notification: show_notification(value),
        ingredient,
        cooking_time,
        experience,
        result,
    })
}

/// Vanilla `PotionIngredient.MAP_CODEC`.
fn parse_potion_ingredient(value: &Value) -> Option<(OwnedRecipeIngredient, Option<Vec<String>>)> {
    let potions = match value.get("potion_contents") {
        None => None,
        Some(predicate) => Some(match predicate.get("potions")? {
            Value::String(id) => match id.strip_prefix('#') {
                Some(tag) => pumpkin_data::tag::get_tag_values(
                    pumpkin_data::tag::RegistryKey::Potion,
                    &normalize_id(tag),
                )?
                .iter()
                .map(|id| normalize_id(id))
                .collect(),
                None => vec![normalize_id(id)],
            },
            Value::Array(ids) => ids
                .iter()
                .map(|id| id.as_str().map(normalize_id))
                .collect::<Option<Vec<_>>>()?,
            _ => return None,
        }),
    };
    Some((parse_ingredient(value.get("item")?)?, potions))
}

fn parse_brewing(recipe_id: String, value: &Value) -> Option<OwnedBrewingRecipe> {
    let (input, input_potions) = parse_potion_ingredient(value.get("input")?)?;
    let (reagent, reagent_potions) = parse_potion_ingredient(value.get("reagent")?)?;
    Some(OwnedBrewingRecipe {
        recipe_id,
        input,
        input_potions,
        reagent,
        reagent_potions,
        output: parse_result(value.get("output")?)?,
    })
}

/// Vanilla `TransmuteRecipe.MATERIAL_COUNT_BOUNDS`: a number or `min`/`max`, within 1 to 8.
fn material_count(value: &Value) -> Option<(u8, u8)> {
    let bound = |value: Option<&Value>, default: u8| {
        value.map_or(Some(default), |value| {
            u8::try_from(value.as_i64()?)
                .ok()
                .filter(|count| (1..=8).contains(count))
        })
    };
    let (min, max) = if value.is_number() {
        (bound(Some(value), 1)?, bound(Some(value), 8)?)
    } else {
        let range = value.as_object()?;
        (bound(range.get("min"), 1)?, bound(range.get("max"), 8)?)
    };
    (min <= max).then_some((min, max))
}

/// Vanilla `TransmuteResult.CODEC`: without an `id` the result keeps the input's item, which an
/// empty `item_id` stands for.
fn parse_transmute_result(value: &Value) -> Option<OwnedRecipeResult> {
    let Value::Object(map) = value else {
        return parse_result(value);
    };
    if map.contains_key("id") || map.contains_key("item") {
        return parse_result(value);
    }
    // The components need an item to be read with.
    let mut with_item = map.clone();
    with_item.insert("id".to_string(), Value::from("minecraft:stone"));
    let result = parse_result(&Value::Object(with_item))?;
    Some(OwnedRecipeResult {
        item_id: String::new(),
        ..result
    })
}

fn parse_transmute(recipe_id: String, value: &Value) -> Option<OwnedCraftingRecipe> {
    let category = parse_category(value.get("category"));
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let input = parse_ingredient(value.get("input")?)?;
    let material = parse_ingredient(value.get("material")?)?;
    let (min_materials, max_materials) = value
        .get("material_count")
        .map_or(Some((1, 1)), material_count)?;
    let result = parse_transmute_result(value.get("result")?)?;
    let mut ingredients = vec![input];
    ingredients.extend(std::iter::repeat_n(material, usize::from(max_materials)));
    Some(OwnedCraftingRecipe::Shapeless {
        recipe_id: Some(recipe_id),
        category,
        group,
        show_notification: show_notification(value),
        ingredients,
        result,
        kind: ShapelessKind::Transmute {
            min_materials,
            max_materials,
            add_material_count_to_result: value
                .get("add_material_count_to_result")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
    })
}

fn parse_dye(recipe_id: String, value: &Value) -> Option<OwnedCraftingRecipe> {
    let category = parse_category(value.get("category"));
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let target = parse_ingredient(value.get("target")?)?;
    let dye = parse_ingredient(value.get("dye")?)?;
    let result = parse_result(value.get("result")?)?;
    Some(OwnedCraftingRecipe::Shapeless {
        recipe_id: Some(recipe_id),
        category,
        group,
        show_notification: show_notification(value),
        ingredients: vec![target, dye],
        result,
        kind: ShapelessKind::Dye,
    })
}

fn parse_decorated_pot(recipe_id: String, value: &Value) -> Option<OwnedCraftingRecipe> {
    let category = parse_category(value.get("category"));
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let back = parse_ingredient(value.get("back")?)?;
    let left = parse_ingredient(value.get("left")?)?;
    let right = parse_ingredient(value.get("right")?)?;
    let front = parse_ingredient(value.get("front")?)?;
    let result = parse_result(value.get("result")?)?;
    Some(OwnedCraftingRecipe::Shaped {
        recipe_id: Some(recipe_id),
        category,
        group,
        show_notification: show_notification(value),
        key: vec![('B', back), ('L', left), ('R', right), ('F', front)],
        pattern: vec![" B ".to_string(), "L R".to_string(), " F ".to_string()],
        result,
        imbue: false,
    })
}

fn parse_imbue(recipe_id: String, value: &Value) -> Option<OwnedCraftingRecipe> {
    let category = parse_category(value.get("category"));
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let material = parse_ingredient(value.get("material")?)?;
    let source = parse_ingredient(value.get("source")?)?;
    let result = parse_result(value.get("result")?)?;
    Some(OwnedCraftingRecipe::Shaped {
        recipe_id: Some(recipe_id),
        category,
        group,
        show_notification: show_notification(value),
        key: vec![('#', material), ('X', source)],
        pattern: vec!["###".to_string(), "#X#".to_string(), "###".to_string()],
        result,
        imbue: true,
    })
}

fn parse_stonecutting(recipe_id: String, value: &Value) -> Option<OwnedStonecutterRecipe> {
    let group = value
        .get("group")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let ingredient = parse_ingredient(value.get("ingredient")?)?;
    let result = parse_result(value.get("result")?)?;
    Some(OwnedStonecutterRecipe {
        recipe_id,
        group,
        show_notification: show_notification(value),
        ingredient,
        result,
    })
}

fn parse_smithing_transform(
    recipe_id: String,
    value: &Value,
) -> Option<OwnedSmithingTransformRecipe> {
    // Vanilla `optionalFieldOf`: a missing part is fine, one that cannot be read is not.
    let optional = |key: &str| {
        value
            .get(key)
            .map_or(Some(None), |part| parse_ingredient(part).map(Some))
    };
    let template = optional("template")?;
    let base = parse_ingredient(value.get("base")?)?;
    let addition = optional("addition")?;
    let result = parse_result(value.get("result")?)?;
    Some(OwnedSmithingTransformRecipe {
        recipe_id,
        show_notification: show_notification(value),
        template,
        base,
        addition,
        result,
    })
}

fn parse_smithing_trim(recipe_id: String, value: &Value) -> Option<OwnedSmithingTrimRecipe> {
    let template = parse_ingredient(value.get("template")?)?;
    let base = parse_ingredient(value.get("base")?)?;
    let addition = parse_ingredient(value.get("addition")?)?;
    let pattern = value.get("pattern")?.as_str()?.to_string();
    Some(OwnedSmithingTrimRecipe {
        recipe_id,
        show_notification: show_notification(value),
        template,
        base,
        addition,
        pattern: normalize_id(&pattern),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transmute_without_an_item_keeps_the_input() {
        let json = r#"{
            "type": "minecraft:crafting_transmute",
            "input": "minecraft:stone_sword",
            "material": "minecraft:dirt",
            "material_count": {"min": 2},
            "result": {"components": {"minecraft:max_damage": 5}},
            "show_notification": false
        }"#;
        let Some(recipe) = parse_recipe("test", "mark", json) else {
            panic!("the recipe is valid");
        };
        assert!(!recipe.show_notification());
        let DynamicRecipe::Crafting(OwnedCraftingRecipe::Shapeless {
            ingredients,
            result,
            kind,
            ..
        }) = recipe
        else {
            panic!("a transmute recipe is shapeless");
        };
        assert_eq!(ingredients.len(), 9);
        assert_eq!(
            kind,
            ShapelessKind::Transmute {
                min_materials: 2,
                max_materials: 8,
                add_material_count_to_result: false,
            }
        );
        let sword = ItemStack::new(1, &pumpkin_data::item::Item::STONE_SWORD);
        let marked = result.transmute(&sword, 0);
        assert_eq!(marked.item, sword.item);
        assert_eq!(marked.patch.len(), 1);
    }

    #[test]
    fn parse_shaped_recipe() {
        let json = r##"{
            "type": "minecraft:crafting_shaped",
            "group": "sword",
            "pattern": [" X ", " X ", " # "],
            "key": {
                "#": "minecraft:stick",
                "X": "minecraft:diamond"
            },
            "result": {
                "id": "minecraft:diamond_sword",
                "count": 1
            }
        }"##;

        let parsed = parse_recipe("test", "diamond_sword", json);
        assert!(parsed.is_some());
        if let Some(DynamicRecipe::Crafting(OwnedCraftingRecipe::Shaped {
            recipe_id,
            result,
            pattern,
            ..
        })) = parsed
        {
            assert_eq!(recipe_id.as_deref(), Some("test:diamond_sword"));
            assert_eq!(result.item_id, "minecraft:diamond_sword");
            assert_eq!(pattern, ["X", "X", "#"]);
        } else {
            panic!("Expected shaped recipe");
        }
    }

    #[test]
    fn shaped_pattern_is_shrunk_like_vanilla() {
        assert_eq!(
            shrink(&[" # ", " I "]),
            Some(vec!["#".to_string(), "I".to_string()])
        );
        assert_eq!(
            shrink(&["###", "   ", "###"]),
            Some(vec![
                "###".to_string(),
                "   ".to_string(),
                "###".to_string()
            ])
        );
        assert_eq!(shrink(&["   ", "  #"]), Some(vec!["#".to_string()]));
        assert_eq!(shrink(&["##", "#"]), None);
        assert_eq!(shrink(&["   "]), None);
        assert_eq!(shrink(&["  # "]), None);
        assert_eq!(shrink(&["#", "#", "#", "#"]), None);
    }

    #[test]
    fn shaped_symbols_have_to_match_the_key() {
        let shaped = |key: &str| {
            parse_recipe(
                "test",
                "shaped",
                &format!(
                    r#"{{"type": "crafting_shaped", "pattern": ["XY"], "key": {{{key}}},
                    "result": "minecraft:stick"}}"#
                ),
            )
            .is_some()
        };
        assert!(shaped(r#""X": "dirt", "Y": "stone""#));
        assert!(!shaped(r#""X": "dirt""#));
        assert!(!shaped(r#""X": "dirt", "Y": "stone", "Z": "stone""#));
        assert!(!shaped(r#""X": "dirt", "YY": "stone""#));
    }

    #[test]
    fn parse_shapeless_recipe() {
        let json = r#"{
            "type": "minecraft:crafting_shapeless",
            "ingredients": ["minecraft:oak_log"],
            "result": {
                "id": "minecraft:oak_planks",
                "count": 4
            }
        }"#;

        let parsed = parse_recipe("minecraft", "oak_planks_from_oak_log", json);
        assert!(parsed.is_some());
        if let Some(DynamicRecipe::Crafting(OwnedCraftingRecipe::Shapeless {
            recipe_id,
            result,
            ingredients,
            ..
        })) = parsed
        {
            assert_eq!(
                recipe_id.as_deref(),
                Some("minecraft:oak_planks_from_oak_log")
            );
            assert_eq!(result.item_id, "minecraft:oak_planks");
            assert_eq!(result.count, 4);
            assert_eq!(ingredients.len(), 1);
        } else {
            panic!("Expected shapeless recipe");
        }
    }

    #[test]
    fn parse_smelting_recipe() {
        let json = r#"{
            "type": "minecraft:smelting",
            "ingredient": "minecraft:raw_iron",
            "result": {
                "id": "minecraft:iron_ingot"
            },
            "experience": 0.7,
            "cookingtime": 200
        }"#;

        let parsed = parse_recipe("minecraft", "iron_ingot_from_smelting_raw_iron", json);
        assert!(parsed.is_some());
        if let Some(DynamicRecipe::Cooking(OwnedCookingRecipeType::Smelting(cooking))) = parsed {
            assert_eq!(
                cooking.recipe_id,
                "minecraft:iron_ingot_from_smelting_raw_iron"
            );
            assert_eq!(cooking.result.item_id, "minecraft:iron_ingot");
            assert_eq!(cooking.cooking_time, 200);
        } else {
            panic!("Expected smelting recipe");
        }
    }

    #[test]
    fn parse_brewing_recipe() {
        let json = r#"{
            "type": "minecraft:brewing",
            "input": {
                "item": "minecraft:potion",
                "potion_contents": {
                    "potions": "minecraft:water"
                }
            },
            "output": {
                "components": {
                    "minecraft:potion_contents": {
                        "potion": "minecraft:awkward"
                    }
                },
                "id": "minecraft:potion"
            },
            "reagent": {
                "item": "minecraft:nether_wart"
            }
        }"#;

        let parsed = parse_recipe("minecraft", "brewing/potion_water_nether_wart", json);
        assert!(parsed.is_some());
        if let Some(DynamicRecipe::Brewing(brewing)) = parsed {
            assert_eq!(
                brewing.recipe_id,
                "minecraft:brewing/potion_water_nether_wart"
            );
            assert!(matches!(
                &brewing.input,
                OwnedRecipeIngredient::Simple(id) if id == "minecraft:potion"
            ));
            assert_eq!(
                brewing.input_potions,
                Some(vec!["minecraft:water".to_string()])
            );
            assert!(matches!(
                &brewing.reagent,
                OwnedRecipeIngredient::Simple(id) if id == "minecraft:nether_wart"
            ));
            let output = brewing.output.to_stack();
            assert_eq!(output.item.id, pumpkin_data::item::Item::POTION.id);
            assert_eq!(output.patch.len(), 1);
        } else {
            panic!("Expected brewing recipe");
        }
    }
}
