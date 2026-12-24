//! Vanilla `ServerWaypointManager` and `WaypointTransmitter`: the locator bar.
//!
//! Living entities with a `waypoint_transmit_range` are waypoints; players with a
//! `waypoint_receive_range` see them on the locator bar as a block position, a chunk or, past
//! 332 blocks, a direction. Vanilla updates connections whenever a position is set
//! (`Entity.setPosRaw`); here they are updated once per tick after entities moved, which sends
//! the same packets.

use std::sync::Arc;

use pumpkin_data::attributes::Attributes;
use pumpkin_protocol::java::client::play::{CWaypoint, WaypointIcon, WaypointTarget};
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use rustc_hash::FxHashMap;
use uuid::Uuid;

use crate::entity::EntityBase;
use crate::entity::player::Player;

use super::World;

/// `WaypointTransmitter.REALLY_FAR_DISTANCE`
const REALLY_FAR_DISTANCE: f32 = 332.0;
/// `WaypointStyleAssets.DEFAULT`
pub const DEFAULT_STYLE: &str = "minecraft:default";

/// `Waypoint.Icon` of a living entity (`LivingEntity.locatorBarIcon`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocatorBarIcon {
    pub style: String,
    pub color: Option<i32>,
}

impl Default for LocatorBarIcon {
    fn default() -> Self {
        Self {
            style: DEFAULT_STYLE.to_string(),
            color: None,
        }
    }
}

impl LocatorBarIcon {
    /// `Waypoint.Icon.hasData`
    #[must_use]
    pub fn has_data(&self) -> bool {
        self.style != DEFAULT_STYLE || self.color.is_some()
    }

    /// `Waypoint.Icon` codec (`locator_bar_icon`): `style` unless default, `color` if set.
    #[must_use]
    pub fn to_nbt(&self) -> pumpkin_nbt::compound::NbtCompound {
        let mut nbt = pumpkin_nbt::compound::NbtCompound::new();
        if self.style != DEFAULT_STYLE {
            nbt.put_string("style", self.style.clone());
        }
        if let Some(color) = self.color {
            nbt.put_int("color", color);
        }
        nbt
    }

    #[must_use]
    pub fn from_nbt(nbt: &pumpkin_nbt::compound::NbtCompound) -> Self {
        Self {
            style: nbt
                .get_string("style")
                .map_or_else(|| DEFAULT_STYLE.to_string(), ToString::to_string),
            color: nbt.get_int("color"),
        }
    }
}

/// `WaypointTransmitter.Connection` kinds and the last position each one sent.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// `EntityBlockConnection`
    Block(BlockPos),
    /// `EntityChunkConnection`
    Chunk(i32, i32),
    /// `EntityAzimuthConnection`
    Azimuth(f32),
}

struct Connection {
    source: Uuid,
    /// `Waypoint.Icon.cloneAndAssignStyle` at connection time.
    icon: LocatorBarIcon,
    kind: Kind,
}

