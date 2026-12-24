use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use pumpkin_data::chunk::Biome;
use pumpkin_data::placed_feature::PlacedFeature;

// The order of biomes in this array is used by FeatureSorter to break ties between otherwise independent features.
const OVERWORLD_BIOMES: &[&Biome] = &[
    &Biome::MUSHROOM_FIELDS,
    &Biome::DEEP_FROZEN_OCEAN,
    &Biome::FROZEN_OCEAN,
    &Biome::DEEP_COLD_OCEAN,
    &Biome::COLD_OCEAN,
    &Biome::DEEP_OCEAN,
    &Biome::OCEAN,
    &Biome::DEEP_LUKEWARM_OCEAN,
    &Biome::LUKEWARM_OCEAN,
    &Biome::WARM_OCEAN,
    &Biome::STONY_SHORE,
    &Biome::SWAMP,
    &Biome::MANGROVE_SWAMP,
    &Biome::SNOWY_SLOPES,
    &Biome::SNOWY_PLAINS,
    &Biome::SNOWY_BEACH,
    &Biome::WINDSWEPT_GRAVELLY_HILLS,
    &Biome::GROVE,
    &Biome::WINDSWEPT_HILLS,
    &Biome::SNOWY_TAIGA,
    &Biome::WINDSWEPT_FOREST,
    &Biome::TAIGA,
    &Biome::PLAINS,
    &Biome::MEADOW,
    &Biome::BEACH,
    &Biome::FOREST,
    &Biome::OLD_GROWTH_SPRUCE_TAIGA,
    &Biome::FLOWER_FOREST,
    &Biome::BIRCH_FOREST,
    &Biome::DARK_FOREST,
    &Biome::PALE_GARDEN,
    &Biome::SAVANNA_PLATEAU,
    &Biome::SAVANNA,
    &Biome::JUNGLE,
    &Biome::BADLANDS,
    &Biome::DESERT,
    &Biome::WOODED_BADLANDS,
    &Biome::JAGGED_PEAKS,
    &Biome::STONY_PEAKS,
    &Biome::FROZEN_RIVER,
    &Biome::RIVER,
    &Biome::ICE_SPIKES,
    &Biome::DAPPLED_FOREST,
    &Biome::OLD_GROWTH_PINE_TAIGA,
    &Biome::SUNFLOWER_PLAINS,
    &Biome::OLD_GROWTH_BIRCH_FOREST,
    &Biome::SPARSE_JUNGLE,
    &Biome::BAMBOO_JUNGLE,
    &Biome::ERODED_BADLANDS,
    &Biome::WINDSWEPT_SAVANNA,
    &Biome::CHERRY_GROVE,
    &Biome::FROZEN_PEAKS,
    &Biome::DRIPSTONE_CAVES,
    &Biome::LUSH_CAVES,
    &Biome::SULFUR_CAVES,
    &Biome::DEEP_DARK,
    &Biome::ICE_CAVES,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FeatureData {
    step: usize,
    encounter_index: usize,
    feature: PlacedFeature,
}

impl Ord for FeatureData {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.step, self.encounter_index, self.feature).cmp(&(
            other.step,
            other.encounter_index,
            other.feature,
        ))
    }
}

