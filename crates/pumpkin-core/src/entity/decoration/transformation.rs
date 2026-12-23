//! Vanilla `com.mojang.math.Transformation` as saved in display entities.

use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
use pumpkin_util::math::vector3::Vector3;

/// A quaternion as `x, y, z, w`.
type Quaternion = [f32; 4];
/// Indexed by column, then row.
type Matrix3 = [[f32; 3]; 3];

/// A translation, then a rotation, a scale and another rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transformation {
    pub translation: Vector3<f32>,
    pub left_rotation: Quaternion,
    pub scale: Vector3<f32>,
    pub right_rotation: Quaternion,
}

const NO_ROTATION: Quaternion = [0.0, 0.0, 0.0, 1.0];

impl Transformation {
    pub const IDENTITY: Self = Self {
        translation: Vector3::new(0.0, 0.0, 0.0),
        left_rotation: NO_ROTATION,
        scale: Vector3::new(1.0, 1.0, 1.0),
        right_rotation: NO_ROTATION,
    };

    /// Vanilla `EXTENDED_CODEC`: the four parts, or a matrix of 16 numbers row by row.
    #[must_use]
    pub fn read(tag: &NbtTag) -> Option<Self> {
        if let Some(compound) = tag.extract_compound() {
            let vector =
                |key: &str| numbers::<3>(compound.get(key)?).map(|[x, y, z]| Vector3::new(x, y, z));
            return Some(Self {
                translation: vector("translation")?,
                left_rotation: rotation(compound.get("left_rotation")?)?,
                scale: vector("scale")?,
                right_rotation: rotation(compound.get("right_rotation")?)?,
            });
        }
        numbers::<16>(tag).map(|matrix| Self::decompose(&matrix))
    }

    #[must_use]
    pub fn write(&self) -> NbtTag {
        fn list(values: &[f32]) -> NbtTag {
            NbtTag::List(values.iter().map(|value| (*value).into()).collect())
        }
        let vector = |v: Vector3<f32>| list(&[v.x, v.y, v.z]);
        let mut tag = NbtCompound::new();
        tag.put("translation", vector(self.translation));
        tag.put("left_rotation", list(&self.left_rotation));
        tag.put("scale", vector(self.scale));
        tag.put("right_rotation", list(&self.right_rotation));
        NbtTag::Compound(tag)
    }

    /// Vanilla `MatrixUtil.svdDecompose` of a matrix given row by row.
    fn decompose(rows: &[f32; 16]) -> Self {
        let factor = 1.0 / rows[15];
        let mut input: Matrix3 = [[0.0; 3]; 3];
        for (column, values) in input.iter_mut().enumerate() {
            for (row, value) in values.iter_mut().enumerate() {
                *value = rows[row * 4 + column] * factor;
            }
        }
        let (left_rotation, scale, right_rotation) = svd(&input);
        Self {
            translation: Vector3::new(rows[3] * factor, rows[7] * factor, rows[11] * factor),
            left_rotation,
            scale,
            right_rotation,
        }
    }
}

fn numbers<const N: usize>(tag: &NbtTag) -> Option<[f32; N]> {
    let NbtTag::List(list) = tag else {
        return None;
    };
    let values: Vec<f32> = list
        .iter()
        .map(NbtTag::extract_float)
        .collect::<Option<_>>()?;
    values.try_into().ok()
}

/// Vanilla `ExtraCodecs.QUATERNIONF`: four numbers, or `{angle, axis}`.
fn rotation(tag: &NbtTag) -> Option<Quaternion> {
    if let Some(compound) = tag.extract_compound() {
        let angle = compound.get_float("angle")?;
        let [x, y, z] = numbers::<3>(compound.get("axis")?)?;
        let (sin, cos) = (angle.rem_euclid(std::f32::consts::TAU) * 0.5).sin_cos();
        return Some([x * sin, y * sin, z * sin, cos]);
    }
    numbers::<4>(tag).map(normalize)
}

fn normalize(q: Quaternion) -> Quaternion {
    let length = q.iter().map(|value| value * value).sum::<f32>().sqrt();
    q.map(|value| value / length)
}

