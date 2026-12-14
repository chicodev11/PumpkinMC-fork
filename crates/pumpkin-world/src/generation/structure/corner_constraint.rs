//! Vanilla `CornerConstraint`: density predicates a jigsaw pool element's bounding box corners
//! must meet before the piece is placed.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use pumpkin_util::math::block_box::BlockBox;
use pumpkin_util::math::vector3::Vector3;
use serde_json::Value;

use crate::generation::GlobalRandomConfig;
use crate::generation::datapack::density_function::AnchorContext;
use crate::generation::noise::router::chunk_noise_router::ChunkVeinRouter;
use crate::generation::noise::router::proto_noise_router::{ProtoNoiseRouters, ProtoVeinRouter};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CornersToCheck {
    Top,
    Bottom,
    All,
}

struct DensityPredicate {
    density_function: Value,
    acceptable_density: (f64, f64),
    padding: i32,
    corners: CornersToCheck,
    required_corners: (i32, i32),
    /// The function compiled and seeded per world: (seed, legacy random, anchors) to sampler.
    samplers: Mutex<Vec<(SamplerKey, Arc<ProtoVeinRouter>)>>,
}

type SamplerKey = (u64, bool, i32, i32, i32);

/// `CornerConstraint`: every predicate must hold.
pub struct CornerConstraint {
    predicates: Vec<DensityPredicate>,
}

/// What a constraint samples its density functions with: vanilla's `RandomState` and the
/// generator's height.
pub struct ConstraintEnv<'a> {
    pub seed: i64,
    pub random_config: Option<&'a GlobalRandomConfig>,
    pub anchors: AnchorContext,
    fallback: OnceLock<GlobalRandomConfig>,
}

impl<'a> ConstraintEnv<'a> {
    #[must_use]
    pub const fn new(
        seed: i64,
        random_config: Option<&'a GlobalRandomConfig>,
        anchors: AnchorContext,
    ) -> Self {
        Self {
            seed,
            random_config,
            anchors,
            fallback: OnceLock::new(),
        }
    }

    fn random_config(&self) -> &GlobalRandomConfig {
        self.random_config.unwrap_or_else(|| {
            self.fallback
                .get_or_init(|| GlobalRandomConfig::new(self.seed as u64, false))
        })
    }
}

/// `InclusiveRange.codec`: a single value, `[min, max]` or `{min_inclusive, max_inclusive}`,
/// with min at most max.
fn inclusive_range<T: PartialOrd + Copy>(
    value: &Value,
    point: impl Fn(&Value) -> Option<T>,
) -> Result<(T, T), String> {
    let (min, max) = if let Some(single) = point(value) {
        (single, single)
    } else if let Some([min, max]) = value.as_array().map(Vec::as_slice) {
        (
            point(min).ok_or("bad range minimum")?,
            point(max).ok_or("bad range maximum")?,
        )
    } else {
        (
            point(&value["min_inclusive"]).ok_or("missing min_inclusive")?,
            point(&value["max_inclusive"]).ok_or("missing max_inclusive")?,
        )
    };
    if min > max {
        return Err("range minimum is above its maximum".to_string());
    }
    Ok((min, max))
}