impl PartialOrd for FeatureData {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

const NETHER_BIOMES: &[&Biome] = &[
    &Biome::NETHER_WASTES,
    &Biome::SOUL_SAND_VALLEY,
    &Biome::CRIMSON_FOREST,
    &Biome::WARPED_FOREST,
    &Biome::BASALT_DELTAS,
];

const END_BIOMES: &[&Biome] = &[
    &Biome::THE_END,
    &Biome::END_HIGHLANDS,
    &Biome::END_MIDLANDS,
    &Biome::SMALL_END_ISLANDS,
    &Biome::END_BARRENS,
];

static OVERWORLD_FEATURES_PER_STEP: LazyLock<Vec<Vec<PlacedFeature>>> =
    LazyLock::new(|| sort_features_per_step(OVERWORLD_BIOMES));
static OVERWORLD_BIOME_IDS: LazyLock<HashSet<u8>> =
    LazyLock::new(|| OVERWORLD_BIOMES.iter().map(|biome| biome.id).collect());

static NETHER_FEATURES_PER_STEP: LazyLock<Vec<Vec<PlacedFeature>>> =
    LazyLock::new(|| sort_features_per_step(NETHER_BIOMES));
static NETHER_BIOME_IDS: LazyLock<HashSet<u8>> =
    LazyLock::new(|| NETHER_BIOMES.iter().map(|biome| biome.id).collect());

static END_FEATURES_PER_STEP: LazyLock<Vec<Vec<PlacedFeature>>> =
    LazyLock::new(|| sort_features_per_step(END_BIOMES));
static END_BIOME_IDS: LazyLock<HashSet<u8>> =
    LazyLock::new(|| END_BIOMES.iter().map(|biome| biome.id).collect());

/// The feature order of a biome source a data pack defines (`ChunkGenerator.featuresPerStep`
/// over `BiomeSource.possibleBiomes`): each generator sorts its own source's biomes.
pub struct FeatureOrder {
    biomes: HashSet<u8>,
    per_step: Vec<Vec<PlacedFeature>>,
    /// Whether the biomes get every feature listed, not just those of their own.
    complete: bool,
}

impl FeatureOrder {
    /// The order of these biomes, in the order the source lists them.
    #[must_use]
    pub fn for_biomes(biomes: &[&'static Biome]) -> Self {
        let mut seen = HashSet::new();
        let biomes: Vec<&Biome> = biomes
            .iter()
            .copied()
            .filter(|biome| seen.insert(biome.id))
            .collect();
        Self {
            per_step: sort_features_per_step(&biomes),
            biomes: seen,
            complete: false,
        }
    }

    /// The features of a flat world, vanilla
    /// `FlatLevelGeneratorSettings.adjustGenerationSettings`.
    #[must_use]
    pub fn flat(biome: &Biome, decoration: bool, lakes: bool) -> Self {
        const LAKES: usize = 1;
        const UNDERGROUND_STRUCTURES: usize = 3;
        const SURFACE_STRUCTURES: usize = 4;
        let biome = Biome::from_id(biome.id).unwrap_or(biome);
        let mut per_step = vec![Vec::new(); biome.features.len().max(LAKES + 1)];
        if lakes {
            per_step[LAKES] = vec![
                PlacedFeature::LakeLavaUnderground,
                PlacedFeature::LakeLavaSurface,
            ];
        }
        if decoration {
            for (step, features) in biome.features.iter().enumerate() {
                if !matches!(step, UNDERGROUND_STRUCTURES | SURFACE_STRUCTURES)
                    && !(lakes && step == LAKES)
                {
                    per_step[step].extend_from_slice(features);
                }
            }
        }
        Self {
            biomes: HashSet::from([biome.id]),
            per_step,
            complete: true,
        }
    }
}

pub fn select_features(
    biome_ids: &[u8],
    step: usize,
    order: Option<&FeatureOrder>,
) -> Vec<(usize, PlacedFeature)> {
    if let Some(order) = order {
        if order.complete {
            if !biome_ids.iter().any(|biome| order.biomes.contains(biome)) {
                return Vec::new();
            }
            let features = order.per_step.get(step).into_iter().flatten();
            return features.copied().enumerate().collect();
        }
        return select_features_for_dimension(biome_ids, step, &order.biomes, &order.per_step);
    }
    if biome_ids.iter().any(|b| NETHER_BIOME_IDS.contains(b)) {
        select_features_for_dimension(
            biome_ids,
            step,
            &NETHER_BIOME_IDS,
            &NETHER_FEATURES_PER_STEP,
        )
    } else if biome_ids.iter().any(|b| END_BIOME_IDS.contains(b)) {
        select_features_for_dimension(biome_ids, step, &END_BIOME_IDS, &END_FEATURES_PER_STEP)
    } else {
        select_features_for_dimension(
            biome_ids,
            step,
            &OVERWORLD_BIOME_IDS,
            &OVERWORLD_FEATURES_PER_STEP,
        )
    }
}

fn select_features_for_dimension(
    biome_ids: &[u8],
    step: usize,
    allowed_biomes: &HashSet<u8>,
    features_per_step: &[Vec<PlacedFeature>],
) -> Vec<(usize, PlacedFeature)> {
    let mut selected = HashSet::new();

    for biome_id in biome_ids {
        if !allowed_biomes.contains(biome_id) {
            continue;
        }
        if let Some(features) = Biome::from_id(*biome_id).and_then(|biome| biome.features.get(step))
        {
            selected.extend(features.iter().copied());
        }
    }

    features_per_step
        .get(step)
        .into_iter()
        .flatten()
        .copied()
        .enumerate()
        .filter(|(_, feature)| selected.contains(feature))
        .collect()
}

fn sort_features_per_step(biomes: &[&Biome]) -> Vec<Vec<PlacedFeature>> {
    let mut feature_indices = HashMap::new();
    let mut edges: BTreeMap<FeatureData, BTreeSet<FeatureData>> = BTreeMap::new();
    let mut max_steps = 0;

    for biome in biomes {
        // A data pack's redefinition of the biome, once installed.
        let biome = Biome::from_id(biome.id).unwrap_or(biome);
        max_steps = max_steps.max(biome.features.len());
        let mut biome_features = Vec::new();

        for (step, features) in biome.features.iter().enumerate() {
            for &feature in *features {
                let next_index = feature_indices.len();
                let encounter_index = *feature_indices.entry(feature).or_insert(next_index);
                let data = FeatureData {
                    step,
                    encounter_index,
                    feature,
                };
                edges.entry(data).or_default();
                biome_features.push(data);
            }
        }

        for pair in biome_features.windows(2) {
            edges.entry(pair[0]).or_default().insert(pair[1]);
        }
    }

    let mut discovered = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    let mut sorted = Vec::with_capacity(edges.len());
    for &feature in edges.keys() {
        visit_feature(feature, &edges, &mut discovered, &mut visiting, &mut sorted);
    }
    sorted.reverse();

    let mut per_step = vec![Vec::new(); max_steps];
    for feature in sorted {
        per_step[feature.step].push(feature.feature);
    }
    per_step
}

fn visit_feature(
    feature: FeatureData,
    edges: &BTreeMap<FeatureData, BTreeSet<FeatureData>>,
    discovered: &mut BTreeSet<FeatureData>,
    visiting: &mut BTreeSet<FeatureData>,
    sorted: &mut Vec<FeatureData>,
) {
    if discovered.contains(&feature) {
        return;
    }
    assert!(
        visiting.insert(feature),
        "feature order cycle contains {feature:?}"
    );
    if let Some(next_features) = edges.get(&feature) {
        for &next in next_features {
            visit_feature(next, edges, discovered, visiting, sorted);
        }
    }
    visiting.remove(&feature);
    discovered.insert(feature);
    sorted.push(feature);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_data::tag::Taggable;

    /// A biome the list lacks gets no features and shifts the indices of the others.
    #[test]
    fn every_overworld_biome_is_ordered() {
        for biome in Biome::all() {
            if biome.has_tag(&pumpkin_data::tag::WorldgenBiome::MINECRAFT_IS_OVERWORLD) {
                assert!(
                    OVERWORLD_BIOME_IDS.contains(&biome.id),
                    "{} is missing",
                    biome.registry_id
                );
            }
        }
    }

    #[test]
    fn dry_grass_uses_vanilla_global_feature_index() {
        let step = &OVERWORLD_FEATURES_PER_STEP[9];
        assert_eq!(
            step.iter()
                .position(|feature| *feature == PlacedFeature::PatchDryGrassDesert),
            Some(72)
        );
        assert_eq!(
            step.iter()
                .position(|feature| *feature == PlacedFeature::PatchDryGrassBadlands),
            Some(74)
        );
        assert_eq!(
            step.iter()
                .position(|feature| *feature == PlacedFeature::TreesJungle),
            Some(10)
        );
    }

    #[test]
    fn biome_selection_keeps_global_indices_and_order() {
        let selected = select_features(&[Biome::SAVANNA.id, Biome::DESERT.id], 9, None);
        assert!(selected.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(selected.contains(&(72, PlacedFeature::PatchDryGrassDesert)));
        assert!(
            !selected
                .iter()
                .any(|(_, feature)| { *feature == PlacedFeature::PatchDryGrassBadlands })
        );

        let savanna_grass = selected
            .iter()
            .find(|(_, feature)| *feature == PlacedFeature::PatchGrassSavanna)
            .expect("savanna grass must be selected");
        assert_eq!(savanna_grass.0, 15);
    }

    #[test]
    fn selection_deduplicates_biomes_from_neighbor_chunks() {
        let once = select_features(&[Biome::DESERT.id], 9, None);
        let repeated = select_features(
            &[Biome::DESERT.id, Biome::DESERT.id, Biome::DESERT.id],
            9,
            None,
        );
        assert_eq!(once, repeated);
    }

    #[test]
    fn non_overworld_selection_preserves_local_indexing() {
        let selected = select_features(&[Biome::NETHER_WASTES.id], 9, None);
        assert!(!selected.is_empty());
        assert!(
            selected
                .iter()
                .enumerate()
                .all(|(index, (feature_index, _))| index == *feature_index)
        );
    }
}
