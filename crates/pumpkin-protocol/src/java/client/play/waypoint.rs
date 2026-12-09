use std::io::Write;

use crate::ser::NetworkWriteExt;
use crate::{ClientPacket, VarInt, WritingError};
use pumpkin_data::packet::clientbound::play::WAYPOINT;
use pumpkin_macros::java_packet;
use pumpkin_util::version::JavaMinecraftVersion;
use uuid::Uuid;

/// `ClientboundTrackedWaypointPacket.Operation`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum WaypointOperation {
    Track = 0,
    Untrack = 1,
    Update = 2,
}

/// `TrackedWaypoint.Type` and its contents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WaypointTarget {
    Empty,
    /// `Vec3iWaypoint`: three var ints.
    Position {
        x: i32,
        y: i32,
        z: i32,
    },
    /// `ChunkWaypoint`: two var ints.
    Chunk {
        x: i32,
        z: i32,
    },
    /// `AzimuthWaypoint`: a float.
    Azimuth(f32),
}

/// `Waypoint.Icon`: a waypoint style asset id and an optional RGB colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaypointIcon<'a> {
    pub style: &'a str,
    pub color: Option<i32>,
}

impl WaypointIcon<'_> {
    /// `Waypoint.Icon.NULL`: the default style, no colour.
    pub const NULL: WaypointIcon<'static> = WaypointIcon {
        style: "minecraft:default",
        color: None,
    };
}

/// `TrackedWaypoint` identified by an entity UUID.
#[derive(Clone, Debug)]
pub struct TrackedWaypoint<'a> {
    pub identifier: Uuid,
    pub icon: WaypointIcon<'a>,
    pub target: WaypointTarget,
}

/// Syncs tracked waypoints (`ClientboundTrackedWaypointPacket`) to client.
#[java_packet(WAYPOINT)]
pub struct CWaypoint<'a> {
    pub operation: WaypointOperation,
    pub waypoint: TrackedWaypoint<'a>,
}

impl<'a> CWaypoint<'a> {
    #[must_use]
    pub const fn new(operation: WaypointOperation, waypoint: TrackedWaypoint<'a>) -> Self {
        Self {
            operation,
            waypoint,
        }
    }

    /// `removeWaypoint`
    #[must_use]
    pub const fn remove(identifier: Uuid) -> Self {
        Self::new(
            WaypointOperation::Untrack,
            TrackedWaypoint {
                identifier,
                icon: WaypointIcon::NULL,
                target: WaypointTarget::Empty,
            },
        )
    }

    /// `addWaypointPosition` / `addWaypointChunk` / `addWaypointAzimuth`
    #[must_use]
    pub const fn add(identifier: Uuid, icon: WaypointIcon<'a>, target: WaypointTarget) -> Self {
        Self::new(
            WaypointOperation::Track,
            TrackedWaypoint {
                identifier,
                icon,
                target,
            },
        )
    }

    /// `updateWaypointPosition` / `updateWaypointChunk` / `updateWaypointAzimuth`
    #[must_use]
    pub const fn update(identifier: Uuid, icon: WaypointIcon<'a>, target: WaypointTarget) -> Self {
        Self::new(
            WaypointOperation::Update,
            TrackedWaypoint {
                identifier,
                icon,
                target,
            },
        )
    }
}

impl ClientPacket for CWaypoint<'_> {
    fn write_packet_data(
        &self,
        mut write: impl Write,
        _version: &JavaMinecraftVersion,
    ) -> Result<(), WritingError> {
        write.write_var_int(&VarInt(self.operation as i32))?;
        // `FriendlyByteBuf.writeEither`: true, then the UUID (left side).
        write.write_bool(true)?;
        write.write_uuid(&self.waypoint.identifier)?;
        // `Waypoint.Icon.STREAM_CODEC`: style key, then `optional(RGB_COLOR)` (three bytes).
        let style = self.waypoint.icon.style;
        if style.contains(':') {
            write.write_string(style)?;
        } else {
            write.write_string(&format!("minecraft:{style}"))?;
        }
        if let Some(color) = self.waypoint.icon.color {
            write.write_bool(true)?;
            let [_, red, green, blue] = color.to_be_bytes();
            write.write_u8(red)?;
            write.write_u8(green)?;
            write.write_u8(blue)?;
        } else {
            write.write_bool(false)?;
        }
        match self.waypoint.target {
            WaypointTarget::Empty => write.write_var_int(&VarInt(0))?,
            WaypointTarget::Position { x, y, z } => {
                write.write_var_int(&VarInt(1))?;
                write.write_var_int(&VarInt(x))?;
                write.write_var_int(&VarInt(y))?;
                write.write_var_int(&VarInt(z))?;
            }
            WaypointTarget::Chunk { x, z } => {
                write.write_var_int(&VarInt(2))?;
                write.write_var_int(&VarInt(x))?;
                write.write_var_int(&VarInt(z))?;
            }
            WaypointTarget::Azimuth(angle) => {
                write.write_var_int(&VarInt(3))?;
                write.write_f32_be(angle)?;
            }
        }
        Ok(())
    }
}