impl Connection {
    fn icon(&self) -> WaypointIcon<'_> {
        WaypointIcon {
            style: &self.icon.style,
            color: self.icon.color,
        }
    }

    const fn target(&self) -> WaypointTarget {
        match self.kind {
            Kind::Block(pos) => WaypointTarget::Position {
                x: pos.0.x,
                y: pos.0.y,
                z: pos.0.z,
            },
            Kind::Chunk(x, z) => WaypointTarget::Chunk { x, z },
            Kind::Azimuth(angle) => WaypointTarget::Azimuth(angle),
        }
    }

    fn connect(&self, receiver: &Player) {
        receiver.try_send_client_packet(&CWaypoint::add(self.source, self.icon(), self.target()));
    }

    fn disconnect(&self, receiver: &Player) {
        receiver.try_send_client_packet(&CWaypoint::remove(self.source));
    }

    /// `Connection.update`: send only a change.
    fn update(&mut self, source: &dyn EntityBase, receiver: &Player) {
        let changed = match &mut self.kind {
            Kind::Block(last) => {
                let pos = source.get_entity().block_pos.load();
                (manhattan(pos, *last) > 0).then(|| *last = pos).is_some()
            }
            Kind::Chunk(x, z) => {
                let (cx, cz) = chunk_of(source);
                ((cx - *x).abs().max((cz - *z).abs()) > 0)
                    .then(|| (*x, *z) = (cx, cz))
                    .is_some()
            }
            Kind::Azimuth(last) => {
                let angle = azimuth(source, receiver);
                ((angle - *last).abs() > 0.008_726_646)
                    .then(|| *last = angle)
                    .is_some()
            }
        };
        if changed {
            receiver.try_send_client_packet(&CWaypoint::update(
                self.source,
                self.icon(),
                self.target(),
            ));
        }
    }

    /// `Connection.isBroken`
    fn is_broken(&self, source: &dyn EntityBase, receiver: &Player) -> bool {
        match self.kind {
            Kind::Block(last) => {
                manhattan(last, source.get_entity().block_pos.load()) > 1
                    || does_source_ignore_receiver(source, receiver)
            }
            Kind::Chunk(x, z) => {
                let (cx, cz) = chunk_of(source);
                (cx - x).abs().max((cz - z).abs()) > 1
                    || does_source_ignore_receiver(source, receiver)
                    || is_chunk_visible(x, z, receiver)
            }
            Kind::Azimuth(_) => {
                let (cx, cz) = chunk_of(source);
                does_source_ignore_receiver(source, receiver)
                    || is_chunk_visible(cx, cz, receiver)
                    || !is_really_far(source, receiver)
            }
        }
    }
}

const fn manhattan(a: BlockPos, b: BlockPos) -> i32 {
    (a.0.x - b.0.x).abs() + (a.0.y - b.0.y).abs() + (a.0.z - b.0.z).abs()
}

fn chunk_of(entity: &dyn EntityBase) -> (i32, i32) {
    let pos = entity.get_entity().block_pos.load();
    (pos.0.x >> 4, pos.0.z >> 4)
}

#[allow(clippy::cast_possible_truncation)]
fn distance(a: &dyn EntityBase, b: &dyn EntityBase) -> f32 {
    let delta = a.get_entity().pos.load() - b.get_entity().pos.load();
    delta.length() as f32
}

/// `EntityAzimuthConnection`: `atan2` of the receiver-to-source offset turned 90° clockwise.
#[allow(clippy::cast_possible_truncation)]
fn azimuth(source: &dyn EntityBase, receiver: &Player) -> f32 {
    let delta: Vector3<f64> = receiver.get_entity().pos.load() - source.get_entity().pos.load();
    // `Vec3.rotateClockwise90`: (-z, y, x)
    let (x, z) = (-delta.z, delta.x);
    z.atan2(x) as f32
}

fn attribute(entity: &dyn EntityBase, attribute: &Attributes) -> f64 {
    entity
        .get_living_entity()
        .map_or(0.0, |living| living.get_attribute_value(attribute))
}

/// `LivingEntity.isTransmittingWaypoint`
#[must_use]
pub fn is_transmitting(entity: &dyn EntityBase) -> bool {
    attribute(entity, &Attributes::WAYPOINT_TRANSMIT_RANGE) > 0.0
}

/// `ServerPlayer.isReceivingWaypoints`
#[must_use]
pub fn is_receiving(player: &Player) -> bool {
    player
        .living_entity
        .get_attribute_value(&Attributes::WAYPOINT_RECEIVE_RANGE)
        > 0.0
}

fn has_indirect_passenger(entity: &dyn EntityBase, id: i32) -> bool {
    let passengers = entity
        .get_entity()
        .passengers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    passengers.iter().any(|passenger| {
        passenger.get_entity().entity_id == id || has_indirect_passenger(passenger.as_ref(), id)
    })
}

/// `WaypointTransmitter.doesSourceIgnoreReceiver`
fn does_source_ignore_receiver(source: &dyn EntityBase, receiver: &Player) -> bool {
    if receiver.is_spectator() {
        return false;
    }
    if source.is_spectator() || has_indirect_passenger(source, receiver.entity_id()) {
        return true;
    }
    let range = attribute(source, &Attributes::WAYPOINT_TRANSMIT_RANGE).min(
        receiver
            .living_entity
            .get_attribute_value(&Attributes::WAYPOINT_RECEIVE_RANGE),
    );
    f64::from(distance(source, receiver)) >= range
}

