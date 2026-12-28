//! Block states, blocks, items, entities, enchantments and biomes.

use std::io::Cursor;

use pumpkin_data::{
    Block, BlockDirection, BlockState, BlockStateId, Enchantment,
    biome::Biome,
    block_rotation::{Mirror, Rotation},
    block_state::PistonBehavior,
    data_component::DataComponent,
    data_component_impl::{attribute_from_name, read_data},
    entity::EntityType,
    item::Item,
};
use pumpkin_nbt::{deserializer::NbtReadHelperJava, tag::NbtTag};
use pumpkin_util::math::{boundingbox::BoundingBox, position::BlockPos};
use pumpkin_world::lighting::engine::uses_shape_for_light_occlusion;

use crate::{Args, double, float};

/// Sorted: the order of the boxes means nothing.
fn shape(boxes: impl Iterator<Item = BoundingBox>) -> String {
    let mut boxes: Vec<_> = boxes
        .map(|b| {
            [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z]
                .map(double)
                .join(" ")
                + ";"
        })
        .collect();
    boxes.sort();
    boxes.concat()
}

fn flags(sides: &[BlockDirection], test: impl Fn(BlockDirection) -> bool) -> String {
    sides
        .iter()
        .map(|side| if test(*side) { '1' } else { '0' })
        .collect()
}

fn bare(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

pub fn answer(name: &str, a: &Args) -> Option<String> {
    if name.starts_with("state_") {
        let state = BlockStateId::new(a.text(0).parse().ok()?)?.to_state();
        state_answer(name, state, a)
    } else if name.starts_with("block_") {
        block_answer(name, Block::from_registry_key(a.text(0))?)
    } else if name.starts_with("item_") {
        item_answer(name, Item::from_registry_key(a.text(0))?, a)
    } else if name.starts_with("entity_") {
        entity_answer(name, EntityType::from_name(a.text(0))?)
    } else {
        other_answer(name, a)
    }
}

fn state_answer(name: &str, state: &'static BlockState, a: &Args) -> Option<String> {
    let pos = || BlockPos::new(a.int(1), a.int(2), a.int(3));
    Some(match name {
        "state_block" => state.id.to_block().name.to_owned(),
        "state_light" => state.luminance.to_string(),
        "state_opacity" => state.opacity.to_string(),
        "state_hardness" => float(state.hardness),
        "state_piston" => match state.piston_behavior {
            PistonBehavior::Normal => "PUSH_PULL",
            PistonBehavior::PushOnly => "PUSH",
            PistonBehavior::Destroy => "POPPED",
            PistonBehavior::Block => "IMMOVEABLE",
            PistonBehavior::Ignore => "IGNORE_ENTITY",
        }
        .to_owned(),
        "state_air" => state.is_air().to_string(),
        "state_burnable" => state.burnable().to_string(),
        "state_liquid" => state.liquid().to_string(),
        "state_has_fluid" => state.is_liquid().to_string(),
        "state_replaceable" => state.replaceable().to_string(),
        "state_solid" => state.is_solid().to_string(),
        "state_solid_render" => state.is_solid_render().to_string(),
        "state_can_occlude" => state.can_occlude().to_string(),
        "state_analog_output" => state.has_analog_output_signal().to_string(),
        "state_block_entity" => state.has_block_entity().to_string(),
        "state_random_ticks" => state.has_random_ticks().to_string(),
        "state_tool_required" => state.tool_required().to_string(),
        "state_conductor" => state.is_solid_block().to_string(),
        "state_shape_occlusion" => uses_shape_for_light_occlusion(state).to_string(),
        "state_collision_full" => state.is_collision_shape_full_block().to_string(),
        "state_instrument" => format!("{:?}", state.instrument).to_lowercase(),
        "state_sturdy" => flags(&BlockDirection::all(), |side| state.is_side_solid(side)),
        "state_center_support" => flags(&BlockDirection::vertical(), |side| {
            state.is_center_solid(side)
        }),
        "state_collision" => shape(state.get_block_collision_shapes()),
        "state_outline" => shape(state.get_block_outline_shapes()),
        "state_collision_at" => shape(state.get_block_collision_shapes_at(&pos())),
        "state_outline_at" => shape(state.get_block_outline_shapes_at(&pos())),
        "state_rotate" => state
            .rotate(Rotation::values()[a.int(1) as usize])
            .id
            .as_u16()
            .to_string(),
        "state_mirror" => state
            .mirror(Mirror::values()[a.int(1) as usize])
            .id
            .as_u16()
            .to_string(),
        _ => return None,
    })
}

fn block_answer(name: &str, block: &'static Block) -> Option<String> {
    Some(match name {
        "block_resistance" => float(block.blast_resistance),
        "block_friction" => float(block.slipperiness),
        "block_speed" => float(block.velocity_multiplier),
        "block_jump" => float(block.jump_velocity_multiplier),
        "block_bounce" => float(block.bounce_restitution),
        "block_fall_reduction" => float(block.fall_distance_reduction),
        "block_default_state" => block.default_state.id.as_u16().to_string(),
        _ => return None,
    })
}

fn item_answer(name: &str, item: &'static Item, a: &Args) -> Option<String> {
    Some(match name {
        "item_id" => item.id.to_string(),
        "item_remainder" => item
            .crafting_remainder
            .map_or("-", |remainder| bare(remainder.registry_key))
            .to_owned(),
        "item_components" => {
            let mut names: Vec<_> = item
                .components
                .iter()
                .map(|(component, _)| bare(component.to_name()))
                .collect();
            names.sort_unstable();
            names.join(",")
        }
        "item_component_hash" => item
            .components
            .iter()
            .find(|(component, _)| bare(component.to_name()) == a.text(1))
            .map_or_else(
                || "missing".to_owned(),
                |(_, value)| value.get_hash().to_string(),
            ),
        _ => return None,
    })
}

fn entity_answer(name: &str, entity: &'static EntityType) -> Option<String> {
    Some(match name {
        "entity_size" => [entity.dimension[0], entity.dimension[1], entity.eye_height]
            .map(float)
            .join(" "),
        "entity_fire_immune" => entity.fire_immune.to_string(),
        "entity_summonable" => entity.summonable.to_string(),
        "entity_saveable" => entity.saveable.to_string(),
        "entity_tracking" => format!(
            "{} {} {}",
            entity.client_tracking_range, entity.update_interval, entity.track_deltas
        ),
        "entity_category" => {
            let category = entity.category;
            format!(
                "{} {} {} {}",
                category.max,
                category.is_friendly,
                category.is_persistent,
                category.despawn_distance
            )
        }
        "entity_attributes" => {
            let mut attributes: Vec<_> = entity
                .attributes
                .iter()
                .map(|(attribute, value)| (bare(attribute.name), double(*value)))
                .collect();
            attributes.sort();
            attributes
                .iter()
                .fold(String::new(), |line, (name, value)| {
                    line + name + "=" + value + ";"
                })
        }
        _ => return None,
    })
}

/// Reads the component from its saved data (hexadecimal NBT), then hashes or saves it.
fn component_answer(name: &str, component: &str, saved: &str) -> Option<String> {
    let component = DataComponent::try_from_name(&format!("minecraft:{component}"))?;
    let bytes: Vec<u8> = (0..saved.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&saved[i..i + 2], 16))
        .collect::<Result<_, _>>()
        .ok()?;
    let data = NbtTag::deserialize(&mut NbtReadHelperJava::new(Cursor::new(bytes))).ok()?;
    let Some(value) = read_data(component, &data) else {
        return Some("cannot read".to_owned());
    };
    Some(match name {
        "component_hash" => value.get_hash().to_string(),
        "component_saved" if value.write_data() == data => "same".to_owned(),
        "component_saved" => format!("{:?}", value.write_data()),
        _ => return None,
    })
}

