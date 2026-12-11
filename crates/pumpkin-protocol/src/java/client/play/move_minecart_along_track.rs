use pumpkin_data::packet::clientbound::play::MOVE_MINECART_ALONG_TRACK;
use pumpkin_macros::java_packet;

use crate::{ClientPacket, codec::var_int::VarInt, ser::NetworkWriteExt};
use pumpkin_util::{
    math::{pack_degrees, vector3::Vector3},
    version::JavaMinecraftVersion,
};

/// A point of a cart's path, with its share of the interpolation time as `weight`.
#[derive(Debug, Clone)]
pub struct MinecartStep {
    pub position: Vector3<f64>,
    pub movement: Vector3<f64>,
    pub yaw: f32,
    pub pitch: f32,
    pub weight: f32,
}

#[java_packet(MOVE_MINECART_ALONG_TRACK)]
pub struct CMoveMinecartAlongTrack<'a> {
    pub entity_id: VarInt,
    pub steps: &'a [MinecartStep],
}

impl<'a> CMoveMinecartAlongTrack<'a> {
    #[must_use]
    pub const fn new(entity_id: VarInt, steps: &'a [MinecartStep]) -> Self {
        Self { entity_id, steps }
    }
}

impl ClientPacket for CMoveMinecartAlongTrack<'_> {
    fn write_packet_data(
        &self,
        mut write: impl std::io::Write,
        _version: &JavaMinecraftVersion,
    ) -> Result<(), crate::ser::WritingError> {
        write.write_var_int(&self.entity_id)?;
        write.write_var_int(&VarInt(self.steps.len() as i32))?;
        for step in self.steps {
            write.write_f64_be(step.position.x)?;
            write.write_f64_be(step.position.y)?;
            write.write_f64_be(step.position.z)?;
            write.write_f64_be(step.movement.x)?;
            write.write_f64_be(step.movement.y)?;
            write.write_f64_be(step.movement.z)?;
            write.write_u8(pack_degrees(step.yaw))?;
            write.write_u8(pack_degrees(step.pitch))?;
            write.write_f32_be(step.weight)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_carry_packed_rotations() {
        let steps = [MinecartStep {
            position: Vector3::new(1.0, 2.0, 3.0),
            movement: Vector3::new(0.5, 0.0, 0.0),
            yaw: 90.0,
            pitch: -45.0,
            weight: 1.0,
        }];
        let mut data = Vec::new();
        CMoveMinecartAlongTrack::new(VarInt(7), &steps)
            .write_packet_data(&mut data, &JavaMinecraftVersion::V_26_4)
            .unwrap();
        // Entity id and count, two vectors, two rotation bytes and the weight.
        assert_eq!(data.len(), 2 + 48 + 2 + 4);
        assert_eq!(data[..2], [7, 1]);
        assert_eq!(data[50..52], [64, 224]);
        assert_eq!(data[52..], 1.0f32.to_be_bytes());
    }
}