/// `WaypointTransmitter.isChunkVisible`: `ChunkTrackingView.isInViewDistance`.
fn is_chunk_visible(x: i32, z: i32, receiver: &Player) -> bool {
    let view = receiver.watched_section.load();
    let dx = i64::from(((x - view.center.x).abs() - 1).max(0));
    let dz = i64::from(((z - view.center.y).abs() - 1).max(0));
    let distance = std::num::NonZeroI64::from(view.view_distance).get();
    dx * dx + dz * dz < distance * distance
}

/// `WaypointTransmitter.isReallyFar`
fn is_really_far(source: &dyn EntityBase, receiver: &Player) -> bool {
    distance(source, receiver) > REALLY_FAR_DISTANCE
}

/// `Waypoint.Icon.cloneAndAssignStyle`: no colour of its own takes the team colour (black
/// shown dark grey).
fn icon_for(source: &dyn EntityBase, world: &World) -> LocatorBarIcon {
    let Some(living) = source.get_living_entity() else {
        return LocatorBarIcon::default();
    };
    let mut icon = living
        .locator_bar_icon
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    if icon.color.is_none() {
        let name = source.get_player().map_or_else(
            || source.get_entity().entity_uuid.to_string(),
            |player| player.gameprofile.name.clone(),
        );
        let scoreboard = world
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        icon.color = scoreboard.get_entity_team(&name).and_then(|team| {
            use pumpkin_util::text::color::NamedColor;
            match team.color {
                // Pumpkin teams start white where vanilla has no colour.
                NamedColor::White => None,
                NamedColor::Black => Some(0x30_3030),
                color => {
                    let rgb = color.to_rgb();
                    Some(i32::from_be_bytes([0, rgb.red, rgb.green, rgb.blue]))
                }
            }
        });
    }
    icon
}

/// `LivingEntity.makeWaypointConnectionWith`
fn make_connection(
    source: &dyn EntityBase,
    receiver: &Player,
    world: &World,
) -> Option<Connection> {
    if source.get_entity().entity_id == receiver.entity_id()
        || does_source_ignore_receiver(source, receiver)
    {
        return None;
    }
    let icon = icon_for(source, world);
    let (cx, cz) = chunk_of(source);
    let kind = if is_really_far(source, receiver) {
        Kind::Azimuth(azimuth(source, receiver))
    } else if !is_chunk_visible(cx, cz, receiver) {
        Kind::Chunk(cx, cz)
    } else {
        Kind::Block(source.get_entity().block_pos.load())
    };
    Some(Connection {
        source: source.get_entity().entity_uuid,
        icon,
        kind,
    })
}

/// `ServerWaypointManager` of one world.
#[derive(Default)]
pub struct WaypointManager {
    /// Non-player living entities that transmit (players are read from the world each tick).
    transmitters: FxHashMap<i32, Arc<dyn EntityBase>>,
    /// Receivers seen last tick.
    players: FxHashMap<i32, Arc<Player>>,
    /// (receiver, transmitter) -> connection
    connections: FxHashMap<(i32, i32), Connection>,
}

impl WaypointManager {
    /// `trackWaypoint` for an entity that is not a player (players are found each tick).
    pub fn track(&mut self, entity: Arc<dyn EntityBase>) {
        if entity.get_player().is_none() {
            self.transmitters
                .insert(entity.get_entity().entity_id, entity);
        }
    }

    /// `untrackWaypoint`: every receiver drops it.
    pub fn untrack(&mut self, entity_id: i32) {
        self.transmitters.remove(&entity_id);
        let players = &self.players;
        self.connections.retain(|(receiver, source), connection| {
            if *source != entity_id {
                return true;
            }
            if let Some(player) = players.get(receiver) {
                connection.disconnect(player);
            }
            false
        });
    }

    /// `breakAllConnections` (`locator_bar` turned off).
    pub fn break_all_connections(&mut self) {
        for ((receiver, _), connection) in self.connections.drain() {
            if let Some(player) = self.players.get(&receiver) {
                connection.disconnect(player);
            }
        }
    }

