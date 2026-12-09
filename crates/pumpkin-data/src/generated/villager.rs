/* This file is generated. Do not edit manually. */
use serde::Serialize;
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct VillagerTradeItem {
    pub item: &'static crate::item::Item,
    pub count: i32,
}
#[derive(Clone, Copy, PartialEq)]
pub struct VillagerTrade {
    pub wants: VillagerTradeItem,
    pub wants_b: Option<VillagerTradeItem>,
    pub gives: VillagerTradeItem,
    pub max_uses: i32,
    pub xp: i32,
    pub price_multiplier: f32,
    pub modifier: VillagerTradeModifier,
    pub allowed_types: &'static [VillagerType],
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VillagerTradeModifier {
    None,
    EnchantRandomly,
    EnchantWithLevels { min: i32, max: i32 },
    ExplorationMap { destination: &'static str },
    RandomDyes,
    RandomPotion,
    SuspiciousStew(&'static [(&'static str, i32)]),
    Potion(&'static str),
}
#[derive(Clone, Copy, PartialEq)]
pub struct VillagerTradeSet {
    pub trades: &'static [VillagerTrade],
    pub amount: i32,
}
pub const TRADES_ARMORER_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COAL,
            count: 15i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 7i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_LEGGINGS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_BOOTS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_HELMET,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 9i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_CHESTPLATE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_ARMORER_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::IRON_INGOT,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 36i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BELL,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CHAINMAIL_BOOTS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CHAINMAIL_LEGGINGS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_ARMORER_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::LAVA_BUCKET,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CHAINMAIL_HELMET,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CHAINMAIL_CHESTPLATE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SHIELD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_ARMORER_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 14i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_LEGGINGS,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 15i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_BOOTS,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 15i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
];
pub const TRADES_ARMORER_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_HELMET,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 30i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 16i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_CHESTPLATE,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 30i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
];
pub const TRADES_BUTCHER_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::CHICKEN,
            count: 14i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::PORKCHOP,
            count: 7i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::RABBIT,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RABBIT_STEW,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_BUTCHER_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COAL,
            count: 15i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::COOKED_PORKCHOP,
            count: 5i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::COOKED_CHICKEN,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_BUTCHER_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::MUTTON,
            count: 7i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BEEF,
            count: 10i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_BUTCHER_LEVEL_4: &[VillagerTrade] = &[VillagerTrade {
    wants: VillagerTradeItem {
        item: &crate::item::Item::DRIED_KELP_BLOCK,
        count: 10i32,
    },
    wants_b: None,
    gives: VillagerTradeItem {
        item: &crate::item::Item::EMERALD,
        count: 1i32,
    },
    max_uses: 12i32,
    xp: 30i32,
    price_multiplier: 0.05f32,
    modifier: VillagerTradeModifier::None,
    allowed_types: &[],
}];
pub const TRADES_BUTCHER_LEVEL_5: &[VillagerTrade] = &[VillagerTrade {
    wants: VillagerTradeItem {
        item: &crate::item::Item::SWEET_BERRIES,
        count: 10i32,
    },
    wants_b: None,
    gives: VillagerTradeItem {
        item: &crate::item::Item::EMERALD,
        count: 1i32,
    },
    max_uses: 12i32,
    xp: 30i32,
    price_multiplier: 0.05f32,
    modifier: VillagerTradeModifier::None,
    allowed_types: &[],
}];
pub const TRADES_CARTOGRAPHER_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::PAPER,
            count: 24i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 7i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_CARTOGRAPHER_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GLASS_PANE,
            count: 11i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::TAIGA_VILLAGE_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_taiga_village_maps",
        },
        allowed_types: &[
            VillagerType::Swamp,
            VillagerType::Snow,
            VillagerType::Plains,
        ],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::SWAMP_HUT_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_swamp_hut_maps",
        },
        allowed_types: &[
            VillagerType::Taiga,
            VillagerType::Snow,
            VillagerType::Jungle,
        ],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::SNOWY_VILLAGE_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_snowy_village_maps",
        },
        allowed_types: &[VillagerType::Taiga, VillagerType::Swamp],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::SAVANNA_VILLAGE_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_savanna_village_maps",
        },
        allowed_types: &[
            VillagerType::Plains,
            VillagerType::Jungle,
            VillagerType::Desert,
        ],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::PLAINS_VILLAGE_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_plains_village_maps",
        },
        allowed_types: &[
            VillagerType::Taiga,
            VillagerType::Snow,
            VillagerType::Savanna,
            VillagerType::Desert,
        ],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::JUNGLE_PYRAMID_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_jungle_pyramid_maps",
        },
        allowed_types: &[
            VillagerType::Swamp,
            VillagerType::Savanna,
            VillagerType::Desert,
        ],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::DESERT_VILLAGE_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_desert_village_maps",
        },
        allowed_types: &[VillagerType::Savanna, VillagerType::Jungle],
    },
];
pub const TRADES_CARTOGRAPHER_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 13i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::OCEAN_MONUMENT_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_ocean_monument_maps",
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 12i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::BURIED_TRIAL_CHAMBERS_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_buried_trial_chambers_maps",
        },
        allowed_types: &[],
    },
];
pub const TRADES_CARTOGRAPHER_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 7i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ITEM_FRAME,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Snow, VillagerType::Plains],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Savanna, VillagerType::Desert],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Savanna],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Snow, VillagerType::Taiga],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Snow, VillagerType::Swamp],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Plains, VillagerType::Jungle],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Desert, VillagerType::Taiga],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Taiga, VillagerType::Plains],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Desert],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Desert, VillagerType::Snow],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Taiga, VillagerType::Swamp],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Plains, VillagerType::Jungle],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[
            VillagerType::Desert,
            VillagerType::Savanna,
            VillagerType::Jungle,
        ],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Snow, VillagerType::Savanna],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Swamp],
    },
];
pub const TRADES_CARTOGRAPHER_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 8i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GLOBE_BANNER_PATTERN,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 14i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::WOODLAND_MANSION_MAP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::ExplorationMap {
            destination: "#minecraft:on_woodland_mansion_maps",
        },
        allowed_types: &[],
    },
];
pub const TRADES_CLERIC_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::ROTTEN_FLESH,
            count: 32i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::REDSTONE,
            count: 2i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_CLERIC_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GOLD_INGOT,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LAPIS_LAZULI,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_CLERIC_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::RABBIT_FOOT,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GLOWSTONE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_CLERIC_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::TURTLE_SCUTE,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GLASS_BOTTLE,
            count: 9i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ENDER_PEARL,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_CLERIC_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::NETHER_WART,
            count: 22i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EXPERIENCE_BOTTLE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FARMER_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::WHEAT,
            count: 20i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::POTATO,
            count: 26i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::CARROT,
            count: 22i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BEETROOT,
            count: 15i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BREAD,
            count: 6i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FARMER_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::PUMPKIN,
            count: 6i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PUMPKIN_PIE,
            count: 4i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::APPLE,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FARMER_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::COOKIE,
            count: 18i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::MELON,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FARMER_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CAKE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SUSPICIOUS_STEW,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::SuspiciousStew(&[
            ("minecraft:night_vision", 5i32),
            ("minecraft:jump_boost", 8i32),
            ("minecraft:weakness", 7i32),
            ("minecraft:blindness", 6i32),
            ("minecraft:poison", 14i32),
            ("minecraft:saturation", 7i32),
        ]),
        allowed_types: &[],
    },
];
pub const TRADES_FARMER_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GOLDEN_CARROT,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GLISTERING_MELON_SLICE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FISHERMAN_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::STRING,
            count: 20i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COAL,
            count: 10i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COD,
            count: 6i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::COOKED_COD,
            count: 6i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::COD_BUCKET,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FISHERMAN_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COD,
            count: 15i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::SALMON,
            count: 6i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::COOKED_SALMON,
            count: 6i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CAMPFIRE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FISHERMAN_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::SALMON,
            count: 13i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::FISHING_ROD,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
];
pub const TRADES_FISHERMAN_LEVEL_4: &[VillagerTrade] = &[VillagerTrade {
    wants: VillagerTradeItem {
        item: &crate::item::Item::TROPICAL_FISH,
        count: 6i32,
    },
    wants_b: None,
    gives: VillagerTradeItem {
        item: &crate::item::Item::EMERALD,
        count: 1i32,
    },
    max_uses: 12i32,
    xp: 30i32,
    price_multiplier: 0.05f32,
    modifier: VillagerTradeModifier::None,
    allowed_types: &[],
}];
pub const TRADES_FISHERMAN_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::PUFFERFISH,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::OAK_BOAT,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Plains],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::SPRUCE_BOAT,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Taiga, VillagerType::Snow],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::JUNGLE_BOAT,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Desert, VillagerType::Jungle],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::ACACIA_BOAT,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Savanna],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::DARK_OAK_BOAT,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[VillagerType::Swamp],
    },
];
pub const TRADES_FLETCHER_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::STICK,
            count: 32i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ARROW,
            count: 16i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GRAVEL,
            count: 10i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::FLINT,
            count: 10i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FLETCHER_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::FLINT,
            count: 26i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BOW,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FLETCHER_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::STRING,
            count: 14i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CROSSBOW,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_FLETCHER_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::FEATHER,
            count: 24i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BOW,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
];
pub const TRADES_FLETCHER_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::TRIPWIRE_HOOK,
            count: 8i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CROSSBOW,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::ARROW,
            count: 5i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::TIPPED_ARROW,
            count: 5i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::RandomPotion,
        allowed_types: &[],
    },
];
pub const TRADES_LEATHERWORKER_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::LEATHER,
            count: 6i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LEATHER_LEGGINGS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::RandomDyes,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 7i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LEATHER_CHESTPLATE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::RandomDyes,
        allowed_types: &[],
    },
];
pub const TRADES_LEATHERWORKER_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::FLINT,
            count: 26i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LEATHER_HELMET,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::RandomDyes,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LEATHER_BOOTS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::RandomDyes,
        allowed_types: &[],
    },
];
pub const TRADES_LEATHERWORKER_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::RABBIT_HIDE,
            count: 9i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 7i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LEATHER_CHESTPLATE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::RandomDyes,
        allowed_types: &[],
    },
];
pub const TRADES_LEATHERWORKER_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::TURTLE_SCUTE,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 6i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LEATHER_HORSE_ARMOR,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::RandomDyes,
        allowed_types: &[],
    },
];
pub const TRADES_LEATHERWORKER_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 6i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SADDLE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LEATHER_HELMET,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::RandomDyes,
        allowed_types: &[],
    },
];
pub const TRADES_LIBRARIAN_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::PAPER,
            count: 24i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 0i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::BOOK,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::ENCHANTED_BOOK,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantRandomly,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 9i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BOOKSHELF,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_LIBRARIAN_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BOOK,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 0i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::BOOK,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::ENCHANTED_BOOK,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantRandomly,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LANTERN,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_LIBRARIAN_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::INK_SAC,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 0i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::BOOK,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::ENCHANTED_BOOK,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantRandomly,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GLASS,
            count: 4i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_LIBRARIAN_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::WRITABLE_BOOK,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 0i32,
        },
        wants_b: Some(VillagerTradeItem {
            item: &crate::item::Item::BOOK,
            count: 1i32,
        }),
        gives: VillagerTradeItem {
            item: &crate::item::Item::ENCHANTED_BOOK,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantRandomly,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CLOCK,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::COMPASS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_LIBRARIAN_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_CANDLE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_CANDLE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_MASON_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::CLAY_BALL,
            count: 10i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BRICK,
            count: 10i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_MASON_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::STONE,
            count: 20i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CHISELED_STONE_BRICKS,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_MASON_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GRANITE,
            count: 16i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::ANDESITE,
            count: 16i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::DIORITE,
            count: 16i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DRIPSTONE_BLOCK,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POLISHED_ANDESITE,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POLISHED_DIORITE,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POLISHED_GRANITE,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_MASON_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::QUARTZ,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_GLAZED_TERRACOTTA,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_MASON_LEVEL_5: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::QUARTZ_PILLAR,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::QUARTZ_BLOCK,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_SHEPHERD_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::WHITE_WOOL,
            count: 18i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BROWN_WOOL,
            count: 18i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GRAY_WOOL,
            count: 18i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BLACK_WOOL,
            count: 18i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SHEARS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_SHEPHERD_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::WHITE_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GRAY_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BLACK_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::LIME_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_WOOL,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_CARPET,
            count: 4i32,
        },
        max_uses: 16i32,
        xp: 5i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_SHEPHERD_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::RED_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::PINK_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_BED,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_SHEPHERD_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BROWN_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BLUE_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::GREEN_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::CYAN_DYE,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_BANNER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 15i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_SHEPHERD_LEVEL_5: &[VillagerTrade] = &[VillagerTrade {
    wants: VillagerTradeItem {
        item: &crate::item::Item::EMERALD,
        count: 2i32,
    },
    wants_b: None,
    gives: VillagerTradeItem {
        item: &crate::item::Item::PAINTING,
        count: 3i32,
    },
    max_uses: 12i32,
    xp: 30i32,
    price_multiplier: 0.05f32,
    modifier: VillagerTradeModifier::None,
    allowed_types: &[],
}];
pub const TRADES_TOOLSMITH_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COAL,
            count: 15i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::STONE_AXE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::STONE_SHOVEL,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::STONE_PICKAXE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::STONE_HOE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_TOOLSMITH_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::IRON_INGOT,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 36i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BELL,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_TOOLSMITH_LEVEL_3: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::FLINT,
            count: 30i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 20i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_AXE,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_SHOVEL,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_PICKAXE,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_HOE,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 10i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_TOOLSMITH_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_AXE,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 15i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_SHOVEL,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 15i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_TOOLSMITH_LEVEL_5: &[VillagerTrade] = &[VillagerTrade {
    wants: VillagerTradeItem {
        item: &crate::item::Item::EMERALD,
        count: 13i32,
    },
    wants_b: None,
    gives: VillagerTradeItem {
        item: &crate::item::Item::DIAMOND_PICKAXE,
        count: 1i32,
    },
    max_uses: 3i32,
    xp: 30i32,
    price_multiplier: 0.2f32,
    modifier: VillagerTradeModifier::EnchantWithLevels {
        min: 5i32,
        max: 19i32,
    },
    allowed_types: &[],
}];
pub const TRADES_WANDERING_TRADER_BUYING: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::POTION,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::WATER_BUCKET,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::MILK_BUCKET,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::FERMENTED_SPIDER_EYE,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::BAKED_POTATO,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::HAY_BLOCK,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_WANDERING_TRADER_COMMON: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MAGENTA_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_BLUE_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::YELLOW_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIME_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GRAY_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LIGHT_GRAY_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CYAN_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PURPLE_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GREEN_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLACK_DYE,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::TROPICAL_FISH_BUCKET,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PUFFERFISH_BUCKET,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SEA_PICKLE,
            count: 1i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SLIME_BALL,
            count: 1i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GLOWSTONE,
            count: 1i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::NAUTILUS_SHELL,
            count: 1i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::FERN,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SUGAR_CANE,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PUMPKIN,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::KELP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CACTUS,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DANDELION,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POPPY,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_ORCHID,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ALLIUM,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::AZURE_BLUET,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_TULIP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ORANGE_TULIP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHITE_TULIP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PINK_TULIP,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::OXEYE_DAISY,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CORNFLOWER,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LILY_OF_THE_VALLEY,
            count: 1i32,
        },
        max_uses: 7i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::OPEN_EYEBLOSSOM,
            count: 1i32,
        },
        max_uses: 7i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WHEAT_SEEDS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BEETROOT_SEEDS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PUMPKIN_SEEDS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MELON_SEEDS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ACACIA_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BIRCH_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DARK_OAK_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::JUNGLE_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::OAK_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SPRUCE_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CHERRY_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PALE_OAK_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MANGROVE_PROPAGULE,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POPLAR_SAPLING,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BRAIN_CORAL_BLOCK,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BUBBLE_CORAL_BLOCK,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::FIRE_CORAL_BLOCK,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::HORN_CORAL_BLOCK,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::TUBE_CORAL_BLOCK,
            count: 1i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::VINE,
            count: 3i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PALE_HANGING_MOSS,
            count: 3i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BROWN_MUSHROOM,
            count: 3i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_MUSHROOM,
            count: 3i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::LILY_PAD,
            count: 5i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SMALL_DRIPLEAF,
            count: 2i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SAND,
            count: 8i32,
        },
        max_uses: 8i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::RED_SAND,
            count: 4i32,
        },
        max_uses: 6i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POINTED_DRIPSTONE,
            count: 2i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SULFUR_SPIKE,
            count: 2i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ICICLE,
            count: 2i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ROOTED_DIRT,
            count: 2i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MOSS_BLOCK,
            count: 2i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PALE_MOSS_BLOCK,
            count: 2i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::WILDFLOWERS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::TALL_DRY_GRASS,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::FIREFLY_BUSH,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GOLDEN_DANDELION,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::NAME_TAG,
            count: 1i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SHELF_MUSHROOM,
            count: 3i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ICE_CRYSTAL,
            count: 1i32,
        },
        max_uses: 5i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_WANDERING_TRADER_UNCOMMON: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PACKED_ICE,
            count: 1i32,
        },
        max_uses: 6i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 6i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BLUE_ICE,
            count: 1i32,
        },
        max_uses: 6i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::GUNPOWDER,
            count: 4i32,
        },
        max_uses: 2i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PODZOL,
            count: 3i32,
        },
        max_uses: 6i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::ACACIA_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BIRCH_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DARK_OAK_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::JUNGLE_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::OAK_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::SPRUCE_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::CHERRY_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::MANGROVE_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::PALE_OAK_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POPLAR_LOG,
            count: 8i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_PICKAXE,
            count: 1i32,
        },
        max_uses: 1i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 5i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::POTION,
            count: 1i32,
        },
        max_uses: 1i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::Potion("minecraft:long_invisibility"),
        allowed_types: &[],
    },
];
pub const TRADES_WEAPONSMITH_LEVEL_1: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::COAL,
            count: 15i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 16i32,
        xp: 2i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 3i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_AXE,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 2i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::IRON_SWORD,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 2i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
];
pub const TRADES_WEAPONSMITH_LEVEL_2: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::IRON_INGOT,
            count: 4i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 10i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 36i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::BELL,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 5i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_WEAPONSMITH_LEVEL_3: &[VillagerTrade] = &[VillagerTrade {
    wants: VillagerTradeItem {
        item: &crate::item::Item::FLINT,
        count: 24i32,
    },
    wants_b: None,
    gives: VillagerTradeItem {
        item: &crate::item::Item::EMERALD,
        count: 1i32,
    },
    max_uses: 12i32,
    xp: 20i32,
    price_multiplier: 0.05f32,
    modifier: VillagerTradeModifier::None,
    allowed_types: &[],
}];
pub const TRADES_WEAPONSMITH_LEVEL_4: &[VillagerTrade] = &[
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 12i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND_AXE,
            count: 1i32,
        },
        max_uses: 3i32,
        xp: 15i32,
        price_multiplier: 0.2f32,
        modifier: VillagerTradeModifier::EnchantWithLevels {
            min: 5i32,
            max: 19i32,
        },
        allowed_types: &[],
    },
    VillagerTrade {
        wants: VillagerTradeItem {
            item: &crate::item::Item::DIAMOND,
            count: 1i32,
        },
        wants_b: None,
        gives: VillagerTradeItem {
            item: &crate::item::Item::EMERALD,
            count: 1i32,
        },
        max_uses: 12i32,
        xp: 30i32,
        price_multiplier: 0.05f32,
        modifier: VillagerTradeModifier::None,
        allowed_types: &[],
    },
];
pub const TRADES_WEAPONSMITH_LEVEL_5: &[VillagerTrade] = &[VillagerTrade {
    wants: VillagerTradeItem {
        item: &crate::item::Item::EMERALD,
        count: 8i32,
    },
    wants_b: None,
    gives: VillagerTradeItem {
        item: &crate::item::Item::DIAMOND_SWORD,
        count: 1i32,
    },
    max_uses: 3i32,
    xp: 30i32,
    price_multiplier: 0.2f32,
    modifier: VillagerTradeModifier::EnchantWithLevels {
        min: 5i32,
        max: 19i32,
    },
    allowed_types: &[],
}];
#[doc = r" The vanilla `trade_set` files, by id, as JSON."]
pub static VANILLA_TRADE_SETS: &[(&str, &str)] = &[
    (
        "minecraft:armorer/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/armorer/level_1\",\"trades\":\"#minecraft:armorer/level_1\"}",
    ),
    (
        "minecraft:armorer/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/armorer/level_2\",\"trades\":\"#minecraft:armorer/level_2\"}",
    ),
    (
        "minecraft:armorer/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/armorer/level_3\",\"trades\":\"#minecraft:armorer/level_3\"}",
    ),
    (
        "minecraft:armorer/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/armorer/level_4\",\"trades\":\"#minecraft:armorer/level_4\"}",
    ),
    (
        "minecraft:armorer/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/armorer/level_5\",\"trades\":\"#minecraft:armorer/level_5\"}",
    ),
    (
        "minecraft:butcher/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/butcher/level_1\",\"trades\":\"#minecraft:butcher/level_1\"}",
    ),
    (
        "minecraft:butcher/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/butcher/level_2\",\"trades\":\"#minecraft:butcher/level_2\"}",
    ),
    (
        "minecraft:butcher/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/butcher/level_3\",\"trades\":\"#minecraft:butcher/level_3\"}",
    ),
    (
        "minecraft:butcher/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/butcher/level_4\",\"trades\":\"#minecraft:butcher/level_4\"}",
    ),
    (
        "minecraft:butcher/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/butcher/level_5\",\"trades\":\"#minecraft:butcher/level_5\"}",
    ),
    (
        "minecraft:cartographer/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cartographer/level_1\",\"trades\":\"#minecraft:cartographer/level_1\"}",
    ),
    (
        "minecraft:cartographer/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cartographer/level_2\",\"trades\":\"#minecraft:cartographer/level_2\"}",
    ),
    (
        "minecraft:cartographer/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cartographer/level_3\",\"trades\":\"#minecraft:cartographer/level_3\"}",
    ),
    (
        "minecraft:cartographer/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cartographer/level_4\",\"trades\":\"#minecraft:cartographer/level_4\"}",
    ),
    (
        "minecraft:cartographer/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cartographer/level_5\",\"trades\":\"#minecraft:cartographer/level_5\"}",
    ),
    (
        "minecraft:cleric/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cleric/level_1\",\"trades\":\"#minecraft:cleric/level_1\"}",
    ),
    (
        "minecraft:cleric/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cleric/level_2\",\"trades\":\"#minecraft:cleric/level_2\"}",
    ),
    (
        "minecraft:cleric/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cleric/level_3\",\"trades\":\"#minecraft:cleric/level_3\"}",
    ),
    (
        "minecraft:cleric/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cleric/level_4\",\"trades\":\"#minecraft:cleric/level_4\"}",
    ),
    (
        "minecraft:cleric/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/cleric/level_5\",\"trades\":\"#minecraft:cleric/level_5\"}",
    ),
    (
        "minecraft:farmer/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/farmer/level_1\",\"trades\":\"#minecraft:farmer/level_1\"}",
    ),
    (
        "minecraft:farmer/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/farmer/level_2\",\"trades\":\"#minecraft:farmer/level_2\"}",
    ),
    (
        "minecraft:farmer/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/farmer/level_3\",\"trades\":\"#minecraft:farmer/level_3\"}",
    ),
    (
        "minecraft:farmer/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/farmer/level_4\",\"trades\":\"#minecraft:farmer/level_4\"}",
    ),
    (
        "minecraft:farmer/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/farmer/level_5\",\"trades\":\"#minecraft:farmer/level_5\"}",
    ),
    (
        "minecraft:fisherman/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fisherman/level_1\",\"trades\":\"#minecraft:fisherman/level_1\"}",
    ),
    (
        "minecraft:fisherman/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fisherman/level_2\",\"trades\":\"#minecraft:fisherman/level_2\"}",
    ),
    (
        "minecraft:fisherman/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fisherman/level_3\",\"trades\":\"#minecraft:fisherman/level_3\"}",
    ),
    (
        "minecraft:fisherman/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fisherman/level_4\",\"trades\":\"#minecraft:fisherman/level_4\"}",
    ),
    (
        "minecraft:fisherman/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fisherman/level_5\",\"trades\":\"#minecraft:fisherman/level_5\"}",
    ),
    (
        "minecraft:fletcher/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fletcher/level_1\",\"trades\":\"#minecraft:fletcher/level_1\"}",
    ),
    (
        "minecraft:fletcher/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fletcher/level_2\",\"trades\":\"#minecraft:fletcher/level_2\"}",
    ),
    (
        "minecraft:fletcher/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fletcher/level_3\",\"trades\":\"#minecraft:fletcher/level_3\"}",
    ),
    (
        "minecraft:fletcher/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fletcher/level_4\",\"trades\":\"#minecraft:fletcher/level_4\"}",
    ),
    (
        "minecraft:fletcher/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/fletcher/level_5\",\"trades\":\"#minecraft:fletcher/level_5\"}",
    ),
    (
        "minecraft:leatherworker/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/leatherworker/level_1\",\"trades\":\"#minecraft:leatherworker/level_1\"}",
    ),
    (
        "minecraft:leatherworker/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/leatherworker/level_2\",\"trades\":\"#minecraft:leatherworker/level_2\"}",
    ),
    (
        "minecraft:leatherworker/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/leatherworker/level_3\",\"trades\":\"#minecraft:leatherworker/level_3\"}",
    ),
    (
        "minecraft:leatherworker/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/leatherworker/level_4\",\"trades\":\"#minecraft:leatherworker/level_4\"}",
    ),
    (
        "minecraft:leatherworker/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/leatherworker/level_5\",\"trades\":\"#minecraft:leatherworker/level_5\"}",
    ),
    (
        "minecraft:librarian/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/librarian/level_1\",\"trades\":\"#minecraft:librarian/level_1\"}",
    ),
    (
        "minecraft:librarian/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/librarian/level_2\",\"trades\":\"#minecraft:librarian/level_2\"}",
    ),
    (
        "minecraft:librarian/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/librarian/level_3\",\"trades\":\"#minecraft:librarian/level_3\"}",
    ),
    (
        "minecraft:librarian/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/librarian/level_4\",\"trades\":\"#minecraft:librarian/level_4\"}",
    ),
    (
        "minecraft:librarian/level_5",
        "{\"amount\":3,\"random_sequence\":\"minecraft:trade_set/librarian/level_5\",\"trades\":\"#minecraft:librarian/level_5\"}",
    ),
    (
        "minecraft:mason/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/mason/level_1\",\"trades\":\"#minecraft:mason/level_1\"}",
    ),
    (
        "minecraft:mason/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/mason/level_2\",\"trades\":\"#minecraft:mason/level_2\"}",
    ),
    (
        "minecraft:mason/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/mason/level_3\",\"trades\":\"#minecraft:mason/level_3\"}",
    ),
    (
        "minecraft:mason/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/mason/level_4\",\"trades\":\"#minecraft:mason/level_4\"}",
    ),
    (
        "minecraft:mason/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/mason/level_5\",\"trades\":\"#minecraft:mason/level_5\"}",
    ),
    (
        "minecraft:shepherd/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/shepherd/level_1\",\"trades\":\"#minecraft:shepherd/level_1\"}",
    ),
    (
        "minecraft:shepherd/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/shepherd/level_2\",\"trades\":\"#minecraft:shepherd/level_2\"}",
    ),
    (
        "minecraft:shepherd/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/shepherd/level_3\",\"trades\":\"#minecraft:shepherd/level_3\"}",
    ),
    (
        "minecraft:shepherd/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/shepherd/level_4\",\"trades\":\"#minecraft:shepherd/level_4\"}",
    ),
    (
        "minecraft:shepherd/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/shepherd/level_5\",\"trades\":\"#minecraft:shepherd/level_5\"}",
    ),
    (
        "minecraft:toolsmith/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/toolsmith/level_1\",\"trades\":\"#minecraft:toolsmith/level_1\"}",
    ),
    (
        "minecraft:toolsmith/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/toolsmith/level_2\",\"trades\":\"#minecraft:toolsmith/level_2\"}",
    ),
    (
        "minecraft:toolsmith/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/toolsmith/level_3\",\"trades\":\"#minecraft:toolsmith/level_3\"}",
    ),
    (
        "minecraft:toolsmith/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/toolsmith/level_4\",\"trades\":\"#minecraft:toolsmith/level_4\"}",
    ),
    (
        "minecraft:toolsmith/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/toolsmith/level_5\",\"trades\":\"#minecraft:toolsmith/level_5\"}",
    ),
    (
        "minecraft:wandering_trader/buying",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/wandering_trader/buying\",\"trades\":\"#minecraft:wandering_trader/buying\"}",
    ),
    (
        "minecraft:wandering_trader/common",
        "{\"amount\":5,\"random_sequence\":\"minecraft:trade_set/wandering_trader/common\",\"trades\":\"#minecraft:wandering_trader/common\"}",
    ),
    (
        "minecraft:wandering_trader/uncommon",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/wandering_trader/uncommon\",\"trades\":\"#minecraft:wandering_trader/uncommon\"}",
    ),
    (
        "minecraft:weaponsmith/level_1",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/weaponsmith/level_1\",\"trades\":\"#minecraft:weaponsmith/level_1\"}",
    ),
    (
        "minecraft:weaponsmith/level_2",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/weaponsmith/level_2\",\"trades\":\"#minecraft:weaponsmith/level_2\"}",
    ),
    (
        "minecraft:weaponsmith/level_3",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/weaponsmith/level_3\",\"trades\":\"#minecraft:weaponsmith/level_3\"}",
    ),
    (
        "minecraft:weaponsmith/level_4",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/weaponsmith/level_4\",\"trades\":\"#minecraft:weaponsmith/level_4\"}",
    ),
    (
        "minecraft:weaponsmith/level_5",
        "{\"amount\":2,\"random_sequence\":\"minecraft:trade_set/weaponsmith/level_5\",\"trades\":\"#minecraft:weaponsmith/level_5\"}",
    ),
];
#[doc = r" The vanilla `villager_trade` files, by id, as JSON."]
pub static VANILLA_VILLAGER_TRADES: &[(&str, &str)] = &[
    (
        "minecraft:armorer/1/emerald_iron_boots",
        "{\"gives\":{\"id\":\"minecraft:iron_boots\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:armorer/1/emerald_iron_chestplate",
        "{\"gives\":{\"id\":\"minecraft:iron_chestplate\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":9,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:armorer/1/emerald_iron_helmet",
        "{\"gives\":{\"id\":\"minecraft:iron_helmet\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:armorer/1/emerald_iron_leggings",
        "{\"gives\":{\"id\":\"minecraft:iron_leggings\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":7,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:armorer/2/emerald_chainmail_boots",
        "{\"gives\":{\"id\":\"minecraft:chainmail_boots\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:armorer/2/emerald_chainmail_leggings",
        "{\"gives\":{\"id\":\"minecraft:chainmail_leggings\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:armorer/3/diamond_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:diamond\"},\"xp\":20}",
    ),
    (
        "minecraft:armorer/3/emerald_chainmail_chestplate",
        "{\"gives\":{\"id\":\"minecraft:chainmail_chestplate\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:armorer/3/emerald_chainmail_helmet",
        "{\"gives\":{\"id\":\"minecraft:chainmail_helmet\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:armorer/3/emerald_shield",
        "{\"gives\":{\"id\":\"minecraft:shield\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:armorer/3/lava_bucket_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:lava_bucket\"},\"xp\":20}",
    ),
    (
        "minecraft:armorer/4/emerald_enchanted_diamond_boots",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_boots\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_boots\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:armorer/4/emerald_enchanted_diamond_leggings",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_leggings\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_leggings\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":14,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:armorer/5/emerald_enchanted_diamond_chestplate",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_chestplate\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_chestplate\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":16,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:armorer/5/emerald_enchanted_diamond_helmet",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_helmet\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_helmet\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:butcher/1/chicken_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":14,\"id\":\"minecraft:chicken\"},\"xp\":2}",
    ),
    (
        "minecraft:butcher/1/emerald_rabbit_stew",
        "{\"gives\":{\"id\":\"minecraft:rabbit_stew\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:butcher/1/porkchop_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":7,\"id\":\"minecraft:porkchop\"},\"xp\":2}",
    ),
    (
        "minecraft:butcher/1/rabbit_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:rabbit\"},\"xp\":2}",
    ),
    (
        "minecraft:butcher/2/coal_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":15,\"id\":\"minecraft:coal\"},\"xp\":2}",
    ),
    (
        "minecraft:butcher/2/emerald_cooked_chicken",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:cooked_chicken\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:butcher/2/emerald_cooked_porkchop",
        "{\"gives\":{\"count\":5,\"id\":\"minecraft:cooked_porkchop\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:butcher/3/beef_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":10,\"id\":\"minecraft:beef\"},\"xp\":20}",
    ),
    (
        "minecraft:butcher/3/mutton_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":7,\"id\":\"minecraft:mutton\"},\"xp\":20}",
    ),
    (
        "minecraft:butcher/4/dried_kelp_block_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":10,\"id\":\"minecraft:dried_kelp_block\"},\"xp\":30}",
    ),
    (
        "minecraft:butcher/5/sweet_berries_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":10,\"id\":\"minecraft:sweet_berries\"},\"xp\":30}",
    ),
    (
        "minecraft:cartographer/1/emerald_map",
        "{\"gives\":{\"id\":\"minecraft:map\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":7,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:cartographer/1/paper_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":24,\"id\":\"minecraft:paper\"},\"xp\":2}",
    ),
    (
        "minecraft:cartographer/2/emerald_and_compass_explorer_jungle_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:jungle_temple\",\"destination\":\"#minecraft:on_jungle_pyramid_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:jungle_pyramid_map\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:swamp\",\"minecraft:savanna\",\"minecraft:desert\"]}}},\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cartographer/2/emerald_and_compass_explorer_swamp_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:swamp_hut\",\"destination\":\"#minecraft:on_swamp_hut_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:swamp_hut_map\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:taiga\",\"minecraft:snow\",\"minecraft:jungle\"]}}},\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cartographer/2/emerald_and_compass_village_desert_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:village_desert\",\"destination\":\"#minecraft:on_desert_village_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:desert_village_map\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:savanna\",\"minecraft:jungle\"]}}},\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cartographer/2/emerald_and_compass_village_plains_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:village_plains\",\"destination\":\"#minecraft:on_plains_village_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:plains_village_map\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:taiga\",\"minecraft:snow\",\"minecraft:savanna\",\"minecraft:desert\"]}}},\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cartographer/2/emerald_and_compass_village_savanna_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:village_savanna\",\"destination\":\"#minecraft:on_savanna_village_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:savanna_village_map\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:plains\",\"minecraft:jungle\",\"minecraft:desert\"]}}},\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cartographer/2/emerald_and_compass_village_snowy_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:village_snowy\",\"destination\":\"#minecraft:on_snowy_village_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:snowy_village_map\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:taiga\",\"minecraft:swamp\"]}}},\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cartographer/2/emerald_and_compass_village_taiga_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:village_taiga\",\"destination\":\"#minecraft:on_taiga_village_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:taiga_village_map\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:swamp\",\"minecraft:snow\",\"minecraft:plains\"]}}},\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cartographer/2/glass_pane_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":11,\"id\":\"minecraft:glass_pane\"},\"xp\":10}",
    ),
    (
        "minecraft:cartographer/3/compass_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:compass\"},\"xp\":20}",
    ),
    (
        "minecraft:cartographer/3/emerald_and_compass_buried_trial_chambers_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:trial_chambers\",\"destination\":\"#minecraft:on_buried_trial_chambers_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:buried_trial_chambers_map\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":12,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:cartographer/3/emerald_and_compass_ocean_monument_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"decoration\":\"minecraft:monument\",\"destination\":\"#minecraft:on_ocean_monument_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:ocean_monument_map\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":13,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:cartographer/4/emerald_black_banner",
        "{\"gives\":{\"id\":\"minecraft:black_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":\"minecraft:swamp\"}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_blue_banner",
        "{\"gives\":{\"id\":\"minecraft:blue_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:snow\",\"minecraft:taiga\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_brown_banner",
        "{\"gives\":{\"id\":\"minecraft:brown_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:plains\",\"minecraft:jungle\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_cyan_banner",
        "{\"gives\":{\"id\":\"minecraft:cyan_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:desert\",\"minecraft:snow\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_gray_banner",
        "{\"gives\":{\"id\":\"minecraft:gray_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":\"minecraft:desert\"}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_green_banner",
        "{\"gives\":{\"id\":\"minecraft:green_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:desert\",\"minecraft:savanna\",\"minecraft:jungle\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_item_frame",
        "{\"gives\":{\"id\":\"minecraft:item_frame\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":7,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_light_blue_banner",
        "{\"gives\":{\"id\":\"minecraft:light_blue_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:snow\",\"minecraft:swamp\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_lime_banner",
        "{\"gives\":{\"id\":\"minecraft:lime_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:desert\",\"minecraft:taiga\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_magenta_banner",
        "{\"gives\":{\"id\":\"minecraft:magenta_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":\"minecraft:savanna\"}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_orange_banner",
        "{\"gives\":{\"id\":\"minecraft:orange_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:savanna\",\"minecraft:desert\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_pink_banner",
        "{\"gives\":{\"id\":\"minecraft:pink_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:taiga\",\"minecraft:plains\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_purple_banner",
        "{\"gives\":{\"id\":\"minecraft:purple_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:taiga\",\"minecraft:swamp\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_red_banner",
        "{\"gives\":{\"id\":\"minecraft:red_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:snow\",\"minecraft:savanna\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_white_banner",
        "{\"gives\":{\"id\":\"minecraft:white_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:snow\",\"minecraft:plains\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/4/emerald_yellow_banner",
        "{\"gives\":{\"id\":\"minecraft:yellow_banner\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:plains\",\"minecraft:jungle\"]}}},\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cartographer/5/emerald_and_compass_woodland_mansion_map",
        "{\"additional_wants\":{\"id\":\"minecraft:compass\"},\"given_item_modifier\":[{\"type\":\"minecraft:exploration_map\",\"destination\":\"#minecraft:on_woodland_mansion_maps\",\"search_radius\":100},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"predicates\":{\"minecraft:map_id\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:woodland_mansion_map\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":14,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:cartographer/5/emerald_globe_banner_pattern",
        "{\"gives\":{\"id\":\"minecraft:globe_banner_pattern\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:cleric/1/emerald_redstone",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:redstone\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:cleric/1/rotten_flesh_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":32,\"id\":\"minecraft:rotten_flesh\"},\"xp\":2}",
    ),
    (
        "minecraft:cleric/2/emerald_lapis_lazuli",
        "{\"gives\":{\"id\":\"minecraft:lapis_lazuli\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:cleric/2/gold_ingot_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:gold_ingot\"},\"xp\":10}",
    ),
    (
        "minecraft:cleric/3/emerald_glowstone",
        "{\"gives\":{\"id\":\"minecraft:glowstone\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:cleric/3/rabbit_foot_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:rabbit_foot\"},\"xp\":20}",
    ),
    (
        "minecraft:cleric/4/emerald_ender_pearl",
        "{\"gives\":{\"id\":\"minecraft:ender_pearl\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:cleric/4/glass_bottle_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":9,\"id\":\"minecraft:glass_bottle\"},\"xp\":30}",
    ),
    (
        "minecraft:cleric/4/turtle_scute_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:turtle_scute\"},\"xp\":30}",
    ),
    (
        "minecraft:cleric/5/emerald_experience_bottle",
        "{\"gives\":{\"id\":\"minecraft:experience_bottle\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:cleric/5/nether_wart_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":22,\"id\":\"minecraft:nether_wart\"},\"xp\":30}",
    ),
    (
        "minecraft:farmer/1/beetroot_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":15,\"id\":\"minecraft:beetroot\"},\"xp\":2}",
    ),
    (
        "minecraft:farmer/1/carrot_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":22,\"id\":\"minecraft:carrot\"},\"xp\":2}",
    ),
    (
        "minecraft:farmer/1/emerald_bread",
        "{\"gives\":{\"count\":6,\"id\":\"minecraft:bread\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:farmer/1/potato_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":26,\"id\":\"minecraft:potato\"},\"xp\":2}",
    ),
    (
        "minecraft:farmer/1/wheat_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":20,\"id\":\"minecraft:wheat\"},\"xp\":2}",
    ),
    (
        "minecraft:farmer/2/emerald_apple",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:apple\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:farmer/2/emerald_pumpkin_pie",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:pumpkin_pie\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:farmer/2/pumpkin_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":6,\"id\":\"minecraft:pumpkin\"},\"xp\":10}",
    ),
    (
        "minecraft:farmer/3/emerald_cookie",
        "{\"gives\":{\"count\":18,\"id\":\"minecraft:cookie\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:farmer/3/melon_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:melon\"},\"xp\":20}",
    ),
    (
        "minecraft:farmer/4/emerald_cake",
        "{\"gives\":{\"id\":\"minecraft:cake\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:farmer/4/emerald_suspicious_stew",
        "{\"given_item_modifier\":{\"type\":\"minecraft:set_stew_effect\",\"effects\":[{\"type\":\"minecraft:night_vision\",\"duration\":5},{\"type\":\"minecraft:jump_boost\",\"duration\":8},{\"type\":\"minecraft:weakness\",\"duration\":7},{\"type\":\"minecraft:blindness\",\"duration\":6},{\"type\":\"minecraft:poison\",\"duration\":14},{\"type\":\"minecraft:saturation\",\"duration\":7}]},\"gives\":{\"id\":\"minecraft:suspicious_stew\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:farmer/5/emerald_glistening_melon_slice",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:glistering_melon_slice\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:farmer/5/emerald_golden_carrot",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:golden_carrot\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:fisherman/1/coal_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":10,\"id\":\"minecraft:coal\"},\"xp\":2}",
    ),
    (
        "minecraft:fisherman/1/emerald_cod_bucket",
        "{\"gives\":{\"id\":\"minecraft:cod_bucket\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:fisherman/1/raw_cod_and_emerald_cooked_cod",
        "{\"additional_wants\":{\"id\":\"minecraft:emerald\"},\"gives\":{\"count\":6,\"id\":\"minecraft:cooked_cod\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":6,\"id\":\"minecraft:cod\"}}",
    ),
    (
        "minecraft:fisherman/1/string_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":20,\"id\":\"minecraft:string\"},\"xp\":2}",
    ),
    (
        "minecraft:fisherman/2/cod_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":15,\"id\":\"minecraft:cod\"},\"xp\":10}",
    ),
    (
        "minecraft:fisherman/2/emerald_campfire",
        "{\"gives\":{\"id\":\"minecraft:campfire\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:fisherman/2/salmon_and_emerald_cooked_salmon",
        "{\"additional_wants\":{\"id\":\"minecraft:emerald\"},\"gives\":{\"count\":6,\"id\":\"minecraft:cooked_salmon\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":6,\"id\":\"minecraft:salmon\"},\"xp\":5}",
    ),
    (
        "minecraft:fisherman/3/emerald_enchanted_fishing_rod",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:fishing_rod\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:fishing_rod\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:fisherman/3/salmon_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":13,\"id\":\"minecraft:salmon\"},\"xp\":20}",
    ),
    (
        "minecraft:fisherman/4/tropical_fish_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":6,\"id\":\"minecraft:tropical_fish\"},\"xp\":30}",
    ),
    (
        "minecraft:fisherman/5/acacia_boat_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":\"minecraft:savanna\"}}},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:acacia_boat\"},\"xp\":30}",
    ),
    (
        "minecraft:fisherman/5/dark_oak_boat_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":\"minecraft:swamp\"}}},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:dark_oak_boat\"},\"xp\":30}",
    ),
    (
        "minecraft:fisherman/5/jungle_boat_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:desert\",\"minecraft:jungle\"]}}},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:jungle_boat\"},\"xp\":30}",
    ),
    (
        "minecraft:fisherman/5/oak_boat_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":\"minecraft:plains\"}}},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:oak_boat\"},\"xp\":30}",
    ),
    (
        "minecraft:fisherman/5/pufferfish_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:pufferfish\"},\"xp\":30}",
    ),
    (
        "minecraft:fisherman/5/spruce_boat_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"merchant_predicate\":{\"type\":\"minecraft:entity_properties\",\"entity\":\"this\",\"predicate\":{\"minecraft:predicates\":{\"minecraft:villager/variant\":[\"minecraft:taiga\",\"minecraft:snow\"]}}},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:spruce_boat\"},\"xp\":30}",
    ),
    (
        "minecraft:fletcher/1/emerald_arrow",
        "{\"gives\":{\"count\":16,\"id\":\"minecraft:arrow\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:fletcher/1/gravel_and_emerald_flint",
        "{\"additional_wants\":{\"id\":\"minecraft:emerald\"},\"gives\":{\"count\":10,\"id\":\"minecraft:flint\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":10,\"id\":\"minecraft:gravel\"}}",
    ),
    (
        "minecraft:fletcher/1/stick_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":32,\"id\":\"minecraft:stick\"},\"xp\":2}",
    ),
    (
        "minecraft:fletcher/2/emerald_bow",
        "{\"gives\":{\"id\":\"minecraft:bow\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:fletcher/2/flint_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":26,\"id\":\"minecraft:flint\"},\"xp\":10}",
    ),
    (
        "minecraft:fletcher/3/emerald_crossbow",
        "{\"gives\":{\"id\":\"minecraft:crossbow\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:fletcher/3/string_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":14,\"id\":\"minecraft:string\"},\"xp\":20}",
    ),
    (
        "minecraft:fletcher/4/emerald_enchanted_bow",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:bow\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:bow\"},\"max_uses\":3,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:fletcher/4/feather_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":24,\"id\":\"minecraft:feather\"},\"xp\":30}",
    ),
    (
        "minecraft:fletcher/5/arrow_and_emerald_tipped_arrow",
        "{\"additional_wants\":{\"count\":5,\"id\":\"minecraft:arrow\"},\"given_item_modifier\":{\"type\":\"minecraft:set_random_potion\",\"options\":\"#minecraft:tradeable\"},\"gives\":{\"count\":5,\"id\":\"minecraft:tipped_arrow\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:fletcher/5/emerald_enchanted_crossbow",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:crossbow\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:crossbow\"},\"max_uses\":3,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:fletcher/5/tripwire_hook_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":8,\"id\":\"minecraft:tripwire_hook\"},\"xp\":30}",
    ),
    (
        "minecraft:leatherworker/1/emerald_dyed_leather_chestplate",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:set_random_dyes\",\"number_of_dyes\":{\"type\":\"minecraft:add\",\"inputs\":[1,{\"type\":\"minecraft:binomial\",\"n\":2,\"p\":0.75}]}},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:leather_chestplate\",\"predicates\":{\"minecraft:dyed_color\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:leather_chestplate\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":7,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:leatherworker/1/emerald_dyed_leather_leggings",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:set_random_dyes\",\"number_of_dyes\":{\"type\":\"minecraft:add\",\"inputs\":[1,{\"type\":\"minecraft:binomial\",\"n\":2,\"p\":0.75}]}},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:leather_leggings\",\"predicates\":{\"minecraft:dyed_color\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:leather_leggings\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:leatherworker/1/leather_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":6,\"id\":\"minecraft:leather\"},\"xp\":2}",
    ),
    (
        "minecraft:leatherworker/2/emerald_dyed_leather_boots",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:set_random_dyes\",\"number_of_dyes\":{\"type\":\"minecraft:add\",\"inputs\":[1,{\"type\":\"minecraft:binomial\",\"n\":2,\"p\":0.75}]}},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:leather_boots\",\"predicates\":{\"minecraft:dyed_color\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:leather_boots\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:leatherworker/2/emerald_dyed_leather_helmet",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:set_random_dyes\",\"number_of_dyes\":{\"type\":\"minecraft:add\",\"inputs\":[1,{\"type\":\"minecraft:binomial\",\"n\":2,\"p\":0.75}]}},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:leather_helmet\",\"predicates\":{\"minecraft:dyed_color\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:leather_helmet\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:leatherworker/2/flint_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":26,\"id\":\"minecraft:flint\"},\"xp\":10}",
    ),
    (
        "minecraft:leatherworker/3/emerald_dyed_leather_chestplate",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:set_random_dyes\",\"number_of_dyes\":{\"type\":\"minecraft:add\",\"inputs\":[1,{\"type\":\"minecraft:binomial\",\"n\":2,\"p\":0.75}]}},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:leather_chestplate\",\"predicates\":{\"minecraft:dyed_color\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:leather_chestplate\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":7,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:leatherworker/3/rabbit_hide_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":9,\"id\":\"minecraft:rabbit_hide\"},\"xp\":20}",
    ),
    (
        "minecraft:leatherworker/4/emerald_dyed_leather_horse_armor",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:set_random_dyes\",\"number_of_dyes\":{\"type\":\"minecraft:add\",\"inputs\":[1,{\"type\":\"minecraft:binomial\",\"n\":2,\"p\":0.75}]}},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:leather_horse_armor\",\"predicates\":{\"minecraft:dyed_color\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:leather_horse_armor\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":6,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:leatherworker/4/turtle_scute_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:turtle_scute\"},\"xp\":30}",
    ),
    (
        "minecraft:leatherworker/5/emerald_dyed_leather_helmet",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:set_random_dyes\",\"number_of_dyes\":{\"type\":\"minecraft:add\",\"inputs\":[1,{\"type\":\"minecraft:binomial\",\"n\":2,\"p\":0.75}]}},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:leather_helmet\",\"predicates\":{\"minecraft:dyed_color\":{}}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:leather_helmet\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:leatherworker/5/emerald_saddle",
        "{\"gives\":{\"id\":\"minecraft:saddle\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":6,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:librarian/1/emerald_and_book_enchanted_book",
        "{\"additional_wants\":{\"id\":\"minecraft:book\"},\"double_trade_price_enchantments\":\"#minecraft:double_trade_price\",\"given_item_modifier\":[{\"type\":\"minecraft:enchant_randomly\",\"include_additional_cost_component\":true,\"only_compatible\":false,\"options\":\"#minecraft:tradeable\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:enchanted_book\",\"predicates\":{\"minecraft:stored_enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:enchanted_book\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":0,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:librarian/1/emerald_bookshelf",
        "{\"gives\":{\"id\":\"minecraft:bookshelf\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":9,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:librarian/1/paper_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":24,\"id\":\"minecraft:paper\"},\"xp\":2}",
    ),
    (
        "minecraft:librarian/2/book_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:book\"},\"xp\":10}",
    ),
    (
        "minecraft:librarian/2/emerald_and_book_enchanted_book",
        "{\"additional_wants\":{\"id\":\"minecraft:book\"},\"double_trade_price_enchantments\":\"#minecraft:double_trade_price\",\"given_item_modifier\":[{\"type\":\"minecraft:enchant_randomly\",\"include_additional_cost_component\":true,\"only_compatible\":false,\"options\":\"#minecraft:tradeable\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:enchanted_book\",\"predicates\":{\"minecraft:stored_enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:enchanted_book\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":0,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:librarian/2/emerald_lantern",
        "{\"gives\":{\"id\":\"minecraft:lantern\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:librarian/3/emerald_and_book_enchanted_book",
        "{\"additional_wants\":{\"id\":\"minecraft:book\"},\"double_trade_price_enchantments\":\"#minecraft:double_trade_price\",\"given_item_modifier\":[{\"type\":\"minecraft:enchant_randomly\",\"include_additional_cost_component\":true,\"only_compatible\":false,\"options\":\"#minecraft:tradeable\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:enchanted_book\",\"predicates\":{\"minecraft:stored_enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:enchanted_book\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":0,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:librarian/3/emerald_glass",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:glass\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:librarian/3/ink_sac_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:ink_sac\"},\"xp\":20}",
    ),
    (
        "minecraft:librarian/4/emerald_book_and_enchanted_book",
        "{\"additional_wants\":{\"id\":\"minecraft:book\"},\"double_trade_price_enchantments\":\"#minecraft:double_trade_price\",\"given_item_modifier\":[{\"type\":\"minecraft:enchant_randomly\",\"include_additional_cost_component\":true,\"only_compatible\":false,\"options\":\"#minecraft:tradeable\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:enchanted_book\",\"predicates\":{\"minecraft:stored_enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:enchanted_book\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":0,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:librarian/4/emerald_clock",
        "{\"gives\":{\"id\":\"minecraft:clock\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:librarian/4/emerald_compass",
        "{\"gives\":{\"id\":\"minecraft:compass\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:librarian/4/writable_book_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:writable_book\"},\"xp\":30}",
    ),
    (
        "minecraft:librarian/5/emerald_red_candle",
        "{\"gives\":{\"id\":\"minecraft:red_candle\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:librarian/5/emerald_yellow_candle",
        "{\"gives\":{\"id\":\"minecraft:yellow_candle\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:mason/1/clay_ball_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":10,\"id\":\"minecraft:clay_ball\"},\"xp\":2}",
    ),
    (
        "minecraft:mason/1/emerald_brick",
        "{\"gives\":{\"count\":10,\"id\":\"minecraft:brick\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:mason/2/emerald_chiseled_stone_bricks",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:chiseled_stone_bricks\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:mason/2/stone_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":20,\"id\":\"minecraft:stone\"},\"xp\":10}",
    ),
    (
        "minecraft:mason/3/andesite_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":16,\"id\":\"minecraft:andesite\"},\"xp\":20}",
    ),
    (
        "minecraft:mason/3/diorite_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":16,\"id\":\"minecraft:diorite\"},\"xp\":20}",
    ),
    (
        "minecraft:mason/3/emerald_dripstone_block",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:dripstone_block\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:mason/3/emerald_polished_andesite",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:polished_andesite\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:mason/3/emerald_polished_diorite",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:polished_diorite\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:mason/3/emerald_polished_granite",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:polished_granite\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:mason/3/granite_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":16,\"id\":\"minecraft:granite\"},\"xp\":20}",
    ),
    (
        "minecraft:mason/4/emerald_black_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:black_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_black_terracotta",
        "{\"gives\":{\"id\":\"minecraft:black_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_blue_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:blue_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_blue_terracotta",
        "{\"gives\":{\"id\":\"minecraft:blue_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_brown_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:brown_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_brown_terracotta",
        "{\"gives\":{\"id\":\"minecraft:brown_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_cyan_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:cyan_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_cyan_terracotta",
        "{\"gives\":{\"id\":\"minecraft:cyan_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_gray_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:gray_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_gray_terracotta",
        "{\"gives\":{\"id\":\"minecraft:gray_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_green_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:green_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_green_terracotta",
        "{\"gives\":{\"id\":\"minecraft:green_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_light_blue_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:light_blue_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_light_blue_terracotta",
        "{\"gives\":{\"id\":\"minecraft:light_blue_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_light_gray_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:light_gray_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_light_gray_terracotta",
        "{\"gives\":{\"id\":\"minecraft:light_gray_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_lime_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:lime_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_lime_terracotta",
        "{\"gives\":{\"id\":\"minecraft:lime_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_magenta_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:magenta_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_magenta_terracotta",
        "{\"gives\":{\"id\":\"minecraft:magenta_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_orange_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:orange_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_orange_terracotta",
        "{\"gives\":{\"id\":\"minecraft:orange_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_pink_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:pink_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_pink_terracotta",
        "{\"gives\":{\"id\":\"minecraft:pink_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_purple_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:purple_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_purple_terracotta",
        "{\"gives\":{\"id\":\"minecraft:purple_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_red_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:red_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_red_terracotta",
        "{\"gives\":{\"id\":\"minecraft:red_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_white_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:white_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_white_terracotta",
        "{\"gives\":{\"id\":\"minecraft:white_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_yellow_glazed_terracotta",
        "{\"gives\":{\"id\":\"minecraft:yellow_glazed_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/emerald_yellow_terracotta",
        "{\"gives\":{\"id\":\"minecraft:yellow_terracotta\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:mason/4/quartz_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:quartz\"},\"xp\":30}",
    ),
    (
        "minecraft:mason/5/emerald_quartz_block",
        "{\"gives\":{\"id\":\"minecraft:quartz_block\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:mason/5/emerald_quartz_pillar",
        "{\"gives\":{\"id\":\"minecraft:quartz_pillar\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:shepherd/1/black_wool_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":18,\"id\":\"minecraft:black_wool\"},\"xp\":2}",
    ),
    (
        "minecraft:shepherd/1/brown_wool_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":18,\"id\":\"minecraft:brown_wool\"},\"xp\":2}",
    ),
    (
        "minecraft:shepherd/1/emerald_shears",
        "{\"gives\":{\"id\":\"minecraft:shears\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:shepherd/1/gray_wool_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":18,\"id\":\"minecraft:gray_wool\"},\"xp\":2}",
    ),
    (
        "minecraft:shepherd/1/white_wool_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":18,\"id\":\"minecraft:white_wool\"},\"xp\":2}",
    ),
    (
        "minecraft:shepherd/2/black_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:black_dye\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/2/emerald_black_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:black_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_black_wool",
        "{\"gives\":{\"id\":\"minecraft:black_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_blue_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:blue_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_blue_wool",
        "{\"gives\":{\"id\":\"minecraft:blue_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_brown_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:brown_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_brown_wool",
        "{\"gives\":{\"id\":\"minecraft:brown_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_cyan_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:cyan_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_cyan_wool",
        "{\"gives\":{\"id\":\"minecraft:cyan_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_gray_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:gray_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_gray_wool",
        "{\"gives\":{\"id\":\"minecraft:gray_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_green_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:green_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_green_wool",
        "{\"gives\":{\"id\":\"minecraft:green_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_light_blue_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:light_blue_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_light_blue_wool",
        "{\"gives\":{\"id\":\"minecraft:light_blue_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_light_gray_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:light_gray_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_light_gray_wool",
        "{\"gives\":{\"id\":\"minecraft:light_gray_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_lime_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:lime_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_lime_wool",
        "{\"gives\":{\"id\":\"minecraft:lime_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_magenta_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:magenta_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_magenta_wool",
        "{\"gives\":{\"id\":\"minecraft:magenta_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_orange_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:orange_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_orange_wool",
        "{\"gives\":{\"id\":\"minecraft:orange_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_pink_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:pink_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_pink_wool",
        "{\"gives\":{\"id\":\"minecraft:pink_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_purple_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:purple_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_purple_wool",
        "{\"gives\":{\"id\":\"minecraft:purple_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_red_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:red_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_red_wool",
        "{\"gives\":{\"id\":\"minecraft:red_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_white_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:white_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_white_wool",
        "{\"gives\":{\"id\":\"minecraft:white_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_yellow_carpet",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:yellow_carpet\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/emerald_yellow_wool",
        "{\"gives\":{\"id\":\"minecraft:yellow_wool\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:shepherd/2/gray_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:gray_dye\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/2/light_blue_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:light_blue_dye\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/2/lime_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:lime_dye\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/2/white_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:white_dye\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_black_bed",
        "{\"gives\":{\"id\":\"minecraft:black_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_blue_bed",
        "{\"gives\":{\"id\":\"minecraft:blue_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_brown_bed",
        "{\"gives\":{\"id\":\"minecraft:brown_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_cyan_bed",
        "{\"gives\":{\"id\":\"minecraft:cyan_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_gray_bed",
        "{\"gives\":{\"id\":\"minecraft:gray_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_green_bed",
        "{\"gives\":{\"id\":\"minecraft:green_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_light_blue_bed",
        "{\"gives\":{\"id\":\"minecraft:light_blue_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_light_gray_bed",
        "{\"gives\":{\"id\":\"minecraft:light_gray_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_lime_bed",
        "{\"gives\":{\"id\":\"minecraft:lime_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_magenta_bed",
        "{\"gives\":{\"id\":\"minecraft:magenta_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_orange_bed",
        "{\"gives\":{\"id\":\"minecraft:orange_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_pink_bed",
        "{\"gives\":{\"id\":\"minecraft:pink_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_purple_bed",
        "{\"gives\":{\"id\":\"minecraft:purple_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_red_bed",
        "{\"gives\":{\"id\":\"minecraft:red_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_white_bed",
        "{\"gives\":{\"id\":\"minecraft:white_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/emerald_yellow_bed",
        "{\"gives\":{\"id\":\"minecraft:yellow_bed\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:shepherd/3/light_gray_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:light_gray_dye\"},\"xp\":20}",
    ),
    (
        "minecraft:shepherd/3/orange_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:orange_dye\"},\"xp\":20}",
    ),
    (
        "minecraft:shepherd/3/pink_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:pink_dye\"},\"xp\":20}",
    ),
    (
        "minecraft:shepherd/3/red_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:red_dye\"},\"xp\":20}",
    ),
    (
        "minecraft:shepherd/3/yellow_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:yellow_dye\"},\"xp\":20}",
    ),
    (
        "minecraft:shepherd/4/blue_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:blue_dye\"},\"xp\":30}",
    ),
    (
        "minecraft:shepherd/4/brown_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:brown_dye\"},\"xp\":30}",
    ),
    (
        "minecraft:shepherd/4/cyan_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:cyan_dye\"},\"xp\":30}",
    ),
    (
        "minecraft:shepherd/4/emerald_black_banner",
        "{\"gives\":{\"id\":\"minecraft:black_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_blue_banner",
        "{\"gives\":{\"id\":\"minecraft:blue_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_brown_banner",
        "{\"gives\":{\"id\":\"minecraft:brown_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_cyan_banner",
        "{\"gives\":{\"id\":\"minecraft:cyan_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_gray_banner",
        "{\"gives\":{\"id\":\"minecraft:gray_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_green_banner",
        "{\"gives\":{\"id\":\"minecraft:green_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_light_blue_banner",
        "{\"gives\":{\"id\":\"minecraft:light_blue_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_light_gray_banner",
        "{\"gives\":{\"id\":\"minecraft:light_gray_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_lime_banner",
        "{\"gives\":{\"id\":\"minecraft:lime_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_magenta_banner",
        "{\"gives\":{\"id\":\"minecraft:magenta_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_orange_banner",
        "{\"gives\":{\"id\":\"minecraft:orange_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_pink_banner",
        "{\"gives\":{\"id\":\"minecraft:pink_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_purple_banner",
        "{\"gives\":{\"id\":\"minecraft:purple_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_red_banner",
        "{\"gives\":{\"id\":\"minecraft:red_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_white_banner",
        "{\"gives\":{\"id\":\"minecraft:white_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/emerald_yellow_banner",
        "{\"gives\":{\"id\":\"minecraft:yellow_banner\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:shepherd/4/green_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:green_dye\"},\"xp\":30}",
    ),
    (
        "minecraft:shepherd/4/magenta_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:magenta_dye\"},\"xp\":30}",
    ),
    (
        "minecraft:shepherd/4/purple_dye_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":12,\"id\":\"minecraft:purple_dye\"},\"xp\":30}",
    ),
    (
        "minecraft:shepherd/5/emerald_painting",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:painting\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:smith/1/coal_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":16,\"reputation_discount\":0.05,\"wants\":{\"count\":15,\"id\":\"minecraft:coal\"},\"xp\":2}",
    ),
    (
        "minecraft:smith/2/emerald_bell",
        "{\"gives\":{\"id\":\"minecraft:bell\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":36,\"id\":\"minecraft:emerald\"},\"xp\":5}",
    ),
    (
        "minecraft:smith/2/iron_ingot_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:iron_ingot\"},\"xp\":10}",
    ),
    (
        "minecraft:toolsmith/1/emerald_stone_axe",
        "{\"gives\":{\"id\":\"minecraft:stone_axe\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:toolsmith/1/emerald_stone_hoe",
        "{\"gives\":{\"id\":\"minecraft:stone_hoe\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:toolsmith/1/emerald_stone_pickaxe",
        "{\"gives\":{\"id\":\"minecraft:stone_pickaxe\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:toolsmith/1/emerald_stone_shovel",
        "{\"gives\":{\"id\":\"minecraft:stone_shovel\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:toolsmith/3/emerald_diamond_hoe",
        "{\"gives\":{\"id\":\"minecraft:diamond_hoe\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:toolsmith/3/emerald_enchanted_iron_axe",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:iron_axe\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:iron_axe\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:toolsmith/3/emerald_enchanted_iron_pickaxe",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:iron_pickaxe\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:iron_pickaxe\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:toolsmith/3/emerald_enchanted_iron_shovel",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:iron_shovel\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:iron_shovel\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"xp\":10}",
    ),
    (
        "minecraft:toolsmith/3/flint_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":30,\"id\":\"minecraft:flint\"},\"xp\":20}",
    ),
    (
        "minecraft:toolsmith/4/diamond_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:diamond\"},\"xp\":30}",
    ),
    (
        "minecraft:toolsmith/4/emerald_enchanted_diamond_axe",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_axe\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_axe\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":12,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:toolsmith/4/emerald_enchanted_diamond_shovel",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_shovel\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_shovel\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:toolsmith/5/emerald_enchanted_diamond_pickaxe",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_pickaxe\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_pickaxe\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":13,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
    (
        "minecraft:wandering_trader/baked_potato_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:baked_potato\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_acacia_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:acacia_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_acacia_sapling",
        "{\"gives\":{\"id\":\"minecraft:acacia_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_allium",
        "{\"gives\":{\"id\":\"minecraft:allium\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_azure_bluet",
        "{\"gives\":{\"id\":\"minecraft:azure_bluet\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_beetroot_seeds",
        "{\"gives\":{\"id\":\"minecraft:beetroot_seeds\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_birch_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:birch_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_birch_sapling",
        "{\"gives\":{\"id\":\"minecraft:birch_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_black_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:black_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_blue_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:blue_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_blue_ice",
        "{\"gives\":{\"id\":\"minecraft:blue_ice\"},\"max_uses\":6,\"reputation_discount\":0.05,\"wants\":{\"count\":6,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_blue_orchid",
        "{\"gives\":{\"id\":\"minecraft:blue_orchid\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_brain_coral_block",
        "{\"gives\":{\"id\":\"minecraft:brain_coral_block\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_brown_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:brown_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_brown_mushroom",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:brown_mushroom\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_bubble_coral_block",
        "{\"gives\":{\"id\":\"minecraft:bubble_coral_block\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_cactus",
        "{\"gives\":{\"id\":\"minecraft:cactus\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_cherry_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:cherry_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_cherry_sapling",
        "{\"gives\":{\"id\":\"minecraft:cherry_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_cornflower",
        "{\"gives\":{\"id\":\"minecraft:cornflower\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_cyan_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:cyan_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_dandelion",
        "{\"gives\":{\"id\":\"minecraft:dandelion\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_dark_oak_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:dark_oak_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_dark_oak_sapling",
        "{\"gives\":{\"id\":\"minecraft:dark_oak_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_dry_tall_grass",
        "{\"gives\":{\"id\":\"minecraft:tall_dry_grass\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_enchanted_iron_pickaxe",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:iron_pickaxe\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:iron_pickaxe\"},\"max_uses\":1,\"reputation_discount\":0.2,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_fern",
        "{\"gives\":{\"id\":\"minecraft:fern\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_fire_coral_block",
        "{\"gives\":{\"id\":\"minecraft:fire_coral_block\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_firefly_bush",
        "{\"gives\":{\"id\":\"minecraft:firefly_bush\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_fish_bucket",
        "{\"gives\":{\"id\":\"minecraft:tropical_fish_bucket\"},\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_glowstone",
        "{\"gives\":{\"id\":\"minecraft:glowstone\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_golden_dandelion",
        "{\"gives\":{\"id\":\"minecraft:golden_dandelion\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_gray_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:gray_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_green_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:green_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_gunpowder",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:gunpowder\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_horn_coral_block",
        "{\"gives\":{\"id\":\"minecraft:horn_coral_block\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_ice_crystal",
        "{\"gives\":{\"id\":\"minecraft:ice_crystal\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_icicle",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:icicle\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_jungle_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:jungle_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_jungle_sapling",
        "{\"gives\":{\"id\":\"minecraft:jungle_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_kelp",
        "{\"gives\":{\"id\":\"minecraft:kelp\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_light_blue_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:light_blue_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_light_gray_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:light_gray_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_lily_of_the_valley",
        "{\"gives\":{\"id\":\"minecraft:lily_of_the_valley\"},\"max_uses\":7,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_lily_pad",
        "{\"gives\":{\"count\":5,\"id\":\"minecraft:lily_pad\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_lime_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:lime_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_long_invisibility_potion",
        "{\"given_item_modifier\":{\"type\":\"minecraft:set_potion\",\"id\":\"minecraft:long_invisibility\"},\"gives\":{\"id\":\"minecraft:potion\"},\"max_uses\":1,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_magenta_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:magenta_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_mangrove_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:mangrove_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_mangrove_propagule",
        "{\"gives\":{\"id\":\"minecraft:mangrove_propagule\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_melon_seeds",
        "{\"gives\":{\"id\":\"minecraft:melon_seeds\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_moss_block",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:moss_block\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_name_tag",
        "{\"gives\":{\"id\":\"minecraft:name_tag\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_nautilus_shell",
        "{\"gives\":{\"id\":\"minecraft:nautilus_shell\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_oak_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:oak_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_oak_sapling",
        "{\"gives\":{\"id\":\"minecraft:oak_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_open_eyeblossom",
        "{\"gives\":{\"id\":\"minecraft:open_eyeblossom\"},\"max_uses\":7,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_orange_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:orange_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_orange_tulip",
        "{\"gives\":{\"id\":\"minecraft:orange_tulip\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_oxeye_daisy",
        "{\"gives\":{\"id\":\"minecraft:oxeye_daisy\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_packed_ice",
        "{\"gives\":{\"id\":\"minecraft:packed_ice\"},\"max_uses\":6,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pale_hanging_moss",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:pale_hanging_moss\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pale_moss_block",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:pale_moss_block\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pale_oak_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:pale_oak_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pale_oak_sapling",
        "{\"gives\":{\"id\":\"minecraft:pale_oak_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pink_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:pink_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pink_tulip",
        "{\"gives\":{\"id\":\"minecraft:pink_tulip\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_podzol",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:podzol\"},\"max_uses\":6,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pointed_dripstone",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:pointed_dripstone\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_poplar_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:poplar_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_poplar_sapling",
        "{\"gives\":{\"id\":\"minecraft:poplar_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_poppy",
        "{\"gives\":{\"id\":\"minecraft:poppy\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pufferfish_bucket",
        "{\"gives\":{\"id\":\"minecraft:pufferfish_bucket\"},\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pumpkin",
        "{\"gives\":{\"id\":\"minecraft:pumpkin\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_pumpkin_seeds",
        "{\"gives\":{\"id\":\"minecraft:pumpkin_seeds\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_purple_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:purple_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_red_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:red_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_red_mushroom",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:red_mushroom\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_red_sand",
        "{\"gives\":{\"count\":4,\"id\":\"minecraft:red_sand\"},\"max_uses\":6,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_red_tulip",
        "{\"gives\":{\"id\":\"minecraft:red_tulip\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_rooted_dirt",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:rooted_dirt\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_sand",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:sand\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_sea_pickle",
        "{\"gives\":{\"id\":\"minecraft:sea_pickle\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_shelf_mushroom",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:shelf_mushroom\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_slime_ball",
        "{\"gives\":{\"id\":\"minecraft:slime_ball\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"count\":4,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_small_dripleaf",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:small_dripleaf\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_spruce_log",
        "{\"gives\":{\"count\":8,\"id\":\"minecraft:spruce_log\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_spruce_sapling",
        "{\"gives\":{\"id\":\"minecraft:spruce_sapling\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":5,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_sugar_cane",
        "{\"gives\":{\"id\":\"minecraft:sugar_cane\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_sulfur_spike",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:sulfur_spike\"},\"max_uses\":5,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_tube_coral_block",
        "{\"gives\":{\"id\":\"minecraft:tube_coral_block\"},\"max_uses\":8,\"reputation_discount\":0.05,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_vine",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:vine\"},\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_wheat_seeds",
        "{\"gives\":{\"id\":\"minecraft:wheat_seeds\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_white_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:white_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_white_tulip",
        "{\"gives\":{\"id\":\"minecraft:white_tulip\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_wildflowers",
        "{\"gives\":{\"id\":\"minecraft:wildflowers\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/emerald_yellow_dye",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:yellow_dye\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:wandering_trader/fermented_spider_eye_emerald",
        "{\"gives\":{\"count\":3,\"id\":\"minecraft:emerald\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:fermented_spider_eye\"}}",
    ),
    (
        "minecraft:wandering_trader/hay_block_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:hay_block\"}}",
    ),
    (
        "minecraft:wandering_trader/milk_bucket_emerald",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:milk_bucket\"}}",
    ),
    (
        "minecraft:wandering_trader/water_bottle_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"components\":{\"minecraft:potion_contents\":{\"potion\":\"minecraft:water\"}},\"id\":\"minecraft:potion\"}}",
    ),
    (
        "minecraft:wandering_trader/water_bucket_emerald",
        "{\"gives\":{\"count\":2,\"id\":\"minecraft:emerald\"},\"max_uses\":2,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:water_bucket\"}}",
    ),
    (
        "minecraft:weaponsmith/1/emerald_enchanted_iron_sword",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:iron_sword\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:iron_sword\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":2,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:weaponsmith/1/emerald_iron_axe",
        "{\"gives\":{\"id\":\"minecraft:iron_axe\"},\"max_uses\":12,\"reputation_discount\":0.2,\"wants\":{\"count\":3,\"id\":\"minecraft:emerald\"}}",
    ),
    (
        "minecraft:weaponsmith/3/flint_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"count\":24,\"id\":\"minecraft:flint\"},\"xp\":20}",
    ),
    (
        "minecraft:weaponsmith/4/diamond_emerald",
        "{\"gives\":{\"id\":\"minecraft:emerald\"},\"max_uses\":12,\"reputation_discount\":0.05,\"wants\":{\"id\":\"minecraft:diamond\"},\"xp\":30}",
    ),
    (
        "minecraft:weaponsmith/4/emerald_enchanted_diamond_axe",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_axe\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_axe\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":12,\"id\":\"minecraft:emerald\"},\"xp\":15}",
    ),
    (
        "minecraft:weaponsmith/5/emerald_enchanted_diamond_sword",
        "{\"given_item_modifier\":[{\"type\":\"minecraft:enchant_with_levels\",\"include_additional_cost_component\":true,\"levels\":{\"type\":\"minecraft:uniform\",\"max\":19,\"min\":5},\"options\":\"#minecraft:on_traded_equipment\"},{\"type\":\"minecraft:filtered\",\"item_filter\":{\"items\":\"minecraft:diamond_sword\",\"predicates\":{\"minecraft:enchantments\":[{}]}},\"on_fail\":{\"type\":\"minecraft:discard\"}}],\"gives\":{\"id\":\"minecraft:diamond_sword\"},\"max_uses\":3,\"reputation_discount\":0.2,\"wants\":{\"count\":8,\"id\":\"minecraft:emerald\"},\"xp\":30}",
    ),
];
#[doc = r" The vanilla `tags/villager_trade` files, by id, as JSON."]
pub static VANILLA_VILLAGER_TRADE_TAGS: &[(&str, &str)] = &[
    (
        "minecraft:armorer/level_1",
        "{\"values\":[\"#minecraft:common_smith/level_1\",\"minecraft:armorer/1/emerald_iron_leggings\",\"minecraft:armorer/1/emerald_iron_boots\",\"minecraft:armorer/1/emerald_iron_helmet\",\"minecraft:armorer/1/emerald_iron_chestplate\"]}",
    ),
    (
        "minecraft:armorer/level_2",
        "{\"values\":[\"#minecraft:common_smith/level_2\",\"minecraft:armorer/2/emerald_chainmail_boots\",\"minecraft:armorer/2/emerald_chainmail_leggings\"]}",
    ),
    (
        "minecraft:armorer/level_3",
        "{\"values\":[\"#minecraft:common_smith/level_3\",\"minecraft:armorer/3/lava_bucket_emerald\",\"minecraft:armorer/3/emerald_chainmail_helmet\",\"minecraft:armorer/3/emerald_chainmail_chestplate\",\"minecraft:armorer/3/emerald_shield\",\"minecraft:armorer/3/diamond_emerald\"]}",
    ),
    (
        "minecraft:armorer/level_4",
        "{\"values\":[\"#minecraft:common_smith/level_4\",\"minecraft:armorer/4/emerald_enchanted_diamond_leggings\",\"minecraft:armorer/4/emerald_enchanted_diamond_boots\"]}",
    ),
    (
        "minecraft:armorer/level_5",
        "{\"values\":[\"#minecraft:common_smith/level_5\",\"minecraft:armorer/5/emerald_enchanted_diamond_helmet\",\"minecraft:armorer/5/emerald_enchanted_diamond_chestplate\"]}",
    ),
    (
        "minecraft:butcher/level_1",
        "{\"values\":[\"minecraft:butcher/1/chicken_emerald\",\"minecraft:butcher/1/porkchop_emerald\",\"minecraft:butcher/1/rabbit_emerald\",\"minecraft:butcher/1/emerald_rabbit_stew\"]}",
    ),
    (
        "minecraft:butcher/level_2",
        "{\"values\":[\"minecraft:butcher/2/coal_emerald\",\"minecraft:butcher/2/emerald_cooked_porkchop\",\"minecraft:butcher/2/emerald_cooked_chicken\"]}",
    ),
    (
        "minecraft:butcher/level_3",
        "{\"values\":[\"minecraft:butcher/3/mutton_emerald\",\"minecraft:butcher/3/beef_emerald\"]}",
    ),
    (
        "minecraft:butcher/level_4",
        "{\"values\":[\"minecraft:butcher/4/dried_kelp_block_emerald\"]}",
    ),
    (
        "minecraft:butcher/level_5",
        "{\"values\":[\"minecraft:butcher/5/sweet_berries_emerald\"]}",
    ),
    (
        "minecraft:cartographer/level_1",
        "{\"values\":[\"minecraft:cartographer/1/paper_emerald\",\"minecraft:cartographer/1/emerald_map\"]}",
    ),
    (
        "minecraft:cartographer/level_2",
        "{\"values\":[\"minecraft:cartographer/2/glass_pane_emerald\",\"minecraft:cartographer/2/emerald_and_compass_village_taiga_map\",\"minecraft:cartographer/2/emerald_and_compass_explorer_swamp_map\",\"minecraft:cartographer/2/emerald_and_compass_village_snowy_map\",\"minecraft:cartographer/2/emerald_and_compass_village_savanna_map\",\"minecraft:cartographer/2/emerald_and_compass_village_plains_map\",\"minecraft:cartographer/2/emerald_and_compass_explorer_jungle_map\",\"minecraft:cartographer/2/emerald_and_compass_village_desert_map\"]}",
    ),
    (
        "minecraft:cartographer/level_3",
        "{\"values\":[\"minecraft:cartographer/3/compass_emerald\",\"minecraft:cartographer/3/emerald_and_compass_ocean_monument_map\",\"minecraft:cartographer/3/emerald_and_compass_buried_trial_chambers_map\"]}",
    ),
    (
        "minecraft:cartographer/level_4",
        "{\"values\":[\"minecraft:cartographer/4/emerald_item_frame\",\"minecraft:cartographer/4/emerald_white_banner\",\"minecraft:cartographer/4/emerald_orange_banner\",\"minecraft:cartographer/4/emerald_magenta_banner\",\"minecraft:cartographer/4/emerald_blue_banner\",\"minecraft:cartographer/4/emerald_light_blue_banner\",\"minecraft:cartographer/4/emerald_yellow_banner\",\"minecraft:cartographer/4/emerald_lime_banner\",\"minecraft:cartographer/4/emerald_pink_banner\",\"minecraft:cartographer/4/emerald_gray_banner\",\"minecraft:cartographer/4/emerald_cyan_banner\",\"minecraft:cartographer/4/emerald_purple_banner\",\"minecraft:cartographer/4/emerald_brown_banner\",\"minecraft:cartographer/4/emerald_green_banner\",\"minecraft:cartographer/4/emerald_red_banner\",\"minecraft:cartographer/4/emerald_black_banner\"]}",
    ),
    (
        "minecraft:cartographer/level_5",
        "{\"values\":[\"minecraft:cartographer/5/emerald_globe_banner_pattern\",\"minecraft:cartographer/5/emerald_and_compass_woodland_mansion_map\"]}",
    ),
    (
        "minecraft:cleric/level_1",
        "{\"values\":[\"minecraft:cleric/1/rotten_flesh_emerald\",\"minecraft:cleric/1/emerald_redstone\"]}",
    ),
    (
        "minecraft:cleric/level_2",
        "{\"values\":[\"minecraft:cleric/2/gold_ingot_emerald\",\"minecraft:cleric/2/emerald_lapis_lazuli\"]}",
    ),
    (
        "minecraft:cleric/level_3",
        "{\"values\":[\"minecraft:cleric/3/rabbit_foot_emerald\",\"minecraft:cleric/3/emerald_glowstone\"]}",
    ),
    (
        "minecraft:cleric/level_4",
        "{\"values\":[\"minecraft:cleric/4/turtle_scute_emerald\",\"minecraft:cleric/4/glass_bottle_emerald\",\"minecraft:cleric/4/emerald_ender_pearl\"]}",
    ),
    (
        "minecraft:cleric/level_5",
        "{\"values\":[\"minecraft:cleric/5/nether_wart_emerald\",\"minecraft:cleric/5/emerald_experience_bottle\"]}",
    ),
    (
        "minecraft:common_smith/level_1",
        "{\"values\":[\"minecraft:smith/1/coal_emerald\"]}",
    ),
    (
        "minecraft:common_smith/level_2",
        "{\"values\":[\"minecraft:smith/2/iron_ingot_emerald\",\"minecraft:smith/2/emerald_bell\"]}",
    ),
    ("minecraft:common_smith/level_3", "{\"values\":[]}"),
    ("minecraft:common_smith/level_4", "{\"values\":[]}"),
    ("minecraft:common_smith/level_5", "{\"values\":[]}"),
    (
        "minecraft:farmer/level_1",
        "{\"values\":[\"minecraft:farmer/1/wheat_emerald\",\"minecraft:farmer/1/potato_emerald\",\"minecraft:farmer/1/carrot_emerald\",\"minecraft:farmer/1/beetroot_emerald\",\"minecraft:farmer/1/emerald_bread\"]}",
    ),
    (
        "minecraft:farmer/level_2",
        "{\"values\":[\"minecraft:farmer/2/pumpkin_emerald\",\"minecraft:farmer/2/emerald_pumpkin_pie\",\"minecraft:farmer/2/emerald_apple\"]}",
    ),
    (
        "minecraft:farmer/level_3",
        "{\"values\":[\"minecraft:farmer/3/emerald_cookie\",\"minecraft:farmer/3/melon_emerald\"]}",
    ),
    (
        "minecraft:farmer/level_4",
        "{\"values\":[\"minecraft:farmer/4/emerald_cake\",\"minecraft:farmer/4/emerald_suspicious_stew\"]}",
    ),
    (
        "minecraft:farmer/level_5",
        "{\"values\":[\"minecraft:farmer/5/emerald_golden_carrot\",\"minecraft:farmer/5/emerald_glistening_melon_slice\"]}",
    ),
    (
        "minecraft:fisherman/level_1",
        "{\"values\":[\"minecraft:fisherman/1/string_emerald\",\"minecraft:fisherman/1/coal_emerald\",\"minecraft:fisherman/1/raw_cod_and_emerald_cooked_cod\",\"minecraft:fisherman/1/emerald_cod_bucket\"]}",
    ),
    (
        "minecraft:fisherman/level_2",
        "{\"values\":[\"minecraft:fisherman/2/cod_emerald\",\"minecraft:fisherman/2/salmon_and_emerald_cooked_salmon\",\"minecraft:fisherman/2/emerald_campfire\"]}",
    ),
    (
        "minecraft:fisherman/level_3",
        "{\"values\":[\"minecraft:fisherman/3/salmon_emerald\",\"minecraft:fisherman/3/emerald_enchanted_fishing_rod\"]}",
    ),
    (
        "minecraft:fisherman/level_4",
        "{\"values\":[\"minecraft:fisherman/4/tropical_fish_emerald\"]}",
    ),
    (
        "minecraft:fisherman/level_5",
        "{\"values\":[\"minecraft:fisherman/5/pufferfish_emerald\",\"minecraft:fisherman/5/oak_boat_emerald\",\"minecraft:fisherman/5/spruce_boat_emerald\",\"minecraft:fisherman/5/jungle_boat_emerald\",\"minecraft:fisherman/5/acacia_boat_emerald\",\"minecraft:fisherman/5/dark_oak_boat_emerald\"]}",
    ),
    (
        "minecraft:fletcher/level_1",
        "{\"values\":[\"minecraft:fletcher/1/stick_emerald\",\"minecraft:fletcher/1/emerald_arrow\",\"minecraft:fletcher/1/gravel_and_emerald_flint\"]}",
    ),
    (
        "minecraft:fletcher/level_2",
        "{\"values\":[\"minecraft:fletcher/2/flint_emerald\",\"minecraft:fletcher/2/emerald_bow\"]}",
    ),
    (
        "minecraft:fletcher/level_3",
        "{\"values\":[\"minecraft:fletcher/3/string_emerald\",\"minecraft:fletcher/3/emerald_crossbow\"]}",
    ),
    (
        "minecraft:fletcher/level_4",
        "{\"values\":[\"minecraft:fletcher/4/feather_emerald\",\"minecraft:fletcher/4/emerald_enchanted_bow\"]}",
    ),
    (
        "minecraft:fletcher/level_5",
        "{\"values\":[\"minecraft:fletcher/5/tripwire_hook_emerald\",\"minecraft:fletcher/5/emerald_enchanted_crossbow\",\"minecraft:fletcher/5/arrow_and_emerald_tipped_arrow\"]}",
    ),
    (
        "minecraft:leatherworker/level_1",
        "{\"values\":[\"minecraft:leatherworker/1/leather_emerald\",\"minecraft:leatherworker/1/emerald_dyed_leather_leggings\",\"minecraft:leatherworker/1/emerald_dyed_leather_chestplate\"]}",
    ),
    (
        "minecraft:leatherworker/level_2",
        "{\"values\":[\"minecraft:leatherworker/2/flint_emerald\",\"minecraft:leatherworker/2/emerald_dyed_leather_helmet\",\"minecraft:leatherworker/2/emerald_dyed_leather_boots\"]}",
    ),
    (
        "minecraft:leatherworker/level_3",
        "{\"values\":[\"minecraft:leatherworker/3/rabbit_hide_emerald\",\"minecraft:leatherworker/3/emerald_dyed_leather_chestplate\"]}",
    ),
    (
        "minecraft:leatherworker/level_4",
        "{\"values\":[\"minecraft:leatherworker/4/turtle_scute_emerald\",\"minecraft:leatherworker/4/emerald_dyed_leather_horse_armor\"]}",
    ),
    (
        "minecraft:leatherworker/level_5",
        "{\"values\":[\"minecraft:leatherworker/5/emerald_saddle\",\"minecraft:leatherworker/5/emerald_dyed_leather_helmet\"]}",
    ),
    (
        "minecraft:librarian/level_1",
        "{\"values\":[\"minecraft:librarian/1/paper_emerald\",\"minecraft:librarian/1/emerald_and_book_enchanted_book\",\"minecraft:librarian/1/emerald_bookshelf\"]}",
    ),
    (
        "minecraft:librarian/level_2",
        "{\"values\":[\"minecraft:librarian/2/book_emerald\",\"minecraft:librarian/2/emerald_and_book_enchanted_book\",\"minecraft:librarian/2/emerald_lantern\"]}",
    ),
    (
        "minecraft:librarian/level_3",
        "{\"values\":[\"minecraft:librarian/3/ink_sac_emerald\",\"minecraft:librarian/3/emerald_and_book_enchanted_book\",\"minecraft:librarian/3/emerald_glass\"]}",
    ),
    (
        "minecraft:librarian/level_4",
        "{\"values\":[\"minecraft:librarian/4/writable_book_emerald\",\"minecraft:librarian/4/emerald_book_and_enchanted_book\",\"minecraft:librarian/4/emerald_clock\",\"minecraft:librarian/4/emerald_compass\"]}",
    ),
    (
        "minecraft:librarian/level_5",
        "{\"values\":[\"minecraft:librarian/5/emerald_yellow_candle\",\"minecraft:librarian/5/emerald_red_candle\"]}",
    ),
    (
        "minecraft:mason/level_1",
        "{\"values\":[\"minecraft:mason/1/clay_ball_emerald\",\"minecraft:mason/1/emerald_brick\"]}",
    ),
    (
        "minecraft:mason/level_2",
        "{\"values\":[\"minecraft:mason/2/stone_emerald\",\"minecraft:mason/2/emerald_chiseled_stone_bricks\"]}",
    ),
    (
        "minecraft:mason/level_3",
        "{\"values\":[\"minecraft:mason/3/granite_emerald\",\"minecraft:mason/3/andesite_emerald\",\"minecraft:mason/3/diorite_emerald\",\"minecraft:mason/3/emerald_dripstone_block\",\"minecraft:mason/3/emerald_polished_andesite\",\"minecraft:mason/3/emerald_polished_diorite\",\"minecraft:mason/3/emerald_polished_granite\"]}",
    ),
    (
        "minecraft:mason/level_4",
        "{\"values\":[\"minecraft:mason/4/quartz_emerald\",\"minecraft:mason/4/emerald_white_terracotta\",\"minecraft:mason/4/emerald_orange_terracotta\",\"minecraft:mason/4/emerald_magenta_terracotta\",\"minecraft:mason/4/emerald_light_blue_terracotta\",\"minecraft:mason/4/emerald_yellow_terracotta\",\"minecraft:mason/4/emerald_lime_terracotta\",\"minecraft:mason/4/emerald_pink_terracotta\",\"minecraft:mason/4/emerald_gray_terracotta\",\"minecraft:mason/4/emerald_light_gray_terracotta\",\"minecraft:mason/4/emerald_cyan_terracotta\",\"minecraft:mason/4/emerald_purple_terracotta\",\"minecraft:mason/4/emerald_blue_terracotta\",\"minecraft:mason/4/emerald_brown_terracotta\",\"minecraft:mason/4/emerald_green_terracotta\",\"minecraft:mason/4/emerald_red_terracotta\",\"minecraft:mason/4/emerald_black_terracotta\",\"minecraft:mason/4/emerald_white_glazed_terracotta\",\"minecraft:mason/4/emerald_orange_glazed_terracotta\",\"minecraft:mason/4/emerald_magenta_glazed_terracotta\",\"minecraft:mason/4/emerald_light_blue_glazed_terracotta\",\"minecraft:mason/4/emerald_yellow_glazed_terracotta\",\"minecraft:mason/4/emerald_lime_glazed_terracotta\",\"minecraft:mason/4/emerald_pink_glazed_terracotta\",\"minecraft:mason/4/emerald_gray_glazed_terracotta\",\"minecraft:mason/4/emerald_light_gray_glazed_terracotta\",\"minecraft:mason/4/emerald_cyan_glazed_terracotta\",\"minecraft:mason/4/emerald_purple_glazed_terracotta\",\"minecraft:mason/4/emerald_blue_glazed_terracotta\",\"minecraft:mason/4/emerald_brown_glazed_terracotta\",\"minecraft:mason/4/emerald_green_glazed_terracotta\",\"minecraft:mason/4/emerald_red_glazed_terracotta\",\"minecraft:mason/4/emerald_black_glazed_terracotta\"]}",
    ),
    (
        "minecraft:mason/level_5",
        "{\"values\":[\"minecraft:mason/5/emerald_quartz_pillar\",\"minecraft:mason/5/emerald_quartz_block\"]}",
    ),
    (
        "minecraft:shepherd/level_1",
        "{\"values\":[\"minecraft:shepherd/1/white_wool_emerald\",\"minecraft:shepherd/1/brown_wool_emerald\",\"minecraft:shepherd/1/gray_wool_emerald\",\"minecraft:shepherd/1/black_wool_emerald\",\"minecraft:shepherd/1/emerald_shears\"]}",
    ),
    (
        "minecraft:shepherd/level_2",
        "{\"values\":[\"minecraft:shepherd/2/white_dye_emerald\",\"minecraft:shepherd/2/gray_dye_emerald\",\"minecraft:shepherd/2/black_dye_emerald\",\"minecraft:shepherd/2/light_blue_dye_emerald\",\"minecraft:shepherd/2/lime_dye_emerald\",\"minecraft:shepherd/2/emerald_white_wool\",\"minecraft:shepherd/2/emerald_orange_wool\",\"minecraft:shepherd/2/emerald_magenta_wool\",\"minecraft:shepherd/2/emerald_light_blue_wool\",\"minecraft:shepherd/2/emerald_yellow_wool\",\"minecraft:shepherd/2/emerald_lime_wool\",\"minecraft:shepherd/2/emerald_pink_wool\",\"minecraft:shepherd/2/emerald_gray_wool\",\"minecraft:shepherd/2/emerald_light_gray_wool\",\"minecraft:shepherd/2/emerald_cyan_wool\",\"minecraft:shepherd/2/emerald_purple_wool\",\"minecraft:shepherd/2/emerald_blue_wool\",\"minecraft:shepherd/2/emerald_brown_wool\",\"minecraft:shepherd/2/emerald_green_wool\",\"minecraft:shepherd/2/emerald_red_wool\",\"minecraft:shepherd/2/emerald_black_wool\",\"minecraft:shepherd/2/emerald_white_carpet\",\"minecraft:shepherd/2/emerald_orange_carpet\",\"minecraft:shepherd/2/emerald_magenta_carpet\",\"minecraft:shepherd/2/emerald_light_blue_carpet\",\"minecraft:shepherd/2/emerald_yellow_carpet\",\"minecraft:shepherd/2/emerald_lime_carpet\",\"minecraft:shepherd/2/emerald_pink_carpet\",\"minecraft:shepherd/2/emerald_gray_carpet\",\"minecraft:shepherd/2/emerald_light_gray_carpet\",\"minecraft:shepherd/2/emerald_cyan_carpet\",\"minecraft:shepherd/2/emerald_purple_carpet\",\"minecraft:shepherd/2/emerald_blue_carpet\",\"minecraft:shepherd/2/emerald_brown_carpet\",\"minecraft:shepherd/2/emerald_green_carpet\",\"minecraft:shepherd/2/emerald_red_carpet\",\"minecraft:shepherd/2/emerald_black_carpet\"]}",
    ),
    (
        "minecraft:shepherd/level_3",
        "{\"values\":[\"minecraft:shepherd/3/yellow_dye_emerald\",\"minecraft:shepherd/3/light_gray_dye_emerald\",\"minecraft:shepherd/3/orange_dye_emerald\",\"minecraft:shepherd/3/red_dye_emerald\",\"minecraft:shepherd/3/pink_dye_emerald\",\"minecraft:shepherd/3/emerald_white_bed\",\"minecraft:shepherd/3/emerald_orange_bed\",\"minecraft:shepherd/3/emerald_magenta_bed\",\"minecraft:shepherd/3/emerald_light_blue_bed\",\"minecraft:shepherd/3/emerald_yellow_bed\",\"minecraft:shepherd/3/emerald_lime_bed\",\"minecraft:shepherd/3/emerald_pink_bed\",\"minecraft:shepherd/3/emerald_gray_bed\",\"minecraft:shepherd/3/emerald_light_gray_bed\",\"minecraft:shepherd/3/emerald_cyan_bed\",\"minecraft:shepherd/3/emerald_purple_bed\",\"minecraft:shepherd/3/emerald_blue_bed\",\"minecraft:shepherd/3/emerald_brown_bed\",\"minecraft:shepherd/3/emerald_green_bed\",\"minecraft:shepherd/3/emerald_red_bed\",\"minecraft:shepherd/3/emerald_black_bed\"]}",
    ),
    (
        "minecraft:shepherd/level_4",
        "{\"values\":[\"minecraft:shepherd/4/brown_dye_emerald\",\"minecraft:shepherd/4/purple_dye_emerald\",\"minecraft:shepherd/4/blue_dye_emerald\",\"minecraft:shepherd/4/green_dye_emerald\",\"minecraft:shepherd/4/magenta_dye_emerald\",\"minecraft:shepherd/4/cyan_dye_emerald\",\"minecraft:shepherd/4/emerald_white_banner\",\"minecraft:shepherd/4/emerald_orange_banner\",\"minecraft:shepherd/4/emerald_magenta_banner\",\"minecraft:shepherd/4/emerald_light_blue_banner\",\"minecraft:shepherd/4/emerald_yellow_banner\",\"minecraft:shepherd/4/emerald_lime_banner\",\"minecraft:shepherd/4/emerald_pink_banner\",\"minecraft:shepherd/4/emerald_gray_banner\",\"minecraft:shepherd/4/emerald_light_gray_banner\",\"minecraft:shepherd/4/emerald_cyan_banner\",\"minecraft:shepherd/4/emerald_purple_banner\",\"minecraft:shepherd/4/emerald_blue_banner\",\"minecraft:shepherd/4/emerald_brown_banner\",\"minecraft:shepherd/4/emerald_green_banner\",\"minecraft:shepherd/4/emerald_red_banner\",\"minecraft:shepherd/4/emerald_black_banner\"]}",
    ),
    (
        "minecraft:shepherd/level_5",
        "{\"values\":[\"minecraft:shepherd/5/emerald_painting\"]}",
    ),
    (
        "minecraft:toolsmith/level_1",
        "{\"values\":[\"#minecraft:common_smith/level_1\",\"minecraft:toolsmith/1/emerald_stone_axe\",\"minecraft:toolsmith/1/emerald_stone_shovel\",\"minecraft:toolsmith/1/emerald_stone_pickaxe\",\"minecraft:toolsmith/1/emerald_stone_hoe\"]}",
    ),
    (
        "minecraft:toolsmith/level_2",
        "{\"values\":[\"#minecraft:common_smith/level_2\"]}",
    ),
    (
        "minecraft:toolsmith/level_3",
        "{\"values\":[\"#minecraft:common_smith/level_3\",\"minecraft:toolsmith/3/flint_emerald\",\"minecraft:toolsmith/3/emerald_enchanted_iron_axe\",\"minecraft:toolsmith/3/emerald_enchanted_iron_shovel\",\"minecraft:toolsmith/3/emerald_enchanted_iron_pickaxe\",\"minecraft:toolsmith/3/emerald_diamond_hoe\"]}",
    ),
    (
        "minecraft:toolsmith/level_4",
        "{\"values\":[\"#minecraft:common_smith/level_4\",\"minecraft:toolsmith/4/emerald_enchanted_diamond_axe\",\"minecraft:toolsmith/4/emerald_enchanted_diamond_shovel\",\"minecraft:toolsmith/4/diamond_emerald\"]}",
    ),
    (
        "minecraft:toolsmith/level_5",
        "{\"values\":[\"#minecraft:common_smith/level_5\",\"minecraft:toolsmith/5/emerald_enchanted_diamond_pickaxe\"]}",
    ),
    (
        "minecraft:wandering_trader/buying",
        "{\"values\":[\"minecraft:wandering_trader/water_bottle_emerald\",\"minecraft:wandering_trader/water_bucket_emerald\",\"minecraft:wandering_trader/milk_bucket_emerald\",\"minecraft:wandering_trader/fermented_spider_eye_emerald\",\"minecraft:wandering_trader/baked_potato_emerald\",\"minecraft:wandering_trader/hay_block_emerald\"]}",
    ),
    (
        "minecraft:wandering_trader/common",
        "{\"values\":[\"minecraft:wandering_trader/emerald_white_dye\",\"minecraft:wandering_trader/emerald_orange_dye\",\"minecraft:wandering_trader/emerald_magenta_dye\",\"minecraft:wandering_trader/emerald_light_blue_dye\",\"minecraft:wandering_trader/emerald_yellow_dye\",\"minecraft:wandering_trader/emerald_lime_dye\",\"minecraft:wandering_trader/emerald_pink_dye\",\"minecraft:wandering_trader/emerald_gray_dye\",\"minecraft:wandering_trader/emerald_light_gray_dye\",\"minecraft:wandering_trader/emerald_cyan_dye\",\"minecraft:wandering_trader/emerald_purple_dye\",\"minecraft:wandering_trader/emerald_blue_dye\",\"minecraft:wandering_trader/emerald_brown_dye\",\"minecraft:wandering_trader/emerald_green_dye\",\"minecraft:wandering_trader/emerald_red_dye\",\"minecraft:wandering_trader/emerald_black_dye\",\"minecraft:wandering_trader/emerald_fish_bucket\",\"minecraft:wandering_trader/emerald_pufferfish_bucket\",\"minecraft:wandering_trader/emerald_sea_pickle\",\"minecraft:wandering_trader/emerald_slime_ball\",\"minecraft:wandering_trader/emerald_glowstone\",\"minecraft:wandering_trader/emerald_nautilus_shell\",\"minecraft:wandering_trader/emerald_fern\",\"minecraft:wandering_trader/emerald_sugar_cane\",\"minecraft:wandering_trader/emerald_pumpkin\",\"minecraft:wandering_trader/emerald_kelp\",\"minecraft:wandering_trader/emerald_cactus\",\"minecraft:wandering_trader/emerald_dandelion\",\"minecraft:wandering_trader/emerald_poppy\",\"minecraft:wandering_trader/emerald_blue_orchid\",\"minecraft:wandering_trader/emerald_allium\",\"minecraft:wandering_trader/emerald_azure_bluet\",\"minecraft:wandering_trader/emerald_red_tulip\",\"minecraft:wandering_trader/emerald_orange_tulip\",\"minecraft:wandering_trader/emerald_white_tulip\",\"minecraft:wandering_trader/emerald_pink_tulip\",\"minecraft:wandering_trader/emerald_oxeye_daisy\",\"minecraft:wandering_trader/emerald_cornflower\",\"minecraft:wandering_trader/emerald_lily_of_the_valley\",\"minecraft:wandering_trader/emerald_open_eyeblossom\",\"minecraft:wandering_trader/emerald_wheat_seeds\",\"minecraft:wandering_trader/emerald_beetroot_seeds\",\"minecraft:wandering_trader/emerald_pumpkin_seeds\",\"minecraft:wandering_trader/emerald_melon_seeds\",\"minecraft:wandering_trader/emerald_acacia_sapling\",\"minecraft:wandering_trader/emerald_birch_sapling\",\"minecraft:wandering_trader/emerald_dark_oak_sapling\",\"minecraft:wandering_trader/emerald_jungle_sapling\",\"minecraft:wandering_trader/emerald_oak_sapling\",\"minecraft:wandering_trader/emerald_spruce_sapling\",\"minecraft:wandering_trader/emerald_cherry_sapling\",\"minecraft:wandering_trader/emerald_pale_oak_sapling\",\"minecraft:wandering_trader/emerald_mangrove_propagule\",\"minecraft:wandering_trader/emerald_poplar_sapling\",\"minecraft:wandering_trader/emerald_brain_coral_block\",\"minecraft:wandering_trader/emerald_bubble_coral_block\",\"minecraft:wandering_trader/emerald_fire_coral_block\",\"minecraft:wandering_trader/emerald_horn_coral_block\",\"minecraft:wandering_trader/emerald_tube_coral_block\",\"minecraft:wandering_trader/emerald_vine\",\"minecraft:wandering_trader/emerald_pale_hanging_moss\",\"minecraft:wandering_trader/emerald_brown_mushroom\",\"minecraft:wandering_trader/emerald_red_mushroom\",\"minecraft:wandering_trader/emerald_lily_pad\",\"minecraft:wandering_trader/emerald_small_dripleaf\",\"minecraft:wandering_trader/emerald_sand\",\"minecraft:wandering_trader/emerald_red_sand\",\"minecraft:wandering_trader/emerald_pointed_dripstone\",\"minecraft:wandering_trader/emerald_sulfur_spike\",\"minecraft:wandering_trader/emerald_icicle\",\"minecraft:wandering_trader/emerald_rooted_dirt\",\"minecraft:wandering_trader/emerald_moss_block\",\"minecraft:wandering_trader/emerald_pale_moss_block\",\"minecraft:wandering_trader/emerald_wildflowers\",\"minecraft:wandering_trader/emerald_dry_tall_grass\",\"minecraft:wandering_trader/emerald_firefly_bush\",\"minecraft:wandering_trader/emerald_golden_dandelion\",\"minecraft:wandering_trader/emerald_name_tag\",\"minecraft:wandering_trader/emerald_shelf_mushroom\",\"minecraft:wandering_trader/emerald_ice_crystal\"]}",
    ),
    (
        "minecraft:wandering_trader/uncommon",
        "{\"values\":[\"minecraft:wandering_trader/emerald_packed_ice\",\"minecraft:wandering_trader/emerald_blue_ice\",\"minecraft:wandering_trader/emerald_gunpowder\",\"minecraft:wandering_trader/emerald_podzol\",\"minecraft:wandering_trader/emerald_acacia_log\",\"minecraft:wandering_trader/emerald_birch_log\",\"minecraft:wandering_trader/emerald_dark_oak_log\",\"minecraft:wandering_trader/emerald_jungle_log\",\"minecraft:wandering_trader/emerald_oak_log\",\"minecraft:wandering_trader/emerald_spruce_log\",\"minecraft:wandering_trader/emerald_cherry_log\",\"minecraft:wandering_trader/emerald_mangrove_log\",\"minecraft:wandering_trader/emerald_pale_oak_log\",\"minecraft:wandering_trader/emerald_poplar_log\",\"minecraft:wandering_trader/emerald_enchanted_iron_pickaxe\",\"minecraft:wandering_trader/emerald_long_invisibility_potion\"]}",
    ),
    (
        "minecraft:weaponsmith/level_1",
        "{\"values\":[\"#minecraft:common_smith/level_1\",\"minecraft:weaponsmith/1/emerald_iron_axe\",\"minecraft:weaponsmith/1/emerald_enchanted_iron_sword\"]}",
    ),
    (
        "minecraft:weaponsmith/level_2",
        "{\"values\":[\"#minecraft:common_smith/level_2\"]}",
    ),
    (
        "minecraft:weaponsmith/level_3",
        "{\"values\":[\"#minecraft:common_smith/level_3\",\"minecraft:weaponsmith/3/flint_emerald\"]}",
    ),
    (
        "minecraft:weaponsmith/level_4",
        "{\"values\":[\"#minecraft:common_smith/level_4\",\"minecraft:weaponsmith/4/emerald_enchanted_diamond_axe\",\"minecraft:weaponsmith/4/diamond_emerald\"]}",
    ),
    (
        "minecraft:weaponsmith/level_5",
        "{\"values\":[\"#minecraft:common_smith/level_5\",\"minecraft:weaponsmith/5/emerald_enchanted_diamond_sword\"]}",
    ),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[repr(i32)]
pub enum VillagerProfession {
    None,
    Armorer,
    Butcher,
    Cartographer,
    Cleric,
    Farmer,
    Fisherman,
    Fletcher,
    Leatherworker,
    Librarian,
    Mason,
    Nitwit,
    Shepherd,
    Toolsmith,
    Weaponsmith,
}
impl VillagerProfession {
    #[must_use]
    pub const fn from_i32(id: i32) -> Option<Self> {
        match id {
            0i32 => Some(Self::None),
            1i32 => Some(Self::Armorer),
            2i32 => Some(Self::Butcher),
            3i32 => Some(Self::Cartographer),
            4i32 => Some(Self::Cleric),
            5i32 => Some(Self::Farmer),
            6i32 => Some(Self::Fisherman),
            7i32 => Some(Self::Fletcher),
            8i32 => Some(Self::Leatherworker),
            9i32 => Some(Self::Librarian),
            10i32 => Some(Self::Mason),
            11i32 => Some(Self::Nitwit),
            12i32 => Some(Self::Shepherd),
            13i32 => Some(Self::Toolsmith),
            14i32 => Some(Self::Weaponsmith),
            _ => None,
        }
    }
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub const fn work_sound(&self) -> Option<crate::sound::Sound> {
        match self {
            Self::None => None,
            Self::Armorer => Some(crate::sound::Sound::EntityVillagerWorkArmorer),
            Self::Butcher => Some(crate::sound::Sound::EntityVillagerWorkButcher),
            Self::Cartographer => Some(crate::sound::Sound::EntityVillagerWorkCartographer),
            Self::Cleric => Some(crate::sound::Sound::EntityVillagerWorkCleric),
            Self::Farmer => Some(crate::sound::Sound::EntityVillagerWorkFarmer),
            Self::Fisherman => Some(crate::sound::Sound::EntityVillagerWorkFisherman),
            Self::Fletcher => Some(crate::sound::Sound::EntityVillagerWorkFletcher),
            Self::Leatherworker => Some(crate::sound::Sound::EntityVillagerWorkLeatherworker),
            Self::Librarian => Some(crate::sound::Sound::EntityVillagerWorkLibrarian),
            Self::Mason => Some(crate::sound::Sound::EntityVillagerWorkMason),
            Self::Nitwit => None,
            Self::Shepherd => Some(crate::sound::Sound::EntityVillagerWorkShepherd),
            Self::Toolsmith => Some(crate::sound::Sound::EntityVillagerWorkToolsmith),
            Self::Weaponsmith => Some(crate::sound::Sound::EntityVillagerWorkWeaponsmith),
        }
    }
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub const fn requested_items(&self) -> &'static [&'static crate::item::Item] {
        match self {
            Self::None => &[],
            Self::Armorer => &[],
            Self::Butcher => &[],
            Self::Cartographer => &[],
            Self::Cleric => &[],
            Self::Farmer => &[
                &crate::item::Item::WHEAT,
                &crate::item::Item::WHEAT_SEEDS,
                &crate::item::Item::BEETROOT_SEEDS,
                &crate::item::Item::BONE_MEAL,
            ],
            Self::Fisherman => &[],
            Self::Fletcher => &[],
            Self::Leatherworker => &[],
            Self::Librarian => &[],
            Self::Mason => &[],
            Self::Nitwit => &[],
            Self::Shepherd => &[],
            Self::Toolsmith => &[],
            Self::Weaponsmith => &[],
        }
    }
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub const fn secondary_poi(&self) -> &'static [&'static crate::Block] {
        match self {
            Self::None => &[],
            Self::Armorer => &[],
            Self::Butcher => &[],
            Self::Cartographer => &[],
            Self::Cleric => &[],
            Self::Farmer => &[&crate::Block::FARMLAND],
            Self::Fisherman => &[],
            Self::Fletcher => &[],
            Self::Leatherworker => &[],
            Self::Librarian => &[],
            Self::Mason => &[],
            Self::Nitwit => &[],
            Self::Shepherd => &[],
            Self::Toolsmith => &[],
            Self::Weaponsmith => &[],
        }
    }
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub const fn held_job_site(&self) -> &'static [crate::poi_type::PoiType] {
        match self {
            Self::None => &[],
            Self::Armorer => &[crate::poi_type::PoiType::Armorer],
            Self::Butcher => &[crate::poi_type::PoiType::Butcher],
            Self::Cartographer => &[crate::poi_type::PoiType::Cartographer],
            Self::Cleric => &[crate::poi_type::PoiType::Cleric],
            Self::Farmer => &[crate::poi_type::PoiType::Farmer],
            Self::Fisherman => &[crate::poi_type::PoiType::Fisherman],
            Self::Fletcher => &[crate::poi_type::PoiType::Fletcher],
            Self::Leatherworker => &[crate::poi_type::PoiType::Leatherworker],
            Self::Librarian => &[crate::poi_type::PoiType::Librarian],
            Self::Mason => &[crate::poi_type::PoiType::Mason],
            Self::Nitwit => &[],
            Self::Shepherd => &[crate::poi_type::PoiType::Shepherd],
            Self::Toolsmith => &[crate::poi_type::PoiType::Toolsmith],
            Self::Weaponsmith => &[crate::poi_type::PoiType::Weaponsmith],
        }
    }
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub const fn acquirable_job_site(&self) -> &'static [crate::poi_type::PoiType] {
        match self {
            Self::None => &[
                crate::poi_type::PoiType::Armorer,
                crate::poi_type::PoiType::Butcher,
                crate::poi_type::PoiType::Cartographer,
                crate::poi_type::PoiType::Cleric,
                crate::poi_type::PoiType::Farmer,
                crate::poi_type::PoiType::Fisherman,
                crate::poi_type::PoiType::Fletcher,
                crate::poi_type::PoiType::Leatherworker,
                crate::poi_type::PoiType::Librarian,
                crate::poi_type::PoiType::Mason,
                crate::poi_type::PoiType::Shepherd,
                crate::poi_type::PoiType::Toolsmith,
                crate::poi_type::PoiType::Weaponsmith,
            ],
            Self::Armorer => &[crate::poi_type::PoiType::Armorer],
            Self::Butcher => &[crate::poi_type::PoiType::Butcher],
            Self::Cartographer => &[crate::poi_type::PoiType::Cartographer],
            Self::Cleric => &[crate::poi_type::PoiType::Cleric],
            Self::Farmer => &[crate::poi_type::PoiType::Farmer],
            Self::Fisherman => &[crate::poi_type::PoiType::Fisherman],
            Self::Fletcher => &[crate::poi_type::PoiType::Fletcher],
            Self::Leatherworker => &[crate::poi_type::PoiType::Leatherworker],
            Self::Librarian => &[crate::poi_type::PoiType::Librarian],
            Self::Mason => &[crate::poi_type::PoiType::Mason],
            Self::Nitwit => &[],
            Self::Shepherd => &[crate::poi_type::PoiType::Shepherd],
            Self::Toolsmith => &[crate::poi_type::PoiType::Toolsmith],
            Self::Weaponsmith => &[crate::poi_type::PoiType::Weaponsmith],
        }
    }
    #[must_use]
    pub fn from_held_job_site(poi_type: crate::poi_type::PoiType) -> Option<Self> {
        [
            Self::Armorer,
            Self::Butcher,
            Self::Cartographer,
            Self::Cleric,
            Self::Farmer,
            Self::Fisherman,
            Self::Fletcher,
            Self::Leatherworker,
            Self::Librarian,
            Self::Mason,
            Self::Shepherd,
            Self::Toolsmith,
            Self::Weaponsmith,
        ]
        .into_iter()
        .find(|profession| profession.held_job_site().contains(&poi_type))
    }
    #[must_use]
    pub const fn translation_key(&self) -> &'static str {
        match self {
            Self::None => "entity.minecraft.villager.none",
            Self::Armorer => "entity.minecraft.villager.armorer",
            Self::Butcher => "entity.minecraft.villager.butcher",
            Self::Cartographer => "entity.minecraft.villager.cartographer",
            Self::Cleric => "entity.minecraft.villager.cleric",
            Self::Farmer => "entity.minecraft.villager.farmer",
            Self::Fisherman => "entity.minecraft.villager.fisherman",
            Self::Fletcher => "entity.minecraft.villager.fletcher",
            Self::Leatherworker => "entity.minecraft.villager.leatherworker",
            Self::Librarian => "entity.minecraft.villager.librarian",
            Self::Mason => "entity.minecraft.villager.mason",
            Self::Nitwit => "entity.minecraft.villager.nitwit",
            Self::Shepherd => "entity.minecraft.villager.shepherd",
            Self::Toolsmith => "entity.minecraft.villager.toolsmith",
            Self::Weaponsmith => "entity.minecraft.villager.weaponsmith",
        }
    }
    #[must_use]
    pub const fn to_name(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Armorer => "armorer",
            Self::Butcher => "butcher",
            Self::Cartographer => "cartographer",
            Self::Cleric => "cleric",
            Self::Farmer => "farmer",
            Self::Fisherman => "fisherman",
            Self::Fletcher => "fletcher",
            Self::Leatherworker => "leatherworker",
            Self::Librarian => "librarian",
            Self::Mason => "mason",
            Self::Nitwit => "nitwit",
            Self::Shepherd => "shepherd",
            Self::Toolsmith => "toolsmith",
            Self::Weaponsmith => "weaponsmith",
        }
    }
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let clean = match name.strip_prefix("minecraft:") {
            Some(stripped) => stripped,
            None => name,
        };
        match clean {
            "none" => Some(Self::None),
            "armorer" => Some(Self::Armorer),
            "butcher" => Some(Self::Butcher),
            "cartographer" => Some(Self::Cartographer),
            "cleric" => Some(Self::Cleric),
            "farmer" => Some(Self::Farmer),
            "fisherman" => Some(Self::Fisherman),
            "fletcher" => Some(Self::Fletcher),
            "leatherworker" => Some(Self::Leatherworker),
            "librarian" => Some(Self::Librarian),
            "mason" => Some(Self::Mason),
            "nitwit" => Some(Self::Nitwit),
            "shepherd" => Some(Self::Shepherd),
            "toolsmith" => Some(Self::Toolsmith),
            "weaponsmith" => Some(Self::Weaponsmith),
            _ => None,
        }
    }
    #[must_use]
    #[allow(clippy::too_many_lines, clippy::match_same_arms)]
    pub const fn trade_set(&self, level: i32) -> Option<VillagerTradeSet> {
        match self {
            Self::None => None,
            Self::Armorer => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_ARMORER_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_ARMORER_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_ARMORER_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_ARMORER_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_ARMORER_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Butcher => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_BUTCHER_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_BUTCHER_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_BUTCHER_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_BUTCHER_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_BUTCHER_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Cartographer => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_CARTOGRAPHER_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_CARTOGRAPHER_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_CARTOGRAPHER_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_CARTOGRAPHER_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_CARTOGRAPHER_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Cleric => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_CLERIC_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_CLERIC_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_CLERIC_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_CLERIC_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_CLERIC_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Farmer => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_FARMER_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_FARMER_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_FARMER_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_FARMER_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_FARMER_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Fisherman => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_FISHERMAN_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_FISHERMAN_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_FISHERMAN_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_FISHERMAN_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_FISHERMAN_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Fletcher => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_FLETCHER_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_FLETCHER_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_FLETCHER_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_FLETCHER_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_FLETCHER_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Leatherworker => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_LEATHERWORKER_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_LEATHERWORKER_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_LEATHERWORKER_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_LEATHERWORKER_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_LEATHERWORKER_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Librarian => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_LIBRARIAN_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_LIBRARIAN_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_LIBRARIAN_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_LIBRARIAN_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_LIBRARIAN_LEVEL_5,
                    amount: 3i32,
                }),
                _ => None,
            },
            Self::Mason => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_MASON_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_MASON_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_MASON_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_MASON_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_MASON_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Nitwit => None,
            Self::Shepherd => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_SHEPHERD_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_SHEPHERD_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_SHEPHERD_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_SHEPHERD_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_SHEPHERD_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Toolsmith => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_TOOLSMITH_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_TOOLSMITH_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_TOOLSMITH_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_TOOLSMITH_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_TOOLSMITH_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
            Self::Weaponsmith => match level {
                1i32 => Some(VillagerTradeSet {
                    trades: TRADES_WEAPONSMITH_LEVEL_1,
                    amount: 2i32,
                }),
                2i32 => Some(VillagerTradeSet {
                    trades: TRADES_WEAPONSMITH_LEVEL_2,
                    amount: 2i32,
                }),
                3i32 => Some(VillagerTradeSet {
                    trades: TRADES_WEAPONSMITH_LEVEL_3,
                    amount: 2i32,
                }),
                4i32 => Some(VillagerTradeSet {
                    trades: TRADES_WEAPONSMITH_LEVEL_4,
                    amount: 2i32,
                }),
                5i32 => Some(VillagerTradeSet {
                    trades: TRADES_WEAPONSMITH_LEVEL_5,
                    amount: 2i32,
                }),
                _ => None,
            },
        }
    }
    #[doc = r" Vanilla `VillagerProfession.tradeSetsByLevel`: the trade set for `level`."]
    #[must_use]
    #[allow(clippy::match_same_arms)]
    pub const fn trade_set_key(&self, level: i32) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Armorer => match level {
                1i32 => Some("minecraft:armorer/level_1"),
                2i32 => Some("minecraft:armorer/level_2"),
                3i32 => Some("minecraft:armorer/level_3"),
                4i32 => Some("minecraft:armorer/level_4"),
                5i32 => Some("minecraft:armorer/level_5"),
                _ => None,
            },
            Self::Butcher => match level {
                1i32 => Some("minecraft:butcher/level_1"),
                2i32 => Some("minecraft:butcher/level_2"),
                3i32 => Some("minecraft:butcher/level_3"),
                4i32 => Some("minecraft:butcher/level_4"),
                5i32 => Some("minecraft:butcher/level_5"),
                _ => None,
            },
            Self::Cartographer => match level {
                1i32 => Some("minecraft:cartographer/level_1"),
                2i32 => Some("minecraft:cartographer/level_2"),
                3i32 => Some("minecraft:cartographer/level_3"),
                4i32 => Some("minecraft:cartographer/level_4"),
                5i32 => Some("minecraft:cartographer/level_5"),
                _ => None,
            },
            Self::Cleric => match level {
                1i32 => Some("minecraft:cleric/level_1"),
                2i32 => Some("minecraft:cleric/level_2"),
                3i32 => Some("minecraft:cleric/level_3"),
                4i32 => Some("minecraft:cleric/level_4"),
                5i32 => Some("minecraft:cleric/level_5"),
                _ => None,
            },
            Self::Farmer => match level {
                1i32 => Some("minecraft:farmer/level_1"),
                2i32 => Some("minecraft:farmer/level_2"),
                3i32 => Some("minecraft:farmer/level_3"),
                4i32 => Some("minecraft:farmer/level_4"),
                5i32 => Some("minecraft:farmer/level_5"),
                _ => None,
            },
            Self::Fisherman => match level {
                1i32 => Some("minecraft:fisherman/level_1"),
                2i32 => Some("minecraft:fisherman/level_2"),
                3i32 => Some("minecraft:fisherman/level_3"),
                4i32 => Some("minecraft:fisherman/level_4"),
                5i32 => Some("minecraft:fisherman/level_5"),
                _ => None,
            },
            Self::Fletcher => match level {
                1i32 => Some("minecraft:fletcher/level_1"),
                2i32 => Some("minecraft:fletcher/level_2"),
                3i32 => Some("minecraft:fletcher/level_3"),
                4i32 => Some("minecraft:fletcher/level_4"),
                5i32 => Some("minecraft:fletcher/level_5"),
                _ => None,
            },
            Self::Leatherworker => match level {
                1i32 => Some("minecraft:leatherworker/level_1"),
                2i32 => Some("minecraft:leatherworker/level_2"),
                3i32 => Some("minecraft:leatherworker/level_3"),
                4i32 => Some("minecraft:leatherworker/level_4"),
                5i32 => Some("minecraft:leatherworker/level_5"),
                _ => None,
            },
            Self::Librarian => match level {
                1i32 => Some("minecraft:librarian/level_1"),
                2i32 => Some("minecraft:librarian/level_2"),
                3i32 => Some("minecraft:librarian/level_3"),
                4i32 => Some("minecraft:librarian/level_4"),
                5i32 => Some("minecraft:librarian/level_5"),
                _ => None,
            },
            Self::Mason => match level {
                1i32 => Some("minecraft:mason/level_1"),
                2i32 => Some("minecraft:mason/level_2"),
                3i32 => Some("minecraft:mason/level_3"),
                4i32 => Some("minecraft:mason/level_4"),
                5i32 => Some("minecraft:mason/level_5"),
                _ => None,
            },
            Self::Nitwit => None,
            Self::Shepherd => match level {
                1i32 => Some("minecraft:shepherd/level_1"),
                2i32 => Some("minecraft:shepherd/level_2"),
                3i32 => Some("minecraft:shepherd/level_3"),
                4i32 => Some("minecraft:shepherd/level_4"),
                5i32 => Some("minecraft:shepherd/level_5"),
                _ => None,
            },
            Self::Toolsmith => match level {
                1i32 => Some("minecraft:toolsmith/level_1"),
                2i32 => Some("minecraft:toolsmith/level_2"),
                3i32 => Some("minecraft:toolsmith/level_3"),
                4i32 => Some("minecraft:toolsmith/level_4"),
                5i32 => Some("minecraft:toolsmith/level_5"),
                _ => None,
            },
            Self::Weaponsmith => match level {
                1i32 => Some("minecraft:weaponsmith/level_1"),
                2i32 => Some("minecraft:weaponsmith/level_2"),
                3i32 => Some("minecraft:weaponsmith/level_3"),
                4i32 => Some("minecraft:weaponsmith/level_4"),
                5i32 => Some("minecraft:weaponsmith/level_5"),
                _ => None,
            },
        }
    }
}
impl TryFrom<i32> for VillagerProfession {
    type Error = ();
    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value).ok_or(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[repr(i32)]
pub enum VillagerType {
    Desert,
    Jungle,
    Plains,
    Savanna,
    Snow,
    Swamp,
    Taiga,
}
impl VillagerType {
    #[must_use]
    pub const fn from_i32(id: i32) -> Option<Self> {
        match id {
            0i32 => Some(Self::Desert),
            1i32 => Some(Self::Jungle),
            2i32 => Some(Self::Plains),
            3i32 => Some(Self::Savanna),
            4i32 => Some(Self::Snow),
            5i32 => Some(Self::Swamp),
            6i32 => Some(Self::Taiga),
            _ => None,
        }
    }
    #[must_use]
    pub const fn to_name(&self) -> &'static str {
        match self {
            Self::Desert => "desert",
            Self::Jungle => "jungle",
            Self::Plains => "plains",
            Self::Savanna => "savanna",
            Self::Snow => "snow",
            Self::Swamp => "swamp",
            Self::Taiga => "taiga",
        }
    }
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let clean = match name.strip_prefix("minecraft:") {
            Some(stripped) => stripped,
            None => name,
        };
        match clean {
            "desert" => Some(Self::Desert),
            "jungle" => Some(Self::Jungle),
            "plains" => Some(Self::Plains),
            "savanna" => Some(Self::Savanna),
            "snow" => Some(Self::Snow),
            "swamp" => Some(Self::Swamp),
            "taiga" => Some(Self::Taiga),
            _ => None,
        }
    }
}
impl TryFrom<i32> for VillagerType {
    type Error = ();
    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value).ok_or(())
    }
}
