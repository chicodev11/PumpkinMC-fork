use std::borrow::Cow;

use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::particle::Particle;
use pumpkin_data::{Block, BlockStateId, Property};
use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackTemplateSerializer;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;

/// A particle with its options, like vanilla `ParticleOptions`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParticleOptions {
    pub particle: Particle,
    /// The options as the particle's stream codec writes them.
    pub data: Vec<u8>,
}

impl ParticleOptions {
    /// Reads the options of `particle` like the codec of its `ParticleType`.
    ///
    /// # Errors
    /// Gives the message for `particle.invalidOptions`.
    pub fn parse(particle: Particle, nbt: &NbtCompound) -> Result<Self, String> {
        let options = Options(nbt);
        let mut data = Vec::new();
        match particle {
            Particle::Block
            | Particle::BlockMarker
            | Particle::FallingDust
            | Particle::DustPillar
            | Particle::BlockCrumble => {
                let state = block_state(options.required("block_state")?)?;
                put_var_int(&mut data, i32::from(state.as_u16()))?;
            }
            Particle::Geyser | Particle::GeyserPlume => {
                put_int(&mut data, positive_int(options.required("water_blocks")?)?);
            }
            Particle::GeyserBase | Particle::GeyserPoof => {
                put_int(&mut data, positive_int(options.required("water_blocks")?)?);
                put_float(&mut data, float(options.required("burst_impulse_base")?)?);
            }
            Particle::DragonBreath => {
                put_float(&mut data, options.optional("power", float)?.unwrap_or(1.0));
            }
            Particle::Dust => {
                put_int(&mut data, rgb(options.required("color")?)?);
                put_float(&mut data, scale(options.required("scale")?)?);
            }
            Particle::DustColorTransition => {
                put_int(&mut data, rgb(options.required("from_color")?)?);
                put_int(&mut data, rgb(options.required("to_color")?)?);
                put_float(&mut data, scale(options.required("scale")?)?);
            }
            Particle::Effect | Particle::InstantEffect => {
                put_int(&mut data, options.optional("color", rgb)?.unwrap_or(-1));
                put_float(&mut data, options.optional("power", float)?.unwrap_or(1.0));
            }
            Particle::EntityEffect | Particle::TintedLeaves | Particle::Flash => {
                put_int(&mut data, argb(options.required("color")?)?);
            }
            Particle::SculkCharge => {
                put_float(&mut data, float(options.required("roll")?)?);
            }
            Particle::Shriek => put_var_int(&mut data, int(options.required("delay")?)?)?,
            Particle::Item => {
                let tag = options.required("item")?;
                let stack = ItemStack::read_item_stack_template(tag)
                    .ok_or_else(|| format!("Not an item stack: {tag}"))?;
                ItemStackTemplateSerializer(Cow::Owned(stack))
                    .write(&mut data)
                    .map_err(|error| error.to_string())?;
            }
            Particle::Vibration => {
                let pos = block_position_source(options.required("destination")?)?;
                put_var_int(&mut data, 0)?; // `minecraft:block` in `position_source_type`
                data.extend_from_slice(&pos.as_long().to_be_bytes());
                put_var_int(&mut data, int(options.required("arrival_in_ticks")?)?)?;
            }
            Particle::Trail => {
                for value in numbers::<3>(options.required("target")?)? {
                    data.extend_from_slice(&value.to_be_bytes());
                }
                put_int(&mut data, rgb(options.required("color")?)?);
                put_var_int(&mut data, positive_int(options.required("duration")?)?)?;
            }
            Particle::CurrentDown => {
                let radius = float(options.required("radius")?)?;
                if !(0.0..=f32::MAX).contains(&radius) {
                    return Err(format!("Value must be non-negative: {radius}"));
                }
                put_float(&mut data, radius);
            }
            Particle::BubbleColumnUp => {
                let chance = options.optional("pop_chance", float)?.unwrap_or(0.0);
                if !(0.0..=1.0).contains(&chance) {
                    return Err(format!("Value {chance} outside of range [0.0:1.0]"));
                }
                put_float(&mut data, chance);
            }
            _ => {}
        }
        Ok(Self { particle, data })
    }
}

struct Options<'a>(&'a NbtCompound);

impl<'a> Options<'a> {
    fn required(&self, key: &str) -> Result<&'a NbtTag, String> {
        self.0
            .get(key)
            .ok_or_else(|| format!("No key {key} in MapLike[{}]", self.0))
    }

    fn optional<T>(
        &self,
        key: &str,
        read: impl FnOnce(&NbtTag) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        self.0.get(key).map(read).transpose()
    }
}