    /// `transmitters` for `/waypoint list`: players and other entities.
    #[must_use]
    pub fn transmitters(&self, world: &World) -> Vec<Arc<dyn EntityBase>> {
        let mut all: Vec<Arc<dyn EntityBase>> = world
            .players
            .load()
            .iter()
            .filter(|player| is_transmitting(player.as_ref()))
            .map(|player| player.clone() as Arc<dyn EntityBase>)
            .collect();
        all.extend(self.transmitters.values().cloned());
        all
    }

    /// `removePlayer`: the receiver's connections go, and so does it as a transmitter.
    fn remove_player(&mut self, player_id: i32) {
        if let Some(player) = self.players.remove(&player_id) {
            self.connections.retain(|(receiver, _), connection| {
                if *receiver != player_id {
                    return true;
                }
                connection.disconnect(&player);
                false
            });
        }
        self.untrack(player_id);
    }

    /// One pass of `updateWaypoint` / `updatePlayer`: existing connections update (or are
    /// remade when broken), missing ones are made.
    pub fn tick(&mut self, world: &World) {
        let enabled = world.level_info.load().game_rules.locator_bar;
        let current: FxHashMap<i32, Arc<Player>> = world
            .players
            .load()
            .iter()
            .filter(|player| is_receiving(player) && !player.get_entity().is_removed())
            .map(|player| (player.entity_id(), player.clone()))
            .collect();
        let gone: Vec<i32> = self
            .players
            .keys()
            .filter(|id| !current.contains_key(id))
            .copied()
            .collect();
        for id in gone {
            self.remove_player(id);
        }
        let dead: Vec<i32> = self
            .transmitters
            .iter()
            .filter(|(_, entity)| {
                let base = entity.get_entity();
                base.is_removed()
                    || !std::ptr::eq(base.world.load().as_ref(), world)
                    || !is_transmitting(entity.as_ref())
            })
            .map(|(id, _)| *id)
            .collect();
        for id in dead {
            self.untrack(id);
        }
        // Players that stopped transmitting.
        let silent: Vec<i32> = self
            .connections
            .keys()
            .map(|(_, source)| *source)
            .filter(|source| {
                !self.transmitters.contains_key(source)
                    && current
                        .get(source)
                        .is_none_or(|player| !is_transmitting(player.as_ref()))
            })
            .collect();
        for id in silent {
            self.untrack(id);
        }
        self.players = current;
        if !enabled {
            return;
        }
        let mut sources: Vec<Arc<dyn EntityBase>> = self
            .players
            .values()
            .filter(|player| is_transmitting(player.as_ref()))
            .map(|player| player.clone() as Arc<dyn EntityBase>)
            .collect();
        sources.extend(self.transmitters.values().cloned());
        // Vanilla `remakeConnections` when a player's team changes.
        let player_icons: FxHashMap<i32, LocatorBarIcon> = sources
            .iter()
            .filter(|source| source.get_player().is_some())
            .map(|source| {
                (
                    source.get_entity().entity_id,
                    icon_for(source.as_ref(), world),
                )
            })
            .collect();
        for receiver in self.players.values() {
            for source in &sources {
                let source_id = source.get_entity().entity_id;
                if source_id == receiver.entity_id() {
                    continue;
                }
                let key = (receiver.entity_id(), source_id);
                if let Some(connection) = self.connections.get_mut(&key) {
                    // `updateConnection`
                    let is_same_icon = player_icons
                        .get(&source_id)
                        .is_none_or(|icon| *icon == connection.icon);
                    if is_same_icon && !connection.is_broken(source.as_ref(), receiver) {
                        connection.update(source.as_ref(), receiver);
                        continue;
                    }
                    if let Some(new) = make_connection(source.as_ref(), receiver, world) {
                        new.connect(receiver);
                        *connection = new;
                    } else {
                        connection.disconnect(receiver);
                        self.connections.remove(&key);
                    }
                } else if let Some(new) = make_connection(source.as_ref(), receiver, world) {
                    // `createConnection`
                    new.connect(receiver);
                    self.connections.insert(key, new);
                }
            }
        }
    }
}
