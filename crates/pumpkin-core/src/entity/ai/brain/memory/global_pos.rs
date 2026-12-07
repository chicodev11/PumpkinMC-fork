use std::fmt;
use std::sync::{Mutex, OnceLock, PoisonError};

use pumpkin_data::dimension::Dimension;
use pumpkin_util::math::position::BlockPos;
use rustc_hash::FxHashSet;

use crate::world::World;

/// Vanilla `GlobalPos`: a position in a level.
///
/// Keyed like vanilla's `ResourceKey<Level>` by the level key (`minecraft:overworld`, or
/// `minecraft:<name>` for a plugin world), so two worlds of the same dimension type stay apart.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlobalPos {
    pub level: &'static str,
    pub pos: BlockPos,
}

/// Interns level keys so `GlobalPos` stays `Copy`; there are only a few worlds.
#[must_use]
pub fn intern_level_key(key: &str) -> &'static str {
    static KEYS: OnceLock<Mutex<FxHashSet<&'static str>>> = OnceLock::new();
    let mut keys = KEYS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(existing) = keys.get(key) {
        return existing;
    }
    let leaked: &'static str = Box::leak(key.to_owned().into_boxed_str());
    keys.insert(leaked);
    leaked
}

impl GlobalPos {
    /// A position in the default world of `dimension`.
    #[must_use]
    pub const fn new(dimension: &'static Dimension, pos: BlockPos) -> Self {
        Self {
            level: dimension.minecraft_name,
            pos,
        }
    }

    /// A position in `world`.
    #[must_use]
    pub fn at(world: &World, pos: BlockPos) -> Self {
        Self {
            level: world.level_key(),
            pos,
        }
    }

    /// Whether this position is in `world` (vanilla `globalPos.dimension() == level.dimension()`).
    #[must_use]
    pub fn is_in(&self, world: &World) -> bool {
        self.level == world.level_key()
    }

    #[must_use]
    pub fn is_close_enough(&self, world: &World, pos: BlockPos, max_distance: u32) -> bool {
        self.is_in(world) && self.is_within(pos, max_distance)
    }

    /// The chessboard distance check of `isCloseEnough`, inclusive.
    #[must_use]
    pub const fn is_within(&self, pos: BlockPos, max_distance: u32) -> bool {
        let dx = self.pos.0.x.abs_diff(pos.0.x);
        let dy = self.pos.0.y.abs_diff(pos.0.y);
        let dz = self.pos.0.z.abs_diff(pos.0.z);
        let max = if dx > dy { dx } else { dy };
        let max = if max > dz { max } else { dz };
        max <= max_distance
    }
}

impl fmt::Debug for GlobalPos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:?}", self.level, self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_enough_uses_inclusive_chessboard_distance() {
        let pos = GlobalPos::new(&Dimension::OVERWORLD, BlockPos::new(0, 64, 0));
        assert!(pos.is_within(BlockPos::new(1024, 1088, -1024), 1024));
        assert!(!pos.is_within(BlockPos::new(1025, 64, 0), 1024));
        assert_ne!(
            pos,
            GlobalPos::new(&Dimension::THE_NETHER, BlockPos::new(0, 64, 0))
        );
        assert_ne!(
            pos,
            GlobalPos {
                level: intern_level_key("minecraft:arena"),
                pos: BlockPos::new(0, 64, 0)
            }
        );
        assert!(std::ptr::eq(
            intern_level_key("minecraft:arena"),
            intern_level_key("minecraft:arena")
        ));
    }
}
