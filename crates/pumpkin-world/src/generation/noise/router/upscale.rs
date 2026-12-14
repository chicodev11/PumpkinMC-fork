//! Vanilla `UpscaleFunction` for every mode (`Upscaler`, `PolymorphicUpscaler`,
//! `UpscaleFunction.Axis.planUpsample`, `NearestNeighborSampler`).
//!
//! Vanilla's own data only uses
//! `interpolate_linear`, which keeps its specialised path in `chunk_density_function`; this
//! module serves data packs that pick another mode.

use pumpkin_data::noise_router::UpscaleMode;

use super::density_volume::DensityVolume;

/// Vanilla `UpscaleFunction.Mode` parameters.
#[must_use]
pub const fn samples_before(mode: UpscaleMode) -> i32 {
    match mode {
        UpscaleMode::InterpolateCubic | UpscaleMode::BSplineCubic => 1,
        _ => 0,
    }
}

#[must_use]
pub const fn samples_after(mode: UpscaleMode) -> i32 {
    match mode {
        UpscaleMode::NearestNeighbor => 0,
        UpscaleMode::InterpolateLinear | UpscaleMode::InterpolateCosine => 1,
        UpscaleMode::InterpolateCubic | UpscaleMode::BSplineCubic => 2,
    }
}

#[must_use]
pub const fn exact_value_on_vertex(mode: UpscaleMode) -> bool {
    !matches!(mode, UpscaleMode::BSplineCubic)
}

#[must_use]
pub const fn sample_count(mode: UpscaleMode) -> usize {
    (samples_before(mode) + 1 + samples_after(mode)) as usize
}

/// Vanilla `Upscaler.Coefficients`.
#[derive(Clone, Copy, Debug)]
pub enum Coefficients {
    Nearest,
    Linear([f32; 2]),
    Cubic([f32; 4]),
}

impl Coefficients {
    /// Vanilla `Coefficients.compute`.
    #[must_use]
    pub fn compute(mode: UpscaleMode, alpha: f32) -> Self {
        match mode {
            UpscaleMode::NearestNeighbor => Self::Nearest,
            UpscaleMode::InterpolateLinear => Self::Linear([1.0 - alpha, alpha]),
            UpscaleMode::InterpolateCosine => {
                // Vanilla `Ease.inOutSine`.
                let eased = -(pumpkin_util::math::cos(std::f32::consts::PI * alpha) - 1.0) / 2.0;
                Self::Linear([1.0 - eased, eased])
            }
            UpscaleMode::InterpolateCubic => {
                let square = alpha * alpha;
                let cube = square * alpha;
                Self::Cubic([
                    -0.5 * cube + square - 0.5 * alpha,
                    1.5 * cube - 2.5 * square + 1.0,
                    -1.5 * cube + 2.0 * square + 0.5 * alpha,
                    0.5 * cube - 0.5 * square,
                ])
            }
            UpscaleMode::BSplineCubic => {
                let square = alpha * alpha;
                let cube = square * alpha;
                let inverse = 1.0 - alpha;
                Self::Cubic([
                    inverse * inverse * inverse / 6.0,
                    (3.0 * cube - 6.0 * square + 4.0) / 6.0,
                    (-3.0 * cube + 3.0 * square + 3.0 * alpha + 1.0) / 6.0,
                    cube / 6.0,
                ])
            }
        }
    }

    /// Vanilla `Coefficients.computeTable`.
    #[must_use]
    pub fn table(cell_size: i32, mode: UpscaleMode) -> Box<[Self]> {
        (0..cell_size)
            .map(|i| Self::compute(mode, i as f32 / cell_size as f32))
            .collect()
    }

    #[inline]
    #[must_use]
    pub fn multiply(&self, samples: &[f32], start: usize, stride: usize) -> f32 {
        match self {
            Self::Nearest => samples[start],
            Self::Linear([c1, c2]) => c1 * samples[start] + c2 * samples[start + stride],
            Self::Cubic([c1, c2, c3, c4]) => {
                c1 * samples[start]
                    + c2 * samples[start + stride]
                    + c3 * samples[start + 2 * stride]
                    + c4 * samples[start + 3 * stride]
            }
        }
    }

    const fn as_slice(&self) -> &[f32] {
        match self {
            Self::Nearest => &[1.0],
            Self::Linear(c) => c,
            Self::Cubic(c) => c,
        }
    }