impl DensityPredicate {
    fn parse(value: &Value) -> Result<Self, String> {
        let density_function = value
            .get("density_function")
            .ok_or("missing density_function")?
            .clone();
        let acceptable_density = inclusive_range(
            value
                .get("acceptable_density")
                .ok_or("missing acceptable_density")?,
            Value::as_f64,
        )?;
        let padding = match value.get("padding") {
            None => 0,
            Some(padding) => padding
                .as_i64()
                .filter(|padding| (0..=8).contains(padding))
                .ok_or("padding must be 0 to 8")? as i32,
        };
        let corners = match value.get("corners").map(Value::as_str) {
            None => CornersToCheck::All,
            Some(Some("all")) => CornersToCheck::All,
            Some(Some("top")) => CornersToCheck::Top,
            Some(Some("bottom")) => CornersToCheck::Bottom,
            Some(_) => return Err("corners must be top, bottom or all".to_string()),
        };
        let required_corners = inclusive_range(
            value
                .get("required_corners")
                .ok_or("missing required_corners")?,
            |v| {
                v.as_i64()
                    .filter(|count| (1..=8).contains(count))
                    .map(|count| count as i32)
            },
        )?;
        if corners != CornersToCheck::All && required_corners.1 > 4 {
            return Err(format!(
                "The number of required corners must be at most 4 when corners is {}",
                match corners {
                    CornersToCheck::Top => "TOP",
                    _ => "BOTTOM",
                }
            ));
        }
        Ok(Self {
            density_function,
            acceptable_density,
            padding,
            corners,
            required_corners,
            samplers: Mutex::new(Vec::new()),
        })
    }

    fn sampler(&self, env: &ConstraintEnv) -> Option<Arc<ProtoVeinRouter>> {
        let random_config = env.random_config();
        let key = (
            random_config.seed,
            random_config.legacy_random_source,
            env.anchors.min_y,
            env.anchors.height,
            env.anchors.sea_level,
        );
        let mut samplers = self.samplers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, sampler)) = samplers.iter().find(|(known, _)| *known == key) {
            return Some(Arc::clone(sampler));
        }
        let router = match crate::generation::datapack::compile_density_function(
            &self.density_function,
            env.anchors,
        ) {
            Ok(router) => router,
            Err(err) => {
                tracing::error!("Corner constraint density function: {err}");
                return None;
            }
        };
        let sampler = Arc::new(ProtoVeinRouter {
            full_component_stack: ProtoNoiseRouters::generate_proto_stack(
                router.full_component_stack,
                random_config,
            ),
            vein_toggle: router.vein_toggle,
            vein_ridged: router.vein_ridged,
            vein_gap: router.vein_gap,
        });
        samplers.push((key, Arc::clone(&sampler)));
        Some(sampler)
    }

    /// `BoundingBox.forAllCorners` and its top and bottom forms, in vanilla's order.
    fn corners(bounds: &BlockBox, corners: CornersToCheck) -> Vec<Vector3<i32>> {
        let (min, max) = (bounds.min, bounds.max);
        let top = [
            Vector3::new(max.x, max.y, max.z),
            Vector3::new(min.x, max.y, max.z),
            Vector3::new(max.x, max.y, min.z),
            Vector3::new(min.x, max.y, min.z),
        ];
        let bottom = [
            Vector3::new(max.x, min.y, max.z),
            Vector3::new(min.x, min.y, max.z),
            Vector3::new(max.x, min.y, min.z),
            Vector3::new(min.x, min.y, min.z),
        ];
        match corners {
            CornersToCheck::Top => top.to_vec(),
            CornersToCheck::Bottom => bottom.to_vec(),
            CornersToCheck::All => vec![
                top[0], top[1], bottom[0], bottom[1], top[2], top[3], bottom[2], bottom[3],
            ],
        }
    }

    fn test(&self, bounds: &BlockBox, env: &ConstraintEnv) -> bool {
        let Some(sampler) = self.sampler(env) else {
            // Vanilla fails the data pack load on an invalid function; keep the piece.
            return true;
        };
        let mut router = ChunkVeinRouter::generate(&sampler);
        let padded = BlockBox::new(
            bounds.min.x - self.padding,
            bounds.min.y - self.padding,
            bounds.min.z - self.padding,
            bounds.max.x + self.padding,
            bounds.max.y + self.padding,
            bounds.max.z + self.padding,
        );
        let corners = Self::corners(&padded, self.corners);
        let total = corners.len() as i32;
        let (mut checked, mut accepted) = (0, 0);
        for pos in corners {
            let density = f64::from(router.vein_toggle(&pos));
            checked += 1;
            if (self.acceptable_density.0..=self.acceptable_density.1).contains(&density) {
                accepted += 1;
                if accepted > self.required_corners.1 {
                    return false;
                }
            }
            if accepted + (total - checked) < self.required_corners.0 {
                return false;
            }
        }
        true
    }
}

