//! How Bedrock clients are shown custom (plugin) blocks.
//!
//! Without a definition a Bedrock client sees the vanilla state a custom state is shown as to
//! Java clients. With one it gets a block of its own, sent with `StartGame`: geometry and
//! textures come from the Bedrock resource pack, the boxes, light, friction and mining time from
//! the registered state. Every state of the block is one permutation.
//!
//! Block network ids are hashed, so a state's id is the FNV-1a hash of its name and properties
//! and does not depend on what else is registered.

use std::sync::{Mutex, PoisonError, atomic::Ordering};

use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_util::math::boundingbox::BoundingBox;

use crate::block_state::BlockState;
use crate::custom_block;

/// One texture of a block (`minecraft:material_instances`).
#[derive(Debug, Clone)]
pub struct Material {
    /// Short name from the resource pack's `terrain_texture.json`.
    pub texture: String,
    /// `opaque`, `alpha_test`, `blend`, `double_sided`, ...
    pub render_method: String,
    pub ambient_occlusion: bool,
    pub face_dimming: bool,
}

/// What one state looks like.
#[derive(Debug, Clone)]
pub struct StateLook {
    /// Geometry id in the resource pack; `None`: a full block.
    pub geometry: Option<String>,
    /// Materials by instance name (`*`, `up`, `north`, or a name the geometry uses).
    pub materials: Vec<(String, Material)>,
    /// Quarter turns around x, y and z.
    pub rotation: [i32; 3],
}

/// The Bedrock form of a custom block.
#[derive(Debug, Clone)]
pub struct BlockDefinition {
    /// `namespace:path`, not in the `minecraft` namespace.
    pub identifier: String,
    pub display_name: Option<String>,
    /// One look per state of the block, or a single one for all.
    pub states: Vec<StateLook>,
}

struct Entry {
    block: &'static crate::Block,
    definition: BlockDefinition,
}

static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// Values per state property; larger blocks use several properties as digits.
const RADIX: usize = 16;
/// Bedrock numbers custom blocks from here.
const FIRST_BLOCK_ID: i32 = 10_000;

/// The state properties for `states` states: their names and how many values each has.
fn properties(identifier: &str, states: usize) -> Vec<(String, usize)> {
    let namespace = identifier.split(':').next().unwrap_or(identifier);
    let mut properties = Vec::new();
    let mut left = states;
    while left > 1 {
        properties.push((
            format!("{namespace}:state_{}", properties.len()),
            left.min(RADIX),
        ));
        left = left.div_ceil(RADIX);
    }
    properties
}

/// The value of each property for the state at `index`.
fn property_values(properties: &[(String, usize)], index: usize) -> Vec<(&str, i32)> {
    let mut rest = index;
    properties
        .iter()
        .map(|(name, _)| {
            let value = (rest % RADIX) as i32;
            rest /= RADIX;
            (name.as_str(), value)
        })
        .collect()
}

/// The hashed network id of a block state: FNV-1a over its little endian NBT
/// (`{name, states}`, states sorted by name).
#[must_use]
pub fn network_id(identifier: &str, states: &[(&str, i32)]) -> u32 {
    fn string(out: &mut Vec<u8>, value: &str) {
        out.extend_from_slice(&(value.len() as u16).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
    }
    let mut nbt = vec![10, 0, 0, 8];
    string(&mut nbt, "name");
    string(&mut nbt, identifier);
    nbt.push(10);
    string(&mut nbt, "states");
    let mut states = states.to_vec();
    states.sort_unstable();
    for (name, value) in states {
        nbt.push(3);
        string(&mut nbt, name);
        nbt.extend_from_slice(&value.to_le_bytes());
    }
    nbt.extend_from_slice(&[0, 0]);
    nbt.iter().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

/// Gives the custom block `block` its own Bedrock block. Only while plugins load.
pub fn set(block: &str, definition: BlockDefinition) -> Result<(), String> {
    if custom_block::is_frozen() {
        return Err("Bedrock blocks can only be defined while plugins load".to_string());
    }
    let block = custom_block::block_by_name(block)
        .ok_or_else(|| format!("unknown custom block `{block}`"))?;
    check_identifier(&definition.identifier)?;
    let count = block.states.len();
    if definition.states.len() != 1 && definition.states.len() != count {
        return Err(format!(
            "expected 1 or {count} states, got {}",
            definition.states.len()
        ));
    }
    let mut entries = ENTRIES.lock().unwrap_or_else(PoisonError::into_inner);
    if entries.iter().any(|entry| {
        entry.block.id != block.id && entry.definition.identifier == definition.identifier
    }) {
        return Err(format!(
            "Bedrock block `{}` is already defined",
            definition.identifier
        ));
    }
    let properties = properties(&definition.identifier, count);
    for (index, state) in block.states.iter().enumerate() {
        if let Some(info) = custom_block::state_info(state.id) {
            let id = network_id(&definition.identifier, &property_values(&properties, index));
            info.bedrock_id.store(id, Ordering::Relaxed);
        }
    }
    entries.retain(|entry| entry.block.id != block.id);
    entries.push(Entry { block, definition });
    Ok(())
}

pub(crate) fn check_identifier(identifier: &str) -> Result<(), String> {
    let valid = identifier.split_once(':').is_some_and(|(namespace, path)| {
        !namespace.is_empty()
            && namespace != "minecraft"
            && !path.is_empty()
            && identifier
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.:".contains(&b))
    });
    if valid {
        Ok(())
    } else {
        Err(format!("invalid Bedrock identifier `{identifier}`"))
    }
}

/// Every definition as `StartGame` sends it: the identifier and its block properties.
#[must_use]
pub fn start_game_entries() -> Vec<(String, NbtCompound)> {
    ENTRIES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            (
                entry.definition.identifier.clone(),
                definition_nbt(entry, FIRST_BLOCK_ID + index as i32),
            )
        })
        .collect()
}

