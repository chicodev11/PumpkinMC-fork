use pumpkin_util::math::{block_box::BlockBox, vector3::Vector3};

use pumpkin_data::noise_router::UpscaleMode;

use super::{
    chunk_noise_router::{ChunkNoiseFunctionComponent, MutableChunkNoiseFunctionComponentImpl},
    density_function::{
        NoiseFunctionComponentRange,
        beardifier::{Beardifier, BeardifierJunction, BeardifierStructure},
    },
    density_volume::{DensityBuffer, DensityVolume},
    upscale,
};

pub struct ChunkNoiseFunctionBuilderOptions {
    pub beardifier_structures: Vec<BeardifierStructure>,
    pub beardifier_junctions: Vec<BeardifierJunction>,
    pub affected_box: Option<BlockBox>,
}

impl ChunkNoiseFunctionBuilderOptions {
    #[must_use]
    pub const fn new(
        beardifier_structures: Vec<BeardifierStructure>,
        beardifier_junctions: Vec<BeardifierJunction>,
        affected_box: Option<BlockBox>,
    ) -> Self {
        Self {
            beardifier_structures,
            beardifier_junctions,
            affected_box,
        }
    }
}

pub struct Cache {
    pub(crate) input_index: usize,
    volume: Option<DensityVolume>,
    buffer: Option<DensityBuffer>,
    value_key: Option<Vector3<i32>>,
    value: f32,
    min_value: f32,
    max_value: f32,
}

impl Cache {
    #[must_use]
    pub const fn new(input_index: usize, min_value: f32, max_value: f32) -> Self {
        Self {
            input_index,
            volume: None,
            buffer: None,
            value_key: None,
            value: 0.0,
            min_value,
            max_value,
        }
    }
}

impl NoiseFunctionComponentRange for Cache {
    #[inline]
    fn min(&self) -> f32 {
        self.min_value
    }

    #[inline]
    fn max(&self) -> f32 {
        self.max_value
    }
}

impl MutableChunkNoiseFunctionComponentImpl for Cache {
    fn sample(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        if self.value_key == Some(*pos) {
            return self.value;
        }
        if let (Some(volume), Some(buffer)) = (&self.volume, &self.buffer)
            && let Some(index) = volume.index_of_block(pos.x, pos.y, pos.z)
        {
            return buffer[index];
        }
        let value = ChunkNoiseFunctionComponent::sample_from_stack(
            &mut component_stack[..=self.input_index],
            pos,
        );
        self.value_key = Some(*pos);
        self.value = value;
        value
    }

    fn sample_volume(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        if self.volume.as_ref() != Some(volume) || self.buffer.is_none() {
            self.buffer = None;
            let mut cached = DensityBuffer::acquire(volume);
            ChunkNoiseFunctionComponent::sample_volume_from_stack(
                &mut component_stack[..=self.input_index],
                &mut cached,
                volume,
            );
            self.volume = Some(*volume);
            self.buffer = Some(cached);
        }
        if let Some(cached) = &self.buffer {
            buffer.copy_from_slice(cached);
        }
    }
}

/// Vanilla `Upscaler.AxisPlan` for one axis of a linear upscale.
struct AxisPlan {
    /// Every output position lies on a cell vertex, so the samples are the output.
    exactly_aligned: bool,
    sample_count: usize,
    sample_min_block: i32,
    sample_step: i32,
    /// Output index of the first cell's lower vertex (zero or negative).
    min_cell_output: i32,
    /// Cell size in output steps.
    cell_size: i32,
}