fn put_int(data: &mut Vec<u8>, value: i32) {
    data.extend_from_slice(&value.to_be_bytes());
}

fn put_float(data: &mut Vec<u8>, value: f32) {
    data.extend_from_slice(&value.to_be_bytes());
}

fn put_var_int(data: &mut Vec<u8>, value: i32) -> Result<(), String> {
    VarInt(value)
        .encode(data)
        .map_err(|error| error.to_string())
}

fn number(tag: &NbtTag) -> Result<f64, String> {
    match tag {
        NbtTag::Byte(value) => Ok(f64::from(*value)),
        NbtTag::Short(value) => Ok(f64::from(*value)),
        NbtTag::Int(value) => Ok(f64::from(*value)),
        NbtTag::Long(value) => Ok(*value as f64),
        NbtTag::Float(value) => Ok(f64::from(*value)),
        NbtTag::Double(value) => Ok(*value),
        _ => Err(format!("Not a number: {tag}")),
    }
}

/// `Codec.INT`: longs wrap and fractions are cut off, as in `Number.intValue`.
fn int(tag: &NbtTag) -> Result<i32, String> {
    if let NbtTag::Long(value) = tag {
        return Ok(*value as i32);
    }
    number(tag).map(|value| value as i32)
}

fn float(tag: &NbtTag) -> Result<f32, String> {
    number(tag).map(|value| value as f32)
}

fn positive_int(tag: &NbtTag) -> Result<i32, String> {
    let value = int(tag)?;
    if value > 0 {
        Ok(value)
    } else {
        Err(format!("Value must be positive: {value}"))
    }
}

/// `ScalableParticleOptionsBase.SCALE`
fn scale(tag: &NbtTag) -> Result<f32, String> {
    let value = float(tag)?;
    if (0.01..=4.0).contains(&value) {
        Ok(value)
    } else {
        Err(format!("Value must be within range [0.01;4.0]: {value}"))
    }
}

fn numbers<const N: usize>(tag: &NbtTag) -> Result<[f64; N], String> {
    let values: Vec<f64> = match tag {
        NbtTag::List(list) => list.iter().map(number).collect::<Result<_, _>>()?,
        NbtTag::ByteArray(array) => array.iter().map(|value| f64::from(*value)).collect(),
        NbtTag::IntArray(array) => array.iter().map(|value| f64::from(*value)).collect(),
        NbtTag::LongArray(array) => array.iter().map(|value| *value as f64).collect(),
        _ => return Err(format!("Not a list: {tag}")),
    };
    values
        .try_into()
        .map_err(|_| format!("Input is not a list of {N} elements"))
}

/// `ARGB.as8BitChannel`
fn channel(value: f64) -> i32 {
    (value as f32 * 255.0).floor() as i32 & 0xFF
}

/// `ExtraCodecs.RGB_COLOR_CODEC`: an int, or a list of three floats, which is opaque.
fn rgb(tag: &NbtTag) -> Result<i32, String> {
    int(tag).or_else(|first| {
        let [red, green, blue] = numbers(tag).map_err(|second| either(&first, &second))?;
        Ok(color(1.0, red, green, blue))
    })
}

/// `ExtraCodecs.ARGB_COLOR_CODEC`: an int, or a list of red, green, blue and alpha.
fn argb(tag: &NbtTag) -> Result<i32, String> {
    int(tag).or_else(|first| {
        let [red, green, blue, alpha] = numbers(tag).map_err(|second| either(&first, &second))?;
        Ok(color(alpha, red, green, blue))
    })
}

fn color(alpha: f64, red: f64, green: f64, blue: f64) -> i32 {
    channel(alpha) << 24 | channel(red) << 16 | channel(green) << 8 | channel(blue)
}

fn either(first: &str, second: &str) -> String {
    format!("Failed to parse either. First: {first}; Second: {second}")
}

fn block(name: &str) -> Result<&'static Block, String> {
    Block::from_name(name).ok_or_else(|| format!("Unknown block: {name}"))
}