/// The Hamilton product `a * b`.
fn multiply(a: Quaternion, b: Quaternion) -> Quaternion {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn matrix_product(a: &Matrix3, b: &Matrix3) -> Matrix3 {
    std::array::from_fn(|column| {
        std::array::from_fn(|row| (0..3).map(|k| a[k][row] * b[column][k]).sum())
    })
}

fn transpose(m: &Matrix3) -> Matrix3 {
    std::array::from_fn(|column| std::array::from_fn(|row| m[row][column]))
}

fn rotation_matrix([x, y, z, w]: Quaternion) -> Matrix3 {
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

/// Vanilla `GivensParameters`: half the sine and cosine of a rotation around one axis.
#[derive(Clone, Copy)]
struct Givens {
    sin_half: f32,
    cos_half: f32,
}

impl Givens {
    #[expect(clippy::imprecise_flops, reason = "vanilla rounds each step like this")]
    fn from_unnormalized(sin_half: f32, cos_half: f32) -> Self {
        let w = 1.0 / (sin_half * sin_half + cos_half * cos_half).sqrt();
        Self {
            sin_half: w * sin_half,
            cos_half: w * cos_half,
        }
    }

    /// Vanilla `approxGivensQuat`.
    fn approximate(a11: f32, a12: f32, a22: f32) -> Self {
        let g = 3.0 + 2.0 * std::f32::consts::SQRT_2;
        let ch = 2.0 * (a11 - a22);
        if g * a12 * a12 < ch * ch {
            Self::from_unnormalized(a12, ch)
        } else {
            let (sin_half, cos_half) = std::f32::consts::FRAC_PI_8.sin_cos();
            Self { sin_half, cos_half }
        }
    }

    /// Vanilla `qrGivensQuat`.
    fn qr(a1: f32, a2: f32) -> Self {
        let p = a1.hypot(a2);
        let sh = if p > 1.0e-6 { a2 } else { 0.0 };
        let ch = a1.abs() + p.max(1.0e-6);
        if a1 < 0.0 {
            Self::from_unnormalized(ch, sh)
        } else {
            Self::from_unnormalized(sh, ch)
        }
    }

    fn inverse(self) -> Self {
        Self {
            sin_half: -self.sin_half,
            ..self
        }
    }

    /// The rotation around `axis` (0 = x, 1 = y, 2 = z).
    const fn around(self, axis: usize) -> Quaternion {
        let mut q = [0.0, 0.0, 0.0, self.cos_half];
        q[axis] = self.sin_half;
        q
    }
}

/// Vanilla `MatrixUtil.eigenvalueJacobi`: makes `m` diagonal, returning the rotation used.
fn eigenvalue_jacobi(m: &mut Matrix3, steps: usize) -> Quaternion {
    let mut output = NO_ROTATION;
    for _ in 0..steps {
        for (a, b, axis) in [(0, 1, 2), (0, 2, 1), (1, 2, 0)] {
            if m[a][b] * m[a][b] + m[b][a] * m[b][a] <= 1.0e-6 {
                continue;
            }
            let mut givens = Givens::approximate(m[a][a], f32::midpoint(m[a][b], m[b][a]), m[b][b]);
            if axis == 1 {
                givens = givens.inverse();
            }
            let q = givens.around(axis);
            output = multiply(output, q);
            let r = rotation_matrix(q);
            *m = matrix_product(&transpose(&r), &matrix_product(m, &r));
        }
    }
    normalize(output)
}

fn svd(input: &Matrix3) -> (Quaternion, Vector3<f32>, Quaternion) {
    let mut square = matrix_product(&transpose(input), input);
    let v = eigenvalue_jacobi(&mut square, 5);
    let zero_column0 = square[0][0] < 1.0e-6;
    let zero_column1 = square[1][1] < 1.0e-6;
    let mut m = matrix_product(input, &rotation_matrix(v));
    let mut u = NO_ROTATION;
    let mut apply = |m: &mut Matrix3, givens: Givens, axis: usize| {
        let q = givens.around(axis);
        u = multiply(u, q);
        *m = matrix_product(&transpose(&rotation_matrix(q)), m);
    };

    let givens = if zero_column0 {
        Givens::qr(m[1][1], -m[1][0])
    } else {
        Givens::qr(m[0][0], m[0][1])
    };
    apply(&mut m, givens, 2);
    let givens = if zero_column0 {
        Givens::qr(m[2][2], -m[2][0])
    } else {
        Givens::qr(m[0][0], m[0][2])
    };
    apply(&mut m, givens.inverse(), 1);
    let givens = if zero_column1 {
        Givens::qr(m[2][2], -m[2][1])
    } else {
        Givens::qr(m[1][1], m[1][2])
    };
    apply(&mut m, givens, 0);

    (
        u,
        Vector3::new(m[0][0], m[1][1], m[2][2]),
        [-v[0], -v[1], -v[2], v[3]],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floats(values: &[f32]) -> NbtTag {
        NbtTag::List(values.iter().map(|value| (*value).into()).collect())
    }

    /// A matrix is split into parts that multiply back to it.
    #[test]
    fn a_matrix_is_decomposed_into_its_parts() {
        let rows = [
            0.0, -2.0, 0.5, 1.0, //
            3.0, 0.0, 0.0, 2.0, //
            0.0, 0.25, 4.0, 3.0, //
            0.0, 0.0, 0.0, 1.0,
        ];
        let Some(parts) = Transformation::read(&floats(&rows)) else {
            panic!("the matrix should be read");
        };
        assert_eq!(parts.translation, Vector3::new(1.0, 2.0, 3.0));
        let scale = [
            [parts.scale.x, 0.0, 0.0],
            [0.0, parts.scale.y, 0.0],
            [0.0, 0.0, parts.scale.z],
        ];
        let product = matrix_product(
            &matrix_product(&rotation_matrix(parts.left_rotation), &scale),
            &rotation_matrix(parts.right_rotation),
        );
        for (column, values) in product.iter().enumerate() {
            for (row, value) in values.iter().enumerate() {
                assert!(
                    (value - rows[row * 4 + column]).abs() < 1.0e-3,
                    "{product:?}"
                );
            }
        }
    }

    /// Rotations are read as four numbers or as an axis and an angle; all parts are required.
    #[test]
    fn rotations_can_be_an_axis_and_an_angle() {
        let mut turn = NbtCompound::new();
        turn.put_float("angle", std::f32::consts::PI);
        turn.put("axis", floats(&[0.0, 1.0, 0.0]));
        let mut tag = NbtCompound::new();
        tag.put("translation", floats(&[0.0, 0.0, 0.0]));
        tag.put("left_rotation", NbtTag::Compound(turn));
        tag.put("scale", floats(&[1.0, 1.0, 1.0]));
        assert_eq!(Transformation::read(&NbtTag::Compound(tag.clone())), None);
        tag.put("right_rotation", floats(&[0.0, 0.0, 0.0, 2.0]));
        let parts = Transformation::read(&NbtTag::Compound(tag));
        let Some(parts) = parts else {
            panic!("the parts should be read");
        };
        assert!((parts.left_rotation[1] - 1.0).abs() < 1.0e-6);
        assert_eq!(parts.right_rotation, NO_ROTATION);
        assert_eq!(
            Transformation::read(&parts.write()).map(|p| p.scale),
            Some(parts.scale)
        );
    }
}