impl AxisPlan {
    /// Vanilla `UpscaleFunction.Axis.planUpsample` for `interpolate_linear`. `None` asks for
    /// the block-step fallback.
    const fn linear(cell_size: i32, min_block: i32, size: usize, step: i32) -> Option<Self> {
        let step = if size == 1 { cell_size } else { step };
        let max_block = min_block + (size as i32 - 1) * step;
        let min_aligned = min_block.rem_euclid(cell_size) == 0;
        if step % cell_size == 0 && min_aligned {
            return Some(Self {
                exactly_aligned: true,
                sample_count: size,
                sample_min_block: min_block,
                sample_step: step,
                min_cell_output: 0,
                cell_size: 1,
            });
        }
        if cell_size % step != 0 {
            return None;
        }
        let min_cell = min_block.div_euclid(cell_size);
        let max_cell = max_block.div_euclid(cell_size);
        let max_sample_cell = if max_block.rem_euclid(cell_size) == 0 {
            max_cell
        } else {
            max_cell + 1
        };
        let min_cell_relative = min_cell * cell_size - min_block;
        let (min_cell_output, output_cell_size) = if step != 1 && size != 1 {
            if min_cell_relative % step != 0 {
                return None;
            }
            (min_cell_relative / step, cell_size / step)
        } else {
            (min_cell_relative, cell_size)
        };
        Some(Self {
            exactly_aligned: false,
            sample_count: (max_sample_cell - min_cell + 1) as usize,
            sample_min_block: min_cell * cell_size,
            sample_step: cell_size,
            min_cell_output,
            cell_size: output_cell_size,
        })
    }

    /// The cell that holds an output position and the position inside it.
    const fn locate(&self, output: usize) -> (usize, i32) {
        let relative = output as i32 - self.min_cell_output;
        (
            (relative / self.cell_size) as usize,
            relative % self.cell_size,
        )
    }
}

/// Vanilla `Upscaler.Coefficients.interpolateLinear`.
#[inline]
fn linear_coefficients(in_cell: i32, cell_size: i32) -> [f32; 2] {
    let alpha = in_cell as f32 / cell_size as f32;
    [1.0 - alpha, alpha]
}

/// How an `Upscale` samples: vanilla compiles all-nearest upscales to a
/// `NearestNeighborSampler`, everything else to `UpscaleFunction.Sampler`.
enum UpscaleKind {
    /// `interpolate_linear` on every axis, the only mode vanilla's data uses (specialised).
    Linear,
    NearestNeighbor,
    /// Any other mix of modes, through vanilla's `PolymorphicUpscaler`.
    General(Box<upscale::PolymorphicUpscaler>),
}

/// Vanilla `UpscaleFunction`.
pub struct Upscale {
    pub(crate) input_index: usize,
    cell_size_x: i32,
    cell_size_y: i32,
    cell_size_z: i32,
    modes: [UpscaleMode; 3],
    kind: UpscaleKind,
    min_value: f32,
    max_value: f32,
}

impl Upscale {
    /// `min_value` and `max_value` are the input's range; the upscale's own range follows
    /// vanilla `UpscaleFunction.range`.
    #[must_use]
    pub fn new(
        input_index: usize,
        cell_size: [i32; 3],
        modes: [UpscaleMode; 3],
        min_value: f32,
        max_value: f32,
    ) -> Self {
        let kind = if modes == [UpscaleMode::InterpolateLinear; 3] {
            UpscaleKind::Linear
        } else if modes == [UpscaleMode::NearestNeighbor; 3] {
            UpscaleKind::NearestNeighbor
        } else {
            UpscaleKind::General(Box::new(upscale::PolymorphicUpscaler::new(
                modes, cell_size,
            )))
        };
        let (min_value, max_value) = upscale::upscale_range(min_value, max_value, cell_size, modes);
        let [cell_size_x, cell_size_y, cell_size_z] = cell_size;
        Self {
            input_index,
            cell_size_x,
            cell_size_y,
            cell_size_z,
            modes,
            kind,
            min_value,
            max_value,
        }
    }

    const fn cell_size(&self) -> [i32; 3] {
        [self.cell_size_x, self.cell_size_y, self.cell_size_z]
    }