    /// Vanilla `Coefficients.modifyRange` (an `Interval` sum of coefficient times input).
    fn modify_range(&self, (min, max): (f32, f32)) -> (f32, f32) {
        let mut sum = (0.0f32, 0.0f32);
        for &coefficient in self.as_slice() {
            let bound = |a: f32, b: f32| if a != 0.0 && b != 0.0 { a * b } else { 0.0 };
            let low = bound(coefficient, min);
            let high = bound(coefficient, max);
            sum = (sum.0 + low.min(high), sum.1 + low.max(high));
        }
        sum
    }
}

/// Vanilla `UpscaleFunction.Axis.modifyRange`.
fn modify_axis_range(range: (f32, f32), cell_size: i32, mode: UpscaleMode) -> (f32, f32) {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for coefficients in &Coefficients::table(cell_size, mode) {
        let (low, high) = coefficients.modify_range(range);
        if !low.is_nan() && !high.is_nan() {
            min = min.min(low);
            max = max.max(high);
        }
    }
    (min, max)
}

/// Vanilla `UpscaleFunction.range`: the input range through z, then x, then y.
#[must_use]
pub fn upscale_range(
    min: f32,
    max: f32,
    [cell_x, cell_y, cell_z]: [i32; 3],
    [mode_x, mode_y, mode_z]: [UpscaleMode; 3],
) -> (f32, f32) {
    let range = modify_axis_range((min, max), cell_z, mode_z);
    let range = modify_axis_range(range, cell_x, mode_x);
    modify_axis_range(range, cell_y, mode_y)
}

/// Vanilla `Upscaler.AxisPlan`.
#[derive(Clone, Copy, Debug)]
pub struct AxisPlan {
    pub mode: UpscaleMode,
    pub exactly_aligned: bool,
    pub cell_sample_count: usize,
    pub cell_sample_min_block: i32,
    pub cell_sample_step: i32,
    pub cell_output_count: usize,
    pub min_cell_output: i32,
    pub cell_size: i32,
}

/// Vanilla `UpscaleFunction.Axis.planUpsample`.
#[must_use]
pub fn plan_upsample(
    mode: UpscaleMode,
    cell_size: i32,
    output_min_block: i32,
    output_size: usize,
    output_step_blocks: i32,
) -> Option<AxisPlan> {
    let step = if output_size == 1 {
        cell_size
    } else {
        output_step_blocks
    };
    let output_max_block = output_min_block + (output_size as i32 - 1) * step;
    let min_vertex_aligned = output_min_block.rem_euclid(cell_size) == 0;
    let max_vertex_aligned = output_max_block.rem_euclid(cell_size) == 0;
    let cell_divides_output = step.rem_euclid(cell_size) == 0;
    if cell_divides_output && min_vertex_aligned && exact_value_on_vertex(mode) {
        // Vanilla `AxisPlan.exactlyAligned`.
        return Some(AxisPlan {
            mode: UpscaleMode::NearestNeighbor,
            exactly_aligned: true,
            cell_sample_count: output_size,
            cell_sample_min_block: output_min_block,
            cell_sample_step: step,
            cell_output_count: output_size,
            min_cell_output: 0,
            cell_size: 1,
        });
    }
    if cell_size.rem_euclid(step) != 0 {
        return None;
    }
    let min_cell = output_min_block.div_euclid(cell_size);
    let max_cell = output_max_block.div_euclid(cell_size);
    let min_sample_cell = min_cell - samples_before(mode);
    let max_sample_cell = max_cell
        + (samples_after(mode) - i32::from(exact_value_on_vertex(mode) && max_vertex_aligned))
            .max(0);
    let min_cell_block_relative = min_cell * cell_size - output_min_block;
    let (min_cell_output, cell_size_output) = if step != 1 && output_size != 1 {
        if min_cell_block_relative.rem_euclid(step) != 0 {
            return None;
        }
        (min_cell_block_relative / step, cell_size / step)
    } else {
        (min_cell_block_relative, cell_size)
    };
    Some(AxisPlan {
        mode,
        exactly_aligned: false,
        cell_sample_count: (max_sample_cell - min_sample_cell + 1) as usize,
        cell_sample_min_block: min_sample_cell * cell_size,
        cell_sample_step: cell_size,
        cell_output_count: (max_cell - min_cell + 1) as usize,
        min_cell_output,
        cell_size: cell_size_output,
    })
}