fn other_answer(name: &str, a: &Args) -> Option<String> {
    let id = a.text(0);
    if name.starts_with("component_") {
        return component_answer(name, id, a.text(1));
    }
    let enchantment = || {
        Enchantment::built_in_from_name(id)
            .or_else(|| Enchantment::built_in_from_name(&format!("minecraft:{id}")))
    };
    Some(match name {
        "attribute" => {
            let attribute = attribute_from_name(id)?;
            format!(
                "{} {} {} {}",
                double(attribute.default_value),
                double(attribute.min_value),
                double(attribute.max_value),
                attribute.client_syncable
            )
        }
        "enchantment" => {
            let e = enchantment()?;
            format!("{} {} {}", e.weight, e.anvil_cost, e.max_level)
        }
        "enchantment_cost" => {
            let e = enchantment()?;
            let level = a.int(1);
            format!(
                "{} {}",
                e.min_cost.calculate(level),
                e.max_cost.calculate(level)
            )
        }
        "biome" => {
            let weather = &Biome::from_name(id)?.weather;
            format!(
                "{} {}",
                float(weather.base_temperature()),
                weather.has_precipitation()
            )
        }
        "biome_warm_enough_to_rain" => Biome::from_name(id)?
            .weather
            .warm_enough_to_rain(a.int(1), a.int(2), a.int(3), a.int(4))
            .to_string(),
        _ => return None,
    })
}