    /// Vanilla `UpscaleFunction.Sampler.sampleValue` for modes other than linear.
    fn sample_general(
        &self,
        upscaler: &upscale::PolymorphicUpscaler,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        let [mode_x, mode_y, mode_z] = self.modes;
        let x_in_cell = pos.x.rem_euclid(self.cell_size_x);
        let y_in_cell = pos.y.rem_euclid(self.cell_size_y);
        let z_in_cell = pos.z.rem_euclid(self.cell_size_z);
        if x_in_cell == 0
            && upscale::exact_value_on_vertex(mode_x)
            && y_in_cell == 0
            && upscale::exact_value_on_vertex(mode_y)
            && z_in_cell == 0
            && upscale::exact_value_on_vertex(mode_z)
        {
            return ChunkNoiseFunctionComponent::sample_from_stack(
                &mut component_stack[..=self.input_index],
                pos,
            );
        }
        let cell_volume = DensityVolume::new(
            upscale::sample_count(mode_x),
            upscale::sample_count(mode_y),
            upscale::sample_count(mode_z),
            pos.x - x_in_cell - upscale::samples_before(mode_x) * self.cell_size_x,
            pos.y - y_in_cell - upscale::samples_before(mode_y) * self.cell_size_y,
            pos.z - z_in_cell - upscale::samples_before(mode_z) * self.cell_size_z,
            self.cell_size_x,
            self.cell_size_y,
            self.cell_size_z,
        );
        let mut cells = DensityBuffer::acquire(&cell_volume);
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            &mut component_stack[..=self.input_index],
            &mut cells,
            &cell_volume,
        );
        upscaler.upscale_value([x_in_cell, y_in_cell, z_in_cell], &cells, &cell_volume)
    }

    /// Vanilla `UpscaleFunction.Sampler.sampleVolume` for modes other than linear.
    fn sample_volume_general(
        &self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        if let Some(plans) = self.general_plan(volume) {
            self.sample_and_upscale_general(component_stack, buffer, volume, &plans);
            return;
        }
        // Vanilla `UpscaleFunction.Sampler.sampleAndUpscaleFallback`.
        let block_volume = DensityVolume::with_block_step(
            (volume.size_x - 1) * volume.step_block_x as usize + 1,
            (volume.size_y - 1) * volume.step_block_y as usize + 1,
            (volume.size_z - 1) * volume.step_block_z as usize + 1,
            volume.min_block_x,
            volume.min_block_y,
            volume.min_block_z,
        );
        #[expect(clippy::expect_used)]
        let plans = self
            .general_plan(&block_volume)
            .expect("a block-step volume always divides the cell");
        let mut blocks = DensityBuffer::acquire(&block_volume);
        self.sample_and_upscale_general(component_stack, &mut blocks, &block_volume, &plans);
        for z in 0..volume.size_z {
            for x in 0..volume.size_x {
                for y in 0..volume.size_y {
                    buffer[volume.index_unchecked(x, y, z)] = blocks[block_volume.index_unchecked(
                        x * volume.step_block_x as usize,
                        y * volume.step_block_y as usize,
                        z * volume.step_block_z as usize,
                    )];
                }
            }
        }
    }

    fn general_plan(&self, volume: &DensityVolume) -> Option<[upscale::AxisPlan; 3]> {
        let [mode_x, mode_y, mode_z] = self.modes;
        Some([
            upscale::plan_upsample(
                mode_x,
                self.cell_size_x,
                volume.min_block_x,
                volume.size_x,
                volume.step_block_x,
            )?,
            upscale::plan_upsample(
                mode_y,
                self.cell_size_y,
                volume.min_block_y,
                volume.size_y,
                volume.step_block_y,
            )?,
            upscale::plan_upsample(
                mode_z,
                self.cell_size_z,
                volume.min_block_z,
                volume.size_z,
                volume.step_block_z,
            )?,
        ])
    }

    /// Vanilla `UpscaleFunction.Sampler.sampleAndUpscale`.
    fn sample_and_upscale_general(
        &self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
        [x, y, z]: &[upscale::AxisPlan; 3],
    ) {
        if x.exactly_aligned && y.exactly_aligned && z.exactly_aligned {
            ChunkNoiseFunctionComponent::sample_volume_from_stack(
                &mut component_stack[..=self.input_index],
                buffer,
                volume,
            );
            return;
        }
        let cell_volume = DensityVolume::new(
            x.cell_sample_count,
            y.cell_sample_count,
            z.cell_sample_count,
            x.cell_sample_min_block,
            y.cell_sample_min_block,
            z.cell_sample_min_block,
            x.cell_sample_step,
            y.cell_sample_step,
            z.cell_sample_step,
        );
        let mut cells = DensityBuffer::acquire(&cell_volume);
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            &mut component_stack[..=self.input_index],
            &mut cells,
            &cell_volume,
        );
        upscale::PolymorphicUpscaler::upscale([x, y, z], buffer, volume, &cells, &cell_volume);
    }

    /// Vanilla `NearestNeighborSampler.sampleVolume`.
    fn sample_volume_nearest(
        &self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        if upscale::fits_on_grid(volume, self.cell_size()) {
            ChunkNoiseFunctionComponent::sample_volume_from_stack(
                &mut component_stack[..=self.input_index],
                buffer,
                volume,
            );
            return;
        }
        let cell_volume = upscale::nearest_cell_volume(volume, self.cell_size());
        let mut cells = DensityBuffer::acquire(&cell_volume);
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            &mut component_stack[..=self.input_index],
            &mut cells,
            &cell_volume,
        );
        upscale::nearest_upscale(buffer, volume, &cell_volume, &cells, self.cell_size());
    }

    const fn plan(&self, volume: &DensityVolume) -> Option<[AxisPlan; 3]> {
        let x = AxisPlan::linear(
            self.cell_size_x,
            volume.min_block_x,
            volume.size_x,
            volume.step_block_x,
        );
        let y = AxisPlan::linear(
            self.cell_size_y,
            volume.min_block_y,
            volume.size_y,
            volume.step_block_y,
        );
        let z = AxisPlan::linear(
            self.cell_size_z,
            volume.min_block_z,
            volume.size_z,
            volume.step_block_z,
        );
        match (x, y, z) {
            (Some(x), Some(y), Some(z)) => Some([x, y, z]),
            _ => None,
        }
    }

    /// Vanilla `UpscaleFunction.Sampler.sampleAndUpscale`.
    fn sample_and_upscale(
        &self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
        [x, y, z]: &[AxisPlan; 3],
    ) {
        if x.exactly_aligned && y.exactly_aligned && z.exactly_aligned {
            ChunkNoiseFunctionComponent::sample_volume_from_stack(
                &mut component_stack[..=self.input_index],
                buffer,
                volume,
            );
            return;
        }
        let cell_volume = DensityVolume::new(
            x.sample_count,
            y.sample_count,
            z.sample_count,
            x.sample_min_block,
            y.sample_min_block,
            z.sample_min_block,
            x.sample_step,
            y.sample_step,
            z.sample_step,
        );
        let mut cells = DensityBuffer::acquire(&cell_volume);
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            &mut component_stack[..=self.input_index],
            &mut cells,
            &cell_volume,
        );
        Self::upscale(buffer, volume, &cells, &cell_volume, [x, y, z]);
    }

    /// Vanilla `PolymorphicUpscaler.doUpscale`: along x, then z, then y. Each pass finishes
    /// before the next instead of running cell by cell; the arithmetic per value is the same.
    fn upscale(
        buffer: &mut [f32],
        volume: &DensityVolume,
        cells: &[f32],
        cell_volume: &DensityVolume,
        [plan_x, plan_y, plan_z]: [&AxisPlan; 3],
    ) {
        let rows = cell_volume.size_y;

        // Output x positions, but still at the cell vertices in y and z.
        let slice_volume = DensityVolume::with_block_step(
            volume.size_x,
            cell_volume.size_y,
            cell_volume.size_z,
            0,
            0,
            0,
        );
        let mut slices = DensityBuffer::acquire(&slice_volume);
        for sample_z in 0..cell_volume.size_z {
            for x in 0..volume.size_x {
                let out = slice_volume.index_unchecked(x, 0, sample_z);
                let out = &mut slices[out..out + rows];
                let (cell_x, x_in_cell) = plan_x.locate(x);
                let first = cell_volume.index_unchecked(cell_x, 0, sample_z);
                if plan_x.exactly_aligned {
                    out.copy_from_slice(&cells[first..first + rows]);
                    continue;
                }
                let next_x = (cell_x + 1).min(cell_volume.size_x - 1);
                let second = cell_volume.index_unchecked(next_x, 0, sample_z);
                let [c1, c2] = linear_coefficients(x_in_cell, plan_x.cell_size);
                for ((slot, v0), v1) in out
                    .iter_mut()
                    .zip(&cells[first..first + rows])
                    .zip(&cells[second..second + rows])
                {
                    *slot = c1 * v0 + c2 * v1;
                }
            }
        }

        let column_volume = DensityVolume::with_block_step(1, rows, 1, 0, 0, 0);
        let mut column = DensityBuffer::acquire(&column_volume);
        let cell_size_z_inv = 1.0 / plan_z.cell_size as f32;
        for z in 0..volume.size_z {
            let (cell_z, z_in_cell) = plan_z.locate(z);
            let next_z = (cell_z + 1).min(cell_volume.size_z - 1);
            let [c1, c2] = linear_coefficients(z_in_cell, plan_z.cell_size);
            for x in 0..volume.size_x {
                let first = slice_volume.index_unchecked(x, 0, cell_z);
                let first = &slices[first..first + rows];
                if plan_z.exactly_aligned {
                    column.copy_from_slice(first);
                } else {
                    let second = slice_volume.index_unchecked(x, 0, next_z);
                    let second = &slices[second..second + rows];
                    for ((slot, v0), v1) in column.iter_mut().zip(first).zip(second) {
                        // `fillCellZy` steps along z when y needs no interpolation.
                        *slot = if plan_y.exactly_aligned {
                            v0 + (v1 - v0) * cell_size_z_inv * z_in_cell as f32
                        } else {
                            c1 * v0 + c2 * v1
                        };
                    }
                }
                let out = volume.index_unchecked(x, 0, z);
                Self::fill_column(&mut buffer[out..out + volume.size_y], &column, plan_y);
            }
        }
    }

    /// Vanilla `PolymorphicUpscaler.fillCellY` for every cell of a column.
    fn fill_column(out: &mut [f32], samples: &[f32], plan: &AxisPlan) {
        if plan.exactly_aligned {
            out.copy_from_slice(samples);
            return;
        }
        let cell_size_inv = 1.0 / plan.cell_size as f32;
        let mut y = 0;
        while y < out.len() {
            let (cell, in_cell) = plan.locate(y);
            let v0 = samples[cell];
            let v1 = samples[(cell + 1).min(samples.len() - 1)];
            let step = (v1 - v0) * cell_size_inv;
            let run = ((plan.cell_size - in_cell) as usize).min(out.len() - y);
            for (offset, slot) in out[y..y + run].iter_mut().enumerate() {
                *slot = v0 + step * (in_cell + offset as i32) as f32;
            }
            y += run;
        }
    }
}