/// Vanilla `PolymorphicUpscaler`.
pub struct PolymorphicUpscaler {
    mode_y: UpscaleMode,
    mode_z: UpscaleMode,
    sample_count: [usize; 3],
    stride_x: usize,
    stride_z: usize,
    cell_size: [i32; 3],
    cell_size_y_inv: f32,
    cell_size_z_inv: f32,
    coefficients: [Box<[Coefficients]>; 3],
}

impl PolymorphicUpscaler {
    #[must_use]
    pub fn new(modes: [UpscaleMode; 3], cell_size: [i32; 3]) -> Self {
        let [mode_x, mode_y, mode_z] = modes;
        let count_y = sample_count(mode_y);
        let count_z = sample_count(mode_z);
        Self {
            mode_y,
            mode_z,
            sample_count: [sample_count(mode_x), count_y, count_z],
            stride_x: count_z * count_y,
            stride_z: count_y,
            cell_size,
            cell_size_y_inv: 1.0 / cell_size[1] as f32,
            cell_size_z_inv: 1.0 / cell_size[2] as f32,
            coefficients: [
                Coefficients::table(cell_size[0], mode_x),
                Coefficients::table(cell_size[1], mode_y),
                Coefficients::table(cell_size[2], mode_z),
            ],
        }
    }

    /// Vanilla `Upscaler.upscale` with the upscaler the plans pick.
    pub fn upscale(
        [x, y, z]: [&AxisPlan; 3],
        output: &mut [f32],
        output_volume: &DensityVolume,
        cells: &[f32],
        cell_volume: &DensityVolume,
    ) {
        Self::new(
            [x.mode, y.mode, z.mode],
            [x.cell_size, y.cell_size, z.cell_size],
        )
        .do_upscale([x, y, z], output, output_volume, cells, cell_volume);
    }

    /// Vanilla `PolymorphicUpscaler.doUpscale`.
    fn do_upscale(
        &self,
        [x, y, z]: [&AxisPlan; 3],
        output: &mut [f32],
        output_volume: &DensityVolume,
        cells: &[f32],
        cell_volume: &DensityVolume,
    ) {
        let [count_x, count_y, count_z] = self.sample_count;
        let mut samples = vec![0.0f32; count_x * count_y * count_z];
        let mut scratch_x = vec![0.0f32; self.stride_x];
        let mut scratch_z = vec![0.0f32; self.stride_z];
        let cell_at =
            |sx: usize, sy: usize, sz: usize| cells[cell_volume.index_unchecked(sx, sy, sz)];
        for cell_z in 0..z.cell_output_count {
            let cell_output_z = z.min_cell_output + cell_z as i32 * self.cell_size[2];
            for cell_x in 0..x.cell_output_count {
                let cell_output_x = x.min_cell_output + cell_x as i32 * self.cell_size[0];
                for offset_x in 0..count_x {
                    let sample_x = (cell_x + offset_x).min(cell_volume.size_x - 1);
                    for offset_z in 0..count_z {
                        let sample_z = (cell_z + offset_z).min(cell_volume.size_z - 1);
                        for offset_y in 0..count_y {
                            let sample_y = offset_y.min(cell_volume.size_y - 1);
                            let index =
                                offset_x * self.stride_x + offset_y + offset_z * self.stride_z;
                            samples[index] = cell_at(sample_x, sample_y, sample_z);
                        }
                    }
                }
                self.fill_cell(
                    output,
                    output_volume,
                    [cell_output_x, y.min_cell_output, cell_output_z],
                    &samples,
                    &mut scratch_x,
                    &mut scratch_z,
                );
                for cell_y in 1..y.cell_output_count {
                    let cell_output_y = y.min_cell_output + cell_y as i32 * self.cell_size[1];
                    let new_offset_y = count_y - 1;
                    let new_sample_y = (cell_y + new_offset_y).min(cell_volume.size_y - 1);
                    for offset_x in 0..count_x {
                        let sample_x = (cell_x + offset_x).min(cell_volume.size_x - 1);
                        for offset_z in 0..count_z {
                            let sample_z = (cell_z + offset_z).min(cell_volume.size_z - 1);
                            let column = offset_x * self.stride_x + offset_z * self.stride_z;
                            for offset_y in 1..count_y {
                                samples[column + offset_y - 1] = samples[column + offset_y];
                            }
                            samples[column + new_offset_y] =
                                cell_at(sample_x, new_sample_y, sample_z);
                        }
                    }
                    self.fill_cell(
                        output,
                        output_volume,
                        [cell_output_x, cell_output_y, cell_output_z],
                        &samples,
                        &mut scratch_x,
                        &mut scratch_z,
                    );
                }
            }
        }
    }

