use std::sync::atomic::{AtomicI32, Ordering};

use pumpkin_protocol::java::client::play::{
    CInitializeWorldBorder, CSetBorderCenter, CSetBorderLerpSize, CSetBorderSize,
    CSetBorderWarningDelay, CSetBorderWarningDistance,
};
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world_info::data_files::WorldBorderData;

use crate::net::java::JavaClient;

use super::World;

/// Vanilla `WorldBorder.MAX_SIZE`.
pub const MAX_SIZE: f64 = 5.999_996_8E7;

/// Vanilla `max-world-size`, the `absoluteMaxSize` of every world.
static ABSOLUTE_MAX_SIZE: AtomicI32 = AtomicI32::new(29_999_984);

/// Vanilla `WorldBorder.setAbsoluteMaxSize`, with the range of the server property.
pub fn set_absolute_max_size(size: i32) {
    ABSOLUTE_MAX_SIZE.store(size.clamp(1, 29_999_984), Ordering::Relaxed);
}

/// Vanilla `WorldBorder.MovingBorderExtent`: a size transition counted in game ticks.
#[derive(Clone, Copy, Debug)]
struct MovingExtent {
    from: f64,
    to: f64,
    duration: f64,
    /// Ticks left (`lerpProgress`).
    remaining: i64,
}

impl MovingExtent {
    /// `calculateSize`.
    fn size(&self) -> f64 {
        let progress = (self.duration - self.remaining as f64) / self.duration;
        if progress < 1.0 {
            self.from + progress * (self.to - self.from)
        } else {
            self.to
        }
    }
}

pub struct Worldborder {
    pub center_x: f64,
    pub center_z: f64,
    /// `absoluteMaxSize`: the bounds never reach past this distance from 0.
    pub portal_teleport_boundary: i32,
    pub warning_blocks: i32,
    pub warning_time: i32,
    pub damage_per_block: f32,
    pub buffer: f32,
    size: f64,
    previous_size: f64,
    lerp: Option<MovingExtent>,
}

impl Worldborder {
    #[must_use]
    pub fn new(x: f64, z: f64, diameter: f64, warning_blocks: i32, warning_time: i32) -> Self {
        Self {
            center_x: x,
            center_z: z,
            portal_teleport_boundary: ABSOLUTE_MAX_SIZE.load(Ordering::Relaxed),
            warning_blocks,
            warning_time,
            damage_per_block: 0.2,
            buffer: 5.0,
            size: diameter,
            previous_size: diameter,
            lerp: None,
        }
    }

    /// Vanilla `WorldBorder.Settings.DEFAULT`.
    #[must_use]
    pub fn vanilla_default() -> Self {
        Self::new(0.0, 0.0, MAX_SIZE, 5, 300)
    }

    /// Builds the border from its saved data (vanilla `applyInitialSettings`): an interrupted
    /// transition resumes from the saved size over the saved remaining ticks.
    #[must_use]
    pub fn from_data(data: &WorldBorderData) -> Self {
        let mut border = Self::new(
            data.center_x,
            data.center_z,
            data.size,
            data.warning_blocks,
            data.warning_time,
        );
        border.damage_per_block = data.damage_per_block as f32;
        border.buffer = data.safe_zone as f32;
        if data.lerp_time > 0 {
            border.start_lerp(data.size, data.lerp_target, data.lerp_time);
        }
        border
    }

    /// Vanilla `WorldBorder.Settings(WorldBorder)`, the saved form.
    #[must_use]
    pub fn to_data(&self) -> WorldBorderData {
        WorldBorderData {
            center_x: self.center_x,
            center_z: self.center_z,
            damage_per_block: f64::from(self.damage_per_block),
            safe_zone: f64::from(self.buffer),
            warning_blocks: self.warning_blocks,
            warning_time: self.warning_time,
            size: self.size,
            lerp_time: self.lerp_time(),
            lerp_target: self.lerp_target(),
            data_version: 0,
        }
    }

    /// Vanilla `getSize`: the size this tick.
    #[must_use]
    pub const fn size(&self) -> f64 {
        self.size
    }

    /// Vanilla `getLerpTarget`.
    #[must_use]
    pub fn lerp_target(&self) -> f64 {
        self.lerp.map_or(self.size, |lerp| lerp.to)
    }