fn compound(fill: impl FnOnce(&mut NbtCompound)) -> NbtCompound {
    let mut nbt = NbtCompound::new();
    fill(&mut nbt);
    nbt
}

fn definition_nbt(entry: &Entry, block_id: i32) -> NbtCompound {
    let definition = &entry.definition;
    let count = entry.block.states.len();
    let properties = properties(&definition.identifier, count);
    let look = |index: usize| {
        definition
            .states
            .get(index)
            .unwrap_or(&definition.states[0])
    };
    let friction = (1.0 - entry.block.slipperiness).clamp(0.0, 0.9);

    let mut components = state_components(&entry.block.states[0], look(0), friction);
    if let Some(name) = &definition.display_name {
        components.put_compound(
            "minecraft:display_name",
            compound(|nbt| nbt.put_string("value", name.clone())),
        );
    }
    // Keeps the client from placing a second block on its own.
    components.put_compound(
        "minecraft:on_player_placing",
        compound(|nbt| nbt.put_string("triggerType", "pumpkin:place".to_string())),
    );

    let mut permutations = Vec::new();
    if count > 1 {
        for (index, state) in entry.block.states.iter().enumerate() {
            let condition = property_values(&properties, index)
                .iter()
                .map(|(name, value)| format!("query.block_property('{name}') == {value}"))
                .collect::<Vec<_>>()
                .join(" && ");
            permutations.push(NbtTag::Compound(compound(|nbt| {
                nbt.put_compound("components", state_components(state, look(index), friction));
                nbt.put_string("condition", condition);
            })));
        }
    }
    let properties = properties
        .iter()
        .map(|(name, values)| {
            NbtTag::Compound(compound(|nbt| {
                nbt.put_string("name", name.clone());
                nbt.put_list("enum", (0..*values as i32).map(NbtTag::Int).collect());
            }))
        })
        .collect();

    compound(|nbt| {
        nbt.put_compound("components", components);
        // Clients crash without it.
        nbt.put_compound(
            "menu_category",
            compound(|nbt| {
                nbt.put_string("category", "none".to_string());
                nbt.put_string("group", String::new());
                nbt.put_bool("is_hidden_in_commands", false);
            }),
        );
        nbt.put_int("molangVersion", 1);
        nbt.put_list("permutations", permutations);
        nbt.put_list("properties", properties);
        nbt.put_compound(
            "vanilla_block_data",
            compound(|nbt| nbt.put_int("block_id", block_id)),
        );
    })
}

/// Clamps a box to what Bedrock takes: one block wide, up to one and a half high. In pixels.
fn to_pixels(shape: &BoundingBox) -> ([f32; 3], [f32; 3]) {
    let pixel = |value: f64, max: f64| (value * 16.0).clamp(0.0, max) as f32;
    (
        [
            pixel(shape.min.x, 16.0),
            pixel(shape.min.y, 24.0),
            pixel(shape.min.z, 16.0),
        ],
        [
            pixel(shape.max.x, 16.0),
            pixel(shape.max.y, 24.0),
            pixel(shape.max.z, 16.0),
        ],
    )
}

fn collision_box(state: &BlockState) -> NbtCompound {
    let boxes: Vec<NbtTag> = state
        .get_block_collision_shapes()
        .map(|shape| {
            let (min, max) = to_pixels(&shape);
            NbtTag::Compound(compound(|nbt| {
                // Since 26.60 the x axis is mirrored around the block's centre.
                nbt.put_float("minX", 16.0 - max[0]);
                nbt.put_float("minY", min[1]);
                nbt.put_float("minZ", min[2]);
                nbt.put_float("maxX", 16.0 - min[0]);
                nbt.put_float("maxY", max[1]);
                nbt.put_float("maxZ", max[2]);
            }))
        })
        .collect();
    compound(|nbt| {
        nbt.put_bool("enabled", !boxes.is_empty());
        nbt.put_list("boxes", boxes);
    })
}

