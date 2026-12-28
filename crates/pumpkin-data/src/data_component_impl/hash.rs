//! Vanilla's data component hashes (`HashOps` over CRC-32C), which clients send for clicked slots.
//!
//! Vanilla runs a component's codec with `HashOps` instead of `NbtOps`. The saved NBT holds the
//! same tree, so it is hashed instead, except that NBT writes booleans as bytes.

use crate::data_component::DataComponent;
use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};

const MAP_START: u8 = 2;
const MAP_END: u8 = 3;
const LIST_START: u8 = 4;
const LIST_END: u8 = 5;
const BYTE: u8 = 6;
const SHORT: u8 = 7;
const INT: u8 = 8;
const LONG: u8 = 9;
const FLOAT: u8 = 10;
const DOUBLE: u8 = 11;
const STRING: u8 = 12;
const BOOLEAN: u8 = 13;
const BYTE_ARRAY_START: u8 = 14;
const BYTE_ARRAY_END: u8 = 15;
const INT_ARRAY_START: u8 = 16;
const INT_ARRAY_END: u8 = 17;
const LONG_ARRAY_START: u8 = 18;
const LONG_ARRAY_END: u8 = 19;

/// What a byte in the saved data stands for.
#[derive(Clone, Copy)]
enum Bytes {
    /// A field with a boolean codec.
    Booleans,
    /// A field with a byte codec.
    Numbers,
    /// Data without a codec of its own, copied tag by tag: numbers all the way down.
    Raw,
}

impl Bytes {
    fn of_field(self, name: &str) -> Self {
        if matches!(self, Self::Raw) {
            return Self::Raw;
        }
        match name.strip_prefix("minecraft:").unwrap_or(name) {
            // `payload` is the free data of a custom click event.
            "custom_data" | "entity_data" | "block_entity_data" | "bucket_entity_data"
            | "payload" => Self::Raw,
            "amplifier" | "flight_duration" => Self::Numbers,
            _ => Self::Booleans,
        }
    }
}

/// The hash of a component from the data it saves.
#[must_use]
pub(super) fn component_hash(component: DataComponent, data: &NbtTag) -> i32 {
    hash_tag(data, Bytes::Booleans.of_field(component.to_name())) as i32
}

fn hash_scalar(kind: u8, value: &[u8]) -> u32 {
    crc32c::crc32c_append(crc32c::crc32c(&[kind]), value)
}

fn hash_array<const N: usize>(start: u8, values: impl Iterator<Item = [u8; N]>, end: u8) -> u32 {
    let hash = values.fold(crc32c::crc32c(&[start]), |hash, value| {
        crc32c::crc32c_append(hash, &value)
    });
    crc32c::crc32c_append(hash, &[end])
}

/// `putInt(length)` and the UTF-16 code units.
fn hash_string(value: &str) -> u32 {
    let length = value.encode_utf16().count() as i32;
    let hash = hash_scalar(STRING, &length.to_le_bytes());
    value.encode_utf16().fold(hash, |hash, unit| {
        crc32c::crc32c_append(hash, &unit.to_le_bytes())
    })
}

/// The entries in the order of their hashes.
fn hash_map(map: &NbtCompound, bytes: Bytes) -> u32 {
    let mut entries: Vec<_> = map
        .child_tags
        .iter()
        .map(|(name, tag)| (hash_string(name), hash_tag(tag, bytes.of_field(name))))
        .collect();
    entries.sort_unstable();
    hash_array(
        MAP_START,
        entries
            .iter()
            .flat_map(|(name, value)| [name.to_le_bytes(), value.to_le_bytes()]),
        MAP_END,
    )
}

fn hash_tag(tag: &NbtTag, bytes: Bytes) -> u32 {
    match tag {
        NbtTag::End => crc32c::crc32c(&[1]),
        NbtTag::Byte(value) if matches!(bytes, Bytes::Booleans) => {
            hash_scalar(BOOLEAN, &[u8::from(*value != 0)])
        }
        NbtTag::Byte(value) => hash_scalar(BYTE, &value.to_le_bytes()),
        NbtTag::Short(value) => hash_scalar(SHORT, &value.to_le_bytes()),
        NbtTag::Int(value) => hash_scalar(INT, &value.to_le_bytes()),
        NbtTag::Long(value) => hash_scalar(LONG, &value.to_le_bytes()),
        NbtTag::Float(value) => hash_scalar(FLOAT, &value.to_le_bytes()),
        NbtTag::Double(value) => hash_scalar(DOUBLE, &value.to_le_bytes()),
        NbtTag::String(value) => hash_string(value),
        NbtTag::ByteArray(values) => hash_array(
            BYTE_ARRAY_START,
            values.iter().map(|value| value.to_le_bytes()),
            BYTE_ARRAY_END,
        ),
        NbtTag::IntArray(values) => hash_array(
            INT_ARRAY_START,
            values.iter().map(|value| value.to_le_bytes()),
            INT_ARRAY_END,
        ),
        NbtTag::LongArray(values) => hash_array(
            LONG_ARRAY_START,
            values.iter().map(|value| value.to_le_bytes()),
            LONG_ARRAY_END,
        ),
        NbtTag::List(values) => hash_array(
            LIST_START,
            values
                .iter()
                .map(|value| hash_tag(value, bytes).to_le_bytes()),
            LIST_END,
        ),
        NbtTag::Compound(map) => hash_map(map, bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_component_impl::read_data;

    fn compound(entries: Vec<(&str, NbtTag)>) -> NbtTag {
        let mut compound = NbtCompound::new();
        for (name, tag) in entries {
            compound.put(name, tag);
        }
        NbtTag::Compound(compound)
    }

    /// The hashes were recorded on vanilla 26.4 (`tools/pumpkin-parity` compares many more).
    #[test]
    fn hashes_match_vanilla() {
        let empty = || compound(Vec::new());
        let explosion = compound(vec![
            ("shape", "small_ball".into()),
            ("colors", NbtTag::IntArray(vec![1])),
        ]);
        for (component, data, expected) in [
            (DataComponent::Consumable, empty(), -982_207_288),
            (
                DataComponent::CustomName,
                "한글 name é".into(),
                -1_748_998_931,
            ),
            (
                DataComponent::CustomName,
                compound(vec![
                    ("text", "a".into()),
                    ("color", "red".into()),
                    ("bold", NbtTag::Byte(1)),
                    ("italic", NbtTag::Byte(0)),
                ]),
                -1_822_455_483,
            ),
            (
                DataComponent::Fireworks,
                compound(vec![
                    ("flight_duration", NbtTag::Byte(-56)),
                    ("explosions", NbtTag::List(vec![explosion])),
                ]),
                1_375_401_414,
            ),
        ] {
            let value = read_data(component, &data).expect("vanilla reads it");
            assert_eq!(value.get_hash(), expected, "{}", component.to_name());
        }
    }
}