    /// Vanilla `getLerpTime`: ticks left in the running transition.
    #[must_use]
    pub fn lerp_time(&self) -> i64 {
        self.lerp.map_or(0, |lerp| lerp.remaining)
    }

    fn start_lerp(&mut self, from: f64, to: f64, ticks: i64) {
        if (from - to).abs() < f64::EPSILON || ticks <= 0 {
            self.lerp = None;
            self.size = to;
            self.previous_size = to;
            return;
        }
        let lerp = MovingExtent {
            from,
            to,
            duration: ticks as f64,
            remaining: ticks,
        };
        self.size = lerp.size();
        self.previous_size = self.size;
        self.lerp = Some(lerp);
    }

    /// Vanilla `WorldBorder.tick` (`MovingBorderExtent.update`).
    pub fn tick(&mut self) {
        let Some(lerp) = self.lerp.as_mut() else {
            self.previous_size = self.size;
            return;
        };
        lerp.remaining -= 1;
        self.previous_size = self.size;
        self.size = lerp.size();
        if lerp.remaining <= 0 {
            let to = lerp.to;
            self.lerp = None;
            self.size = to;
        }
    }

    pub fn init_client(&self, client: &JavaClient) {
        if let Ok(data) = client.serialize_packet(&self.initialize_packet()) {
            client.try_enqueue_packet(data);
        }
    }

    /// Vanilla `ClientboundInitializeBorderPacket(WorldBorder)`.
    fn initialize_packet(&self) -> CInitializeWorldBorder {
        CInitializeWorldBorder::new(
            self.center_x,
            self.center_z,
            self.size,
            self.lerp_target(),
            self.lerp_time().into(),
            self.portal_teleport_boundary.into(),
            self.warning_blocks.into(),
            self.warning_time.into(),
        )
    }

    pub fn set_center(&mut self, world: &World, x: f64, z: f64) {
        self.center_x = x;
        self.center_z = z;

        world.broadcast_packet_all(&CSetBorderCenter::new(self.center_x, self.center_z));
    }

    /// Vanilla `setSize` (no ticks) or `lerpSizeBetween(getSize(), diameter, ticks)`.
    pub fn set_diameter(&mut self, world: &World, diameter: f64, ticks: Option<i64>) {
        if let Some(ticks) = ticks.filter(|ticks| *ticks > 0) {
            self.start_lerp(self.size, diameter, ticks);
            world.broadcast_packet_all(&CSetBorderLerpSize::new(
                self.size,
                self.lerp_target(),
                self.lerp_time().into(),
            ));
        } else {
            self.start_lerp(diameter, diameter, 0);
            world.broadcast_packet_all(&CSetBorderSize::new(self.size));
        }
    }

    pub fn add_diameter(&mut self, world: &World, offset: f64, ticks: Option<i64>) {
        self.set_diameter(world, self.lerp_target() + offset, ticks);
    }

    pub fn set_warning_delay(&mut self, world: &World, delay: i32) {
        self.warning_time = delay;

        world.broadcast_packet_all(&CSetBorderWarningDelay::new(self.warning_time.into()));
    }

    pub fn set_warning_distance(&mut self, world: &World, distance: i32) {
        self.warning_blocks = distance;

        world.broadcast_packet_all(&CSetBorderWarningDistance::new(self.warning_blocks.into()));
    }

    pub const fn set_damage_buffer(&mut self, buffer: f32) {
        self.buffer = buffer;
    }

    pub const fn set_damage_per_block(&mut self, damage: f32) {
        self.damage_per_block = damage;
    }

    /// Back to vanilla `WorldBorder.Settings.DEFAULT`.
    pub fn reset(&mut self, world: &World) {
        *self = Self::vanilla_default();
        world.broadcast_packet_all(&self.initialize_packet());
    }

    /// Vanilla `getMinX()` etc.: the previous tick's size (partial tick 0), clamped to
    /// `absoluteMaxSize`.
    fn bound(&self, center: f64, sign: f64) -> f64 {
        let max = f64::from(self.portal_teleport_boundary);
        (center + sign * self.previous_size / 2.0).clamp(-max, max)
    }

    #[must_use]
    pub fn min_x(&self) -> f64 {
        self.bound(self.center_x, -1.0)
    }

