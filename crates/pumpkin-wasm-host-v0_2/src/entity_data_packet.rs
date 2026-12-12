//! Serializes the typed `c-set-entity-data` packet plugins send with `player.send-packet`.
//!
//! Each entry is written with the same `Metadata` path the server uses for its own entity
//! data, so the indices and serializers follow the version the packet is written for, and
//! the packet then goes through the client's normal translation like any server packet.

use bytes::Bytes;
use pumpkin_data::{item_stack::ItemStack, tracked_data, tracked_data::TrackedData};
use pumpkin_nbt::tag::NbtTag;
use pumpkin_protocol::{
    VarInt,
    codec::item_stack_seralizer::ItemStackSerializer,
    java::client::play::{CSetEntityMetadata, Metadata, MetadataSerializer},
};
use pumpkin_util::{math::vector3::Vector3, text::TextComponent, version::JavaMinecraftVersion};

use crate::pumpkin::plugin::java_packets::{CSetEntityData, EntityDataEntry};

fn put<T: MetadataSerializer>(
    buf: &mut Vec<u8>,
    data: TrackedData,
    value: T,
    version: JavaMinecraftVersion,
) {
    let _ = Metadata::new(data, value).write(&mut *buf, &version);
}

fn parse_text(json: &str) -> Option<TextComponent> {
    match serde_json::from_str::<TextComponent>(json) {
        Ok(text) => Some(text),
        Err(error) => {
            tracing::warn!(%error, "c-set-entity-data: skipping a text entry that is not a JSON text component");
            None
        }
    }
}

fn parse_item(tree: &crate::pumpkin::plugin::common::NbtTree) -> Option<ItemStack> {
    let item = match crate::common::from_wit_nbt_tree(tree) {
        Ok(NbtTag::Compound(compound)) => ItemStack::read_item_stack(&compound),
        Ok(_) => None,
        Err(error) => {
            tracing::warn!(%error, "c-set-entity-data: invalid item NBT");
            None
        }
    };
    if item.is_none() {
        tracing::warn!("c-set-entity-data: skipping an item entry that is not a valid item stack");
    }
    item
}

#[expect(clippy::too_many_lines)]
fn write_entry(buf: &mut Vec<u8>, entry: &EntityDataEntry, version: JavaMinecraftVersion) {
    use tracked_data::{block_display, display, item_display, text_display};
    match entry {
        EntityDataEntry::SharedFlags(flags) => put(buf, display::SHARED_FLAGS, *flags, version),
        EntityDataEntry::CustomName(name) => {
            let name = match name {
                Some(json) => match parse_text(json) {
                    Some(text) => Some(text),
                    None => return,
                },
                None => None,
            };
            put(buf, display::CUSTOM_NAME, name, version);
        }
        EntityDataEntry::CustomNameVisible(visible) => {
            put(buf, display::CUSTOM_NAME_VISIBLE, *visible, version);
        }
        EntityDataEntry::Silent(silent) => put(buf, display::SILENT, *silent, version),
        EntityDataEntry::NoGravity(no_gravity) => {
            put(buf, display::NO_GRAVITY, *no_gravity, version);
        }
        EntityDataEntry::InterpolationStartDelay(ticks) => put(
            buf,
            display::TRANSFORMATION_INTERPOLATION_START_DELTA_TICKS,
            VarInt(*ticks),
            version,
        ),
        EntityDataEntry::InterpolationDuration(ticks) => put(
            buf,
            display::TRANSFORMATION_INTERPOLATION_DURATION,
            VarInt(*ticks),
            version,
        ),
        EntityDataEntry::TeleportDuration(ticks) => put(
            buf,
            display::POS_ROT_INTERPOLATION_DURATION,
            VarInt(*ticks),
            version,
        ),
        EntityDataEntry::Translation((x, y, z)) => {
            put(buf, display::TRANSLATION, Vector3::new(*x, *y, *z), version);
        }
        EntityDataEntry::Scale((x, y, z)) => {
            put(buf, display::SCALE, Vector3::new(*x, *y, *z), version);
        }
        EntityDataEntry::LeftRotation((x, y, z, w)) => {
            put(buf, display::LEFT_ROTATION, [*x, *y, *z, *w], version);
        }
        EntityDataEntry::RightRotation((x, y, z, w)) => {
            put(buf, display::RIGHT_ROTATION, [*x, *y, *z, *w], version);
        }
        EntityDataEntry::Billboard(mode) => put(buf, display::BILLBOARD, *mode, version),
        EntityDataEntry::BrightnessOverride(brightness) => {
            put(buf, display::BRIGHTNESS, VarInt(*brightness), version);
        }
        EntityDataEntry::ViewRange(range) => put(buf, display::VIEW_RANGE, *range, version),
        EntityDataEntry::ShadowRadius(radius) => {
            put(buf, display::SHADOW_RADIUS, *radius, version);
        }
        EntityDataEntry::ShadowStrength(strength) => {
            put(buf, display::SHADOW_STRENGTH, *strength, version);
        }
        EntityDataEntry::Width(width) => put(buf, display::WIDTH, *width, version),
        EntityDataEntry::Height(height) => put(buf, display::HEIGHT, *height, version),
        EntityDataEntry::GlowColorOverride(color) => {
            put(buf, display::GLOW_COLOR_OVERRIDE, VarInt(*color), version);
        }
        EntityDataEntry::BlockState(state) => {
            put(buf, block_display::BLOCK_STATE, VarInt(*state), version);
        }
        EntityDataEntry::Item(item) => {
            let item = match item {
                Some(tree) => match parse_item(tree) {
                    Some(item) => Some(item),
                    None => return,
                },
                None => None,
            };
            put(
                buf,
                item_display::ITEM,
                ItemStackSerializer::from(item),
                version,
            );
        }
        EntityDataEntry::ItemDisplayTransform(mode) => {
            put(buf, item_display::ITEM_DISPLAY, *mode, version);
        }
        EntityDataEntry::Text(json) => {
            if let Some(text) = parse_text(json) {
                put(buf, text_display::TEXT, text, version);
            }
        }
        EntityDataEntry::LineWidth(width) => {
            put(buf, text_display::LINE_WIDTH, VarInt(*width), version);
        }
        EntityDataEntry::BackgroundColor(color) => {
            put(buf, text_display::BACKGROUND, VarInt(*color), version);
        }
        EntityDataEntry::TextOpacity(opacity) => {
            put(buf, text_display::TEXT_OPACITY, *opacity, version);
        }
        EntityDataEntry::TextStyleFlags(flags) => {
            put(buf, text_display::TEXT_DISPLAY_FLAGS, *flags, version);
        }
    }
}

/// The `set_entity_data` packet for these entries, written for `version`.
#[must_use]
pub fn serialize(data: &CSetEntityData, version: JavaMinecraftVersion) -> Option<Bytes> {
    let mut metadata = Vec::new();
    for entry in &data.entries {
        write_entry(&mut metadata, entry, version);
    }
    metadata.push(255);
    let packet = CSetEntityMetadata::new(VarInt(data.entity_id), metadata.into_boxed_slice());
    let mut buf = Vec::new();
    pumpkin_core::net::java::JavaClient::write_packet_for_version(&packet, version, &mut buf)
        .ok()?;
    Some(buf.into())
}