    /// Vanilla `PolymorphicUpscaler.fillCell`.
    fn fill_cell(
        &self,
        output: &mut [f32],
        output_volume: &DensityVolume,
        [cell_x, cell_y, cell_z]: [i32; 3],
        samples: &[f32],
        scratch_x: &mut [f32],
        scratch_z: &mut [f32],
    ) {
        let [size_x, size_y, size_z] = self.cell_size;
        let lower = |size: i32, cell: i32| if size == 1 { 0 } else { (-cell).max(0) };
        let upper = |size: i32, cell: i32, volume_size: usize| {
            if size == 1 {
                0
            } else {
                size.min(volume_size as i32 - cell) - 1
            }
        };
        let (x0, y0, z0) = (
            lower(size_x, cell_x),
            lower(size_y, cell_y),
            lower(size_z, cell_z),
        );
        let x1 = upper(size_x, cell_x, output_volume.size_x);
        let y1 = upper(size_y, cell_y, output_volume.size_y);
        let z1 = upper(size_z, cell_z, output_volume.size_z);
        let stride_x = output_volume.size_y;
        let stride_z = output_volume.size_x * output_volume.size_y;
        let mut index = output_volume.index_unchecked(
            (cell_x + x0) as usize,
            (cell_y + y0) as usize,
            (cell_z + z0) as usize,
        );
        for x in x0..=x1 {
            let coefficients = &self.coefficients[0][x as usize];
            for (i, slot) in scratch_x.iter_mut().enumerate() {
                *slot = coefficients.multiply(samples, i, self.stride_x);
            }
            self.fill_cell_zy(
                output,
                scratch_x,
                scratch_z,
                [z0, z1, y0, y1],
                index,
                stride_z,
            );
            index += stride_x;
        }
    }

    /// Vanilla `PolymorphicUpscaler.fillCellZy`.
    fn fill_cell_zy(
        &self,
        output: &mut [f32],
        samples: &[f32],
        scratch_z: &mut [f32],
        [z0, z1, y0, y1]: [i32; 4],
        mut index: usize,
        stride_z: usize,
    ) {
        if self.mode_z == UpscaleMode::InterpolateLinear
            && self.mode_y == UpscaleMode::NearestNeighbor
        {
            let v0 = samples[0];
            let step = (samples[1] - v0) * self.cell_size_z_inv;
            for z in z0..=z1 {
                scratch_z[0] = v0 + step * z as f32;
                self.fill_cell_y(output, scratch_z, y0, y1, index);
                index += stride_z;
            }
        } else {
            for z in z0..=z1 {
                let coefficients = &self.coefficients[2][z as usize];
                for (i, slot) in scratch_z.iter_mut().enumerate() {
                    *slot = coefficients.multiply(samples, i, self.stride_z);
                }
                self.fill_cell_y(output, scratch_z, y0, y1, index);
                index += stride_z;
            }
        }
    }

    /// Vanilla `PolymorphicUpscaler.fillCellY`.
    fn fill_cell_y(&self, output: &mut [f32], samples: &[f32], y0: i32, y1: i32, index: usize) {
        let mut index = index;
        match self.mode_y {
            UpscaleMode::NearestNeighbor => {
                for _ in y0..=y1 {
                    output[index] = samples[0];
                    index += 1;
                }
            }
            UpscaleMode::InterpolateLinear => {
                let v0 = samples[0];
                let step = (samples[1] - v0) * self.cell_size_y_inv;
                for y in y0..=y1 {
                    output[index] = v0 + step * y as f32;
                    index += 1;
                }
            }
            _ => {
                for y in y0..=y1 {
                    output[index] = self.coefficients[1][y as usize].multiply(samples, 0, 1);
                    index += 1;
                }
            }
        }
    }