/// One box around the whole outline: Bedrock blocks have a single selection box.
fn selection_box(state: &BlockState) -> NbtCompound {
    let outline = state
        .get_block_outline_shapes()
        .map(|shape| to_pixels(&shape))
        .reduce(|(min, max), (other_min, other_max)| {
            (
                std::array::from_fn(|axis| min[axis].min(other_min[axis])),
                std::array::from_fn(|axis| max[axis].max(other_max[axis])),
            )
        });
    let (min, max) = outline.unwrap_or_default();
    let floats = |values: [f32; 3]| values.into_iter().map(NbtTag::Float).collect();
    compound(|nbt| {
        nbt.put_bool("enabled", outline.is_some());
        nbt.put_list("origin", floats([min[0] - 8.0, min[1], min[2] - 8.0]));
        nbt.put_list(
            "size",
            floats(std::array::from_fn(|axis| max[axis] - min[axis])),
        );
    })
}

fn state_components(state: &BlockState, look: &StateLook, friction: f32) -> NbtCompound {
    let mut components = NbtCompound::new();
    components.put_compound("minecraft:collision_box", collision_box(state));
    components.put_compound("minecraft:selection_box", selection_box(state));
    components.put_compound(
        "minecraft:geometry",
        compound(|nbt| {
            let geometry = look
                .geometry
                .as_deref()
                .unwrap_or("minecraft:geometry.full_block");
            nbt.put_string("identifier", geometry.to_string());
        }),
    );
    if !look.materials.is_empty() {
        let materials = compound(|nbt| {
            for (name, material) in &look.materials {
                nbt.put_compound(
                    name,
                    compound(|nbt| {
                        // A float since 26.20.
                        let occlusion = f32::from(u8::from(material.ambient_occlusion));
                        nbt.put_float("ambient_occlusion", occlusion);
                        // Bit 0: face dimming.
                        nbt.put_byte("packed_bools", i8::from(material.face_dimming));
                        nbt.put_string("render_method", material.render_method.clone());
                        nbt.put_string("texture", material.texture.clone());
                    }),
                );
            }
        });
        components.put_compound(
            "minecraft:material_instances",
            compound(|nbt| {
                nbt.put_compound("mappings", NbtCompound::new());
                nbt.put_compound("materials", materials);
            }),
        );
    }
    if look.rotation != [0; 3] {
        components.put_compound(
            "minecraft:transformation",
            compound(|nbt| {
                for (name, turns) in ["RX", "RY", "RZ"].into_iter().zip(look.rotation) {
                    nbt.put_int(name, turns.rem_euclid(4));
                }
                for name in ["SX", "SY", "SZ"] {
                    nbt.put_float(name, 1.0);
                }
                for name in ["TX", "TY", "TZ"] {
                    nbt.put_float(name, 0.0);
                }
            }),
        );
    }
    // Seconds by hand; the component knows no tools, the server checks the real time.
    let seconds = if state.hardness < 0.0 {
        f32::MAX
    } else {
        state.hardness * 1.5
    };
    components.put_compound(
        "minecraft:destructible_by_mining",
        compound(|nbt| nbt.put_float("value", seconds)),
    );
    components.put_compound(
        "minecraft:friction",
        compound(|nbt| nbt.put_float("value", friction)),
    );
    components.put_compound(
        "minecraft:light_emission",
        compound(|nbt| nbt.put_byte("emission", state.luminance.min(15) as i8)),
    );
    components.put_compound(
        "minecraft:light_dampening",
        compound(|nbt| nbt.put_byte("lightLevel", state.opacity.min(15) as i8)),
    );
    components
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_ids_match_the_vanilla_palette() {
        use crate::{Block, BlockState};
        for (name, block) in [
            ("minecraft:stone", &Block::STONE),
            ("minecraft:air", &Block::AIR),
        ] {
            assert_eq!(
                network_id(name, &[]),
                BlockState::to_be_network_id(block.default_state.id)
            );
        }
    }

    #[test]
    fn states_split_into_digits() {
        assert!(properties("a:b", 1).is_empty());
        assert_eq!(properties("a:b", 16), [("a:state_0".to_string(), 16)]);
        let two = properties("a:b", 40);
        assert_eq!(
            two,
            [("a:state_0".to_string(), 16), ("a:state_1".to_string(), 3)]
        );
        assert_eq!(
            property_values(&two, 39),
            [("a:state_0", 7), ("a:state_1", 2)]
        );
    }
}