    #[must_use]
    pub fn max_x(&self) -> f64 {
        self.bound(self.center_x, 1.0)
    }

    #[must_use]
    pub fn min_z(&self) -> f64 {
        self.bound(self.center_z, -1.0)
    }

    #[must_use]
    pub fn max_z(&self) -> f64 {
        self.bound(self.center_z, 1.0)
    }

    #[must_use]
    pub fn get_distance_to_border(&self, x: f64, z: f64) -> f64 {
        let from_west = x - self.min_x();
        let from_east = self.max_x() - x;
        let from_north = z - self.min_z();
        let from_south = self.max_z() - z;
        from_west.min(from_east).min(from_north).min(from_south)
    }

    /// Pulls `x` and `z` just inside the border.
    #[must_use]
    pub fn clamp_to_bounds(&self, position: Vector3<f64>) -> Vector3<f64> {
        let inset = f64::from(1.0e-5f32);
        Vector3::new(
            position.x.clamp(self.min_x(), self.max_x() - inset),
            position.y,
            position.z.clamp(self.min_z(), self.max_z() - inset),
        )
    }

    #[must_use]
    pub fn is_within_bounds(&self, x: f64, z: f64, margin: f64) -> bool {
        x >= self.min_x() - margin
            && x < self.max_x() + margin
            && z >= self.min_z() - margin
            && z < self.max_z() + margin
    }

    /// Vanilla `WorldBorder.isWithinBounds(AABB)`.
    #[must_use]
    /// The whole box is inside, both corners checked like vanilla.
    pub fn is_within_bounds_box(&self, bounding_box: &BoundingBox) -> bool {
        let inset = f64::from(1.0e-5f32);
        self.is_within_bounds(bounding_box.min.x, bounding_box.min.z, 0.0)
            && self.is_within_bounds(bounding_box.max.x - inset, bounding_box.max.z - inset, 0.0)
    }

    #[must_use]
    pub fn is_inside_close_to_border(&self, x: f64, z: f64, bounding_box: &BoundingBox) -> bool {
        let size = (bounding_box.max.x - bounding_box.min.x)
            .abs()
            .max((bounding_box.max.z - bounding_box.min.z).abs())
            .max(1.0);
        self.get_distance_to_border(x, z) < size * 2.0 && self.is_within_bounds(x, z, size)
    }

    #[must_use]
    pub fn collision_shape_contains(&self, bounding_box: &BoundingBox) -> bool {
        let min_x = self.min_x().floor();
        let max_x = self.max_x().ceil();
        let min_z = self.min_z().floor();
        let max_z = self.max_z().ceil();
        bounding_box.min.x >= min_x
            && bounding_box.max.x <= max_x
            && bounding_box.min.z >= min_z
            && bounding_box.max.z <= max_z
    }

    #[must_use]
    pub fn contains(&self, x: f64, z: f64) -> bool {
        self.is_within_bounds(x, z, 0.0)
    }

    /// Vanilla `isWithinBounds(BlockPos)`: only the block's lower corner counts.
    #[must_use]
    pub fn contains_block(&self, x: i32, z: i32) -> bool {
        self.contains(f64::from(x), f64::from(z))
    }

    #[must_use]
    pub fn clamp_block(&self, x: i32, z: i32) -> (i32, i32) {
        // A border narrower than one block spans no block boundary, leaving `max`
        // below `min`. `Ord::clamp` panics on an inverted range, so collapse the
        // range onto the single block that holds the centre instead.
        let min_x = self.min_x().floor() as i32;
        let inset = f64::from(1.0e-5f32);
        let max_x = ((self.max_x() - inset).floor() as i32).max(min_x);
        let min_z = self.min_z().floor() as i32;
        let max_z = ((self.max_z() - inset).floor() as i32).max(min_z);
        (x.clamp(min_x, max_x), z.clamp(min_z, max_z))
    }