    /// Vanilla `PolymorphicUpscaler.upscaleValue`: `cells` holds
    /// `sample_count` samples per axis in the `DensityVolume` layout.
    #[must_use]
    pub fn upscale_value(
        &self,
        [x, y, z]: [i32; 3],
        cells: &[f32],
        cell_volume: &DensityVolume,
    ) -> f32 {
        let [count_x, count_y, count_z] = self.sample_count;
        // Vanilla's buffer is ordered like its own sample array (y fastest, then z, then x).
        let mut samples = vec![0.0f32; count_x * count_y * count_z];
        for sx in 0..count_x {
            for sz in 0..count_z {
                for sy in 0..count_y {
                    samples[sx * self.stride_x + sz * self.stride_z + sy] =
                        cells[cell_volume.index_unchecked(sx, sy, sz)];
                }
            }
        }
        let coefficients_x = &self.coefficients[0][x as usize];
        let samples_x: Vec<f32> = (0..self.stride_x)
            .map(|i| coefficients_x.multiply(&samples, i, self.stride_x))
            .collect();
        let coefficients_z = &self.coefficients[2][z as usize];
        let samples_z: Vec<f32> = (0..self.stride_z)
            .map(|i| coefficients_z.multiply(&samples_x, i, self.stride_z))
            .collect();
        self.coefficients[1][y as usize].multiply(&samples_z, 0, 1)
    }
}

/// Vanilla `NearestNeighborSampler.getCellSampleVolume`.
#[must_use]
pub const fn nearest_cell_volume(volume: &DensityVolume, [cx, cy, cz]: [i32; 3]) -> DensityVolume {
    let min_x = volume.min_block_x.div_euclid(cx);
    let min_y = volume.min_block_y.div_euclid(cy);
    let min_z = volume.min_block_z.div_euclid(cz);
    let max_x = volume.max_block_x().div_euclid(cx);
    let max_y = volume.max_block_y().div_euclid(cy);
    let max_z = volume.max_block_z().div_euclid(cz);
    DensityVolume::new(
        (max_x - min_x + 1) as usize,
        (max_y - min_y + 1) as usize,
        (max_z - min_z + 1) as usize,
        min_x * cx,
        min_y * cy,
        min_z * cz,
        cx,
        cy,
        cz,
    )
}

/// Vanilla `DensityVolume.fitsOnGrid`.
#[must_use]
pub const fn fits_on_grid(volume: &DensityVolume, [cx, cy, cz]: [i32; 3]) -> bool {
    (volume.size_x == 1 || volume.step_block_x.rem_euclid(cx) == 0)
        && (volume.size_y == 1 || volume.step_block_y.rem_euclid(cy) == 0)
        && (volume.size_z == 1 || volume.step_block_z.rem_euclid(cz) == 0)
        && volume.min_block_x.rem_euclid(cx) == 0
        && volume.min_block_y.rem_euclid(cy) == 0
        && volume.min_block_z.rem_euclid(cz) == 0
}

/// Vanilla `NearestNeighborSampler.upscale`.
pub fn nearest_upscale(
    output: &mut [f32],
    volume: &DensityVolume,
    cell_volume: &DensityVolume,
    cells: &[f32],
    [cx, cy, cz]: [i32; 3],
) {
    let first_y_in_cell = volume.min_block_y.rem_euclid(cy);
    let mut cell_x = 0usize;
    let mut x_in_cell = volume.min_block_x.rem_euclid(cx);
    // Vanilla writes its buffer in walking order (x, then z, then y); the volume layout here
    // differs, so each value goes to its own index.
    for x in 0..volume.size_x {
        let mut cell_z = 0usize;
        let mut z_in_cell = volume.min_block_z.rem_euclid(cz);
        for z in 0..volume.size_z {
            let mut y_in_cell = first_y_in_cell;
            let mut cell_index = cell_volume.index_unchecked(cell_x, 0, cell_z);
            let mut value = cells[cell_index];
            for y in 0..volume.size_y {
                if y_in_cell >= cy {
                    let step = y_in_cell / cy;
                    cell_index += step as usize;
                    y_in_cell -= step * cy;
                    value = cells[cell_index];
                }
                output[volume.index_unchecked(x, y, z)] = value;
                y_in_cell += volume.step_block_y;
            }
            z_in_cell += volume.step_block_z;
            if z_in_cell >= cz {
                let step = z_in_cell / cz;
                cell_z += step as usize;
                z_in_cell -= step * cz;
            }
        }
        x_in_cell += volume.step_block_x;
        if x_in_cell >= cx {
            let step = x_in_cell / cx;
            cell_x += step as usize;
            x_in_cell -= step * cx;
        }
    }
}