/// A block name, or `id` with optional `properties`. Properties the block doesn't have are ignored.
fn block_state(tag: &NbtTag) -> Result<BlockStateId, String> {
    let compound = match tag {
        NbtTag::String(name) => return Ok(block(name)?.default_state.id),
        NbtTag::Compound(compound) => compound,
        _ => return Err(format!("Not a block state: {tag}")),
    };
    let name = compound
        .get_string("id")
        .ok_or_else(|| format!("No key id in MapLike[{compound}]"))?;
    let block = block(name)?;
    let default = block.default_state.id;
    let Some(properties) = compound.get_compound("properties") else {
        return Ok(default);
    };
    let pairs = properties
        .child_tags
        .iter()
        .filter_map(|(key, value)| Some((&**key, value.extract_string()?)));
    if block.is_custom() {
        return Ok(pumpkin_data::custom_block::resolve_state(block.name, pairs).unwrap_or(default));
    }
    let properties: Vec<Property> = pairs
        .filter(|(key, _)| block.has_property(key))
        .filter_map(|(key, value)| Property::from_str_pair(key, value))
        .collect();
    Ok(block.apply_properties(default, &properties))
}

/// `PositionSource.CODEC` without entity sources.
fn block_position_source(tag: &NbtTag) -> Result<BlockPos, String> {
    let NbtTag::Compound(source) = tag else {
        return Err(format!("Not a map: {tag}"));
    };
    let source = Options(source);
    let kind = source.required("type")?;
    match kind.extract_string() {
        Some("minecraft:block" | "block") => {
            let [x, y, z] = numbers::<3>(source.required("pos")?)?;
            Ok(BlockPos(Vector3::new(x as i32, y as i32, z as i32)))
        }
        Some("minecraft:entity" | "entity") => {
            Err("Entity position sources are not allowed".to_string())
        }
        _ => Err(format!("Unknown position source type: {kind}")),
    }
}

#[cfg(test)]
mod tests {
    use super::ParticleOptions;
    use crate::argument_types::argument_type::ArgumentType;
    use crate::argument_types::particle::ParticleArgumentType;
    use crate::errors::command_syntax_error::CommandSyntaxError;
    use crate::source::DummySource;
    use crate::string_reader::StringReader;
    use pumpkin_data::Block;

    fn parse(input: &str) -> Result<ParticleOptions, CommandSyntaxError> {
        let mut reader = StringReader::new(input);
        let options = ArgumentType::<DummySource>::parse(&ParticleArgumentType, &mut reader)?;
        assert_eq!(reader.peek(), None);
        Ok(options)
    }

    fn data(input: &str) -> Vec<u8> {
        parse(input).unwrap().data
    }

    #[test]
    fn options_are_encoded_as_their_stream_codecs_write_them() {
        assert!(data("minecraft:flame").is_empty());
        assert_eq!(data("geyser{water_blocks:3}"), [0, 0, 0, 3]);
        assert_eq!(
            data("geyser_base{water_blocks:1,burst_impulse_base:1.0f}"),
            [0, 0, 0, 1, 0x3F, 0x80, 0, 0]
        );
        assert_eq!(
            data("dust{color:[1.0,0.5,0.0],scale:1}"),
            [0xFF, 0xFF, 0x7F, 0, 0x3F, 0x80, 0, 0]
        );
        assert_eq!(data("flash{color:[1.0,0.0,0.0,0.0]}"), [0, 0xFF, 0, 0]);
        assert_eq!(data("effect"), [0xFF, 0xFF, 0xFF, 0xFF, 0x3F, 0x80, 0, 0]);
        assert_eq!(data("item{item:stone}")[1..], [1, 0, 0]);
        assert_eq!(
            data("vibration{destination:{type:block,pos:[0,1,0]},arrival_in_ticks:5}"),
            [0, 0, 0, 0, 0, 0, 0, 0, 1, 5]
        );
    }

    #[test]
    fn block_options_take_a_name_or_a_state() {
        let name = data("block{block_state:oak_log}");
        assert_eq!(
            name,
            data("block{block_state:{id:oak_log,properties:{axis:y}}}")
        );
        assert_ne!(
            name,
            data("block{block_state:{id:oak_log,properties:{axis:x}}}")
        );
        assert_eq!(
            data("block{block_state:stone}"),
            [Block::STONE.default_state.id.as_u16() as u8]
        );
    }

    #[test]
    fn missing_or_bad_options_are_rejected() {
        for input in [
            "nothing",
            "block",
            "block{block_state:nothing}",
            "geyser",
            "geyser{water_blocks:0}",
            "dust{color:[1.0,0.5],scale:1}",
            "dust{color:0,scale:5}",
            "current_down",
            "bubble_column_up{pop_chance:2}",
            "item{item:air}",
            "vibration{destination:{type:entity,source_entity:[I;0,0,0,0]},arrival_in_ticks:5}",
        ] {
            assert!(parse(input).is_err(), "{input}");
        }
    }
}