    /// Clamps a position into the border on the horizontal axes.
    #[must_use]
    pub fn clamp_to_bound(&self, x: f64, z: f64) -> (f64, f64) {
        // Unlike `f64::clamp`, an inverted range does not panic.
        let clamp = |value: f64, min: f64, max: f64| if value < min { min } else { value.min(max) };
        let margin = f64::from(1.0E-5f32);
        (
            clamp(x, self.min_x(), self.max_x() - margin),
            clamp(z, self.min_z(), self.max_z() - margin),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Worldborder;

    fn centered_border(diameter: f64) -> Worldborder {
        Worldborder::new(0.0, 0.0, diameter, 5, 300)
    }

    /// `find_safe_location` only falls through to the `clamp_block` fallback
    /// because a zero-width border rejects every candidate it scans: `contains`
    /// reduces to `x >= center && x < center`, which no coordinate satisfies.
    #[test]
    fn a_zero_width_border_contains_no_block() {
        let border = centered_border(0.0);

        assert!(!border.contains_block(0, 0));
        assert!(
            (-32..=32).all(|x| (-32..=32).all(|z| !border.contains_block(x, z))),
            "a zero-width border should contain no block in the portal search area"
        );
    }

    /// `/worldborder set 0` is accepted, because the command's consumer is
    /// `BoundedNumArgumentConsumer::new().min(0.0)` and that bound is inclusive.
    #[test]
    fn clamp_block_handles_a_zero_width_border() {
        let border = centered_border(0.0);

        assert_eq!(border.clamp_block(0, 0), (0, 0));
        assert_eq!(border.clamp_block(100, -100), (0, 0));
    }

    /// A centre off the block grid puts both edges inside the same block, so the
    /// border spans no block boundary even though its diameter is not zero.
    #[test]
    fn clamp_block_handles_a_border_narrower_than_one_block() {
        let border = Worldborder::new(0.5, 0.5, 0.5, 5, 300);

        assert_eq!(border.clamp_block(100, -100), (0, 0));
    }

    #[test]
    fn clamp_block_still_clamps_a_normal_border() {
        let border = centered_border(10.0);

        assert_eq!(border.clamp_block(100, 100), (4, 4));
        assert_eq!(border.clamp_block(-100, -100), (-5, -5));
        assert_eq!(border.clamp_block(2, -3), (2, -3));
        assert!(border.contains_block(4, 4));
        assert!(!border.contains_block(5, 4));
        // An edge inside a block leaves that block in the border.
        assert_eq!(centered_border(9.0).clamp_block(100, 100), (4, 4));
    }

    #[test]
    fn a_transition_moves_one_step_per_tick_and_bounds_trail_a_tick() {
        let mut border = centered_border(100.0);
        border.start_lerp(100.0, 80.0, 4);
        assert_eq!(border.size(), 100.0);
        assert_eq!(border.lerp_time(), 4);

        border.tick();
        assert_eq!(border.size(), 95.0);
        // Bounds use the previous tick's size, like vanilla's partial tick 0.
        assert_eq!(border.max_x(), 50.0);

        for _ in 0..3 {
            border.tick();
        }
        assert_eq!(border.size(), 80.0);
        assert_eq!(border.lerp_time(), 0);
        border.tick();
        assert_eq!(border.max_x(), 40.0);
    }

    /// Vanilla `WorldBorder.isWithinBounds(AABB)`: a box straddling the edge is outside.
    #[test]
    fn a_box_must_be_wholly_inside_the_border() {
        use pumpkin_util::math::boundingbox::BoundingBox;
        let border = centered_border(100.0);
        let inside = BoundingBox::new_array([48.0, 0.0, 0.0], [49.0, 2.0, 1.0]);
        let straddling = BoundingBox::new_array([49.7, 0.0, 0.0], [50.3, 2.0, 0.6]);
        let touching = BoundingBox::new_array([49.4, 0.0, 0.0], [50.0, 2.0, 0.6]);
        assert!(border.is_within_bounds_box(&inside));
        assert!(!border.is_within_bounds_box(&straddling));
        assert!(border.is_within_bounds_box(&touching));
    }

    #[test]
    fn saved_data_resumes_an_interrupted_transition() {
        let mut border = centered_border(100.0);
        border.start_lerp(100.0, 20.0, 10);
        border.tick();
        let restored = Worldborder::from_data(&border.to_data());
        assert_eq!(restored.size(), border.size());
        assert_eq!(restored.lerp_target(), 20.0);
        assert_eq!(restored.lerp_time(), 9);
    }
}