impl NoiseFunctionComponentRange for Upscale {
    #[inline]
    fn min(&self) -> f32 {
        self.min_value
    }

    #[inline]
    fn max(&self) -> f32 {
        self.max_value
    }
}

impl MutableChunkNoiseFunctionComponentImpl for Upscale {
    fn sample(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        match &self.kind {
            UpscaleKind::Linear => {}
            UpscaleKind::NearestNeighbor => {
                // Vanilla `NearestNeighborSampler.sampleValue`.
                let corner = Vector3::new(
                    pos.x.div_euclid(self.cell_size_x) * self.cell_size_x,
                    pos.y.div_euclid(self.cell_size_y) * self.cell_size_y,
                    pos.z.div_euclid(self.cell_size_z) * self.cell_size_z,
                );
                return ChunkNoiseFunctionComponent::sample_from_stack(
                    &mut component_stack[..=self.input_index],
                    &corner,
                );
            }
            UpscaleKind::General(upscaler) => {
                return self.sample_general(upscaler, component_stack, pos);
            }
        }
        let x_in_cell = pos.x.rem_euclid(self.cell_size_x);
        let y_in_cell = pos.y.rem_euclid(self.cell_size_y);
        let z_in_cell = pos.z.rem_euclid(self.cell_size_z);
        if x_in_cell == 0 && y_in_cell == 0 && z_in_cell == 0 {
            return ChunkNoiseFunctionComponent::sample_from_stack(
                &mut component_stack[..=self.input_index],
                pos,
            );
        }
        let cell_volume = DensityVolume::new(
            2,
            2,
            2,
            pos.x - x_in_cell,
            pos.y - y_in_cell,
            pos.z - z_in_cell,
            self.cell_size_x,
            self.cell_size_y,
            self.cell_size_z,
        );
        let mut cells = DensityBuffer::acquire(&cell_volume);
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            &mut component_stack[..=self.input_index],
            &mut cells,
            &cell_volume,
        );
        let cell = |x: usize, y: usize, z: usize| cells[cell_volume.index_unchecked(x, y, z)];
        let [x1, x2] = linear_coefficients(x_in_cell, self.cell_size_x);
        let [y1, y2] = linear_coefficients(y_in_cell, self.cell_size_y);
        let [z1, z2] = linear_coefficients(z_in_cell, self.cell_size_z);
        let along_x = |y: usize, z: usize| x1 * cell(0, y, z) + x2 * cell(1, y, z);
        let along_z = |y: usize| z1 * along_x(y, 0) + z2 * along_x(y, 1);
        y1 * along_z(0) + y2 * along_z(1)
    }

    fn sample_volume(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        match self.kind {
            UpscaleKind::Linear => {}
            UpscaleKind::NearestNeighbor => {
                self.sample_volume_nearest(component_stack, buffer, volume);
                return;
            }
            UpscaleKind::General(_) => {
                self.sample_volume_general(component_stack, buffer, volume);
                return;
            }
        }
        if let Some(plans) = self.plan(volume) {
            self.sample_and_upscale(component_stack, buffer, volume, &plans);
            return;
        }

        // Vanilla `UpscaleFunction.Sampler.sampleAndUpscaleFallback`.
        let block_volume = DensityVolume::with_block_step(
            (volume.size_x - 1) * volume.step_block_x as usize + 1,
            (volume.size_y - 1) * volume.step_block_y as usize + 1,
            (volume.size_z - 1) * volume.step_block_z as usize + 1,
            volume.min_block_x,
            volume.min_block_y,
            volume.min_block_z,
        );
        #[expect(clippy::expect_used)]
        let plans = self
            .plan(&block_volume)
            .expect("a block-step volume always divides the cell");
        let mut blocks = DensityBuffer::acquire(&block_volume);
        self.sample_and_upscale(component_stack, &mut blocks, &block_volume, &plans);
        for z in 0..volume.size_z {
            for x in 0..volume.size_x {
                for y in 0..volume.size_y {
                    buffer[volume.index_unchecked(x, y, z)] = blocks[block_volume.index_unchecked(
                        x * volume.step_block_x as usize,
                        y * volume.step_block_y as usize,
                        z * volume.step_block_z as usize,
                    )];
                }
            }
        }
    }
}