impl CornerConstraint {
    /// Reads a `corner_constraint` field: 1 to 10 density predicates.
    pub fn parse(value: &Value) -> Result<Self, String> {
        let list = value.as_array().ok_or("corner_constraint must be a list")?;
        if !(1..=10).contains(&list.len()) {
            return Err("corner_constraint must hold 1 to 10 predicates".to_string());
        }
        Ok(Self {
            predicates: list
                .iter()
                .map(DensityPredicate::parse)
                .collect::<Result<_, _>>()?,
        })
    }

    #[must_use]
    pub fn test(&self, bounds: &BlockBox, env: &ConstraintEnv) -> bool {
        self.predicates
            .iter()
            .all(|predicate| predicate.test(bounds, env))
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use serde_json::json;

    fn env(seed: i64) -> ConstraintEnv<'static> {
        ConstraintEnv::new(
            seed,
            None,
            AnchorContext {
                min_y: -64,
                height: 384,
                sea_level: 63,
            },
        )
    }

    #[test]
    fn constant_densities_accept_or_reject_every_corner() {
        let bounds = BlockBox::new(0, 0, 0, 4, 4, 4);
        let inside = CornerConstraint::parse(&json!([{
            "density_function": 0.5,
            "acceptable_density": [0.0, 1.0],
            "required_corners": 8
        }]))
        .unwrap();
        assert!(inside.test(&bounds, &env(1)));
        let too_many = CornerConstraint::parse(&json!([{
            "density_function": 0.5,
            "acceptable_density": 0.5,
            "required_corners": {"min_inclusive": 1, "max_inclusive": 3}
        }]))
        .unwrap();
        assert!(!too_many.test(&bounds, &env(1)));
        let outside = CornerConstraint::parse(&json!([{
            "density_function": -1.0,
            "acceptable_density": [0.0, 1.0],
            "corners": "top",
            "required_corners": 1
        }]))
        .unwrap();
        assert!(!outside.test(&bounds, &env(1)));
    }

    #[test]
    fn y_gradient_counts_top_and_bottom_corners() {
        // Below y 10 the gradient is 1, above y 20 it is -1.
        let gradient = json!({
            "type": "minecraft:gradient",
            "axis": "y",
            "from_coordinate": 10, "to_coordinate": 20, "from_value": 1.0, "to_value": -1.0
        });
        let bottom_only = CornerConstraint::parse(&json!([{
            "density_function": gradient,
            "acceptable_density": [0.5, 2.0],
            "padding": 2,
            "required_corners": 4
        }]))
        .unwrap();
        // Padded to y 3..=27: the four bottom corners accept, the top ones do not.
        assert!(bottom_only.test(&BlockBox::new(0, 5, 0, 3, 25, 3), &env(7)));
        assert!(!bottom_only.test(&BlockBox::new(0, 25, 0, 3, 30, 3), &env(7)));
    }

    #[test]
    fn invalid_predicates_fail_like_the_codec() {
        assert!(CornerConstraint::parse(&json!([])).is_err());
        assert!(
            CornerConstraint::parse(&json!([{
                "density_function": 0.0,
                "acceptable_density": 0.0,
                "corners": "bottom",
                "required_corners": [1, 5]
            }]))
            .is_err()
        );
        assert!(
            CornerConstraint::parse(&json!([{
                "density_function": 0.0,
                "acceptable_density": [1.0, 0.0],
                "required_corners": 1
            }]))
            .is_err()
        );
        assert!(
            CornerConstraint::parse(&json!([{
                "density_function": 0.0,
                "acceptable_density": 0.0,
                "padding": 9,
                "required_corners": 1
            }]))
            .is_err()
        );
    }
}