pub enum ChunkSpecificNoiseFunctionComponent {
    Cache(Cache),
    Upscale(Upscale),
    Beardifier(Beardifier),
}

impl NoiseFunctionComponentRange for ChunkSpecificNoiseFunctionComponent {
    #[inline]
    fn min(&self) -> f32 {
        match self {
            Self::Cache(c) => c.min(),
            Self::Upscale(i) => i.min(),
            Self::Beardifier(b) => b.min(),
        }
    }

    #[inline]
    fn max(&self) -> f32 {
        match self {
            Self::Cache(c) => c.max(),
            Self::Upscale(i) => i.max(),
            Self::Beardifier(b) => b.max(),
        }
    }
}

impl MutableChunkNoiseFunctionComponentImpl for ChunkSpecificNoiseFunctionComponent {
    #[inline]
    fn sample(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        match self {
            Self::Cache(c) => c.sample(component_stack, pos),
            Self::Upscale(i) => i.sample(component_stack, pos),
            Self::Beardifier(b) => b.sample(component_stack, pos),
        }
    }

    #[inline]
    fn sample_volume(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        match self {
            Self::Cache(c) => c.sample_volume(component_stack, buffer, volume),
            Self::Upscale(i) => i.sample_volume(component_stack, buffer, volume),
            Self::Beardifier(b) => b.sample_volume(component_stack, buffer, volume),
        }
    }
}
