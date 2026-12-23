//! Vanilla `BlockSetType` and the fence gate part of `WoodType`.

use pumpkin_data::Block;
use pumpkin_data::sound::Sound;
use pumpkin_data::tag::{self, Taggable};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockSetType {
    Wood,
    Cherry,
    Nether,
    Bamboo,
    Iron,
    Copper,
    Gold,
    Stone,
}

impl BlockSetType {
    /// The set of a door, trapdoor, fence gate, button or pressure plate.
    #[must_use]
    pub fn of(block: &Block) -> Self {
        let name = block.name;
        if name.starts_with("cherry_") {
            Self::Cherry
        } else if name.starts_with("crimson_") || name.starts_with("warped_") {
            Self::Nether
        } else if name.starts_with("bamboo_") {
            Self::Bamboo
        } else if name.starts_with("iron_") || name == "heavy_weighted_pressure_plate" {
            Self::Iron
        } else if name == "light_weighted_pressure_plate" {
            Self::Gold
        } else if block.has_tag(&tag::Block::MINECRAFT_STONE_BUTTONS)
            || block.has_tag(&tag::Block::MINECRAFT_STONE_PRESSURE_PLATES)
        {
            Self::Stone
        } else if block.has_tag(&tag::Block::MINECRAFT_WOODEN_DOORS)
            || block.has_tag(&tag::Block::MINECRAFT_WOODEN_TRAPDOORS)
            || block.has_tag(&tag::Block::MINECRAFT_FENCE_GATES)
            || block.has_tag(&tag::Block::MINECRAFT_WOODEN_BUTTONS)
            || block.has_tag(&tag::Block::MINECRAFT_WOODEN_PRESSURE_PLATES)
        {
            Self::Wood
        } else {
            Self::Copper
        }
    }

    /// `canOpenByHand`; `canOpenByWindCharge` has the same value for every door and trapdoor.
    #[must_use]
    pub const fn can_open_by_hand(self) -> bool {
        !matches!(self, Self::Iron | Self::Gold)
    }

    #[must_use]
    pub const fn door_sound(self, open: bool) -> Sound {
        match (self, open) {
            (Self::Wood, true) => Sound::BlockWoodenDoorOpen,
            (Self::Wood, false) => Sound::BlockWoodenDoorClose,
            (Self::Cherry, true) => Sound::BlockCherryWoodDoorOpen,
            (Self::Cherry, false) => Sound::BlockCherryWoodDoorClose,
            (Self::Nether, true) => Sound::BlockNetherWoodDoorOpen,
            (Self::Nether, false) => Sound::BlockNetherWoodDoorClose,
            (Self::Bamboo, true) => Sound::BlockBambooWoodDoorOpen,
            (Self::Bamboo, false) => Sound::BlockBambooWoodDoorClose,
            (Self::Iron | Self::Gold | Self::Stone, true) => Sound::BlockIronDoorOpen,
            (Self::Iron | Self::Gold | Self::Stone, false) => Sound::BlockIronDoorClose,
            (Self::Copper, true) => Sound::BlockCopperDoorOpen,
            (Self::Copper, false) => Sound::BlockCopperDoorClose,
        }
    }

    #[must_use]
    pub const fn trapdoor_sound(self, open: bool) -> Sound {
        match (self, open) {
            (Self::Wood, true) => Sound::BlockWoodenTrapdoorOpen,
            (Self::Wood, false) => Sound::BlockWoodenTrapdoorClose,
            (Self::Cherry, true) => Sound::BlockCherryWoodTrapdoorOpen,
            (Self::Cherry, false) => Sound::BlockCherryWoodTrapdoorClose,
            (Self::Nether, true) => Sound::BlockNetherWoodTrapdoorOpen,
            (Self::Nether, false) => Sound::BlockNetherWoodTrapdoorClose,
            (Self::Bamboo, true) => Sound::BlockBambooWoodTrapdoorOpen,
            (Self::Bamboo, false) => Sound::BlockBambooWoodTrapdoorClose,
            (Self::Iron | Self::Gold | Self::Stone, true) => Sound::BlockIronTrapdoorOpen,
            (Self::Iron | Self::Gold | Self::Stone, false) => Sound::BlockIronTrapdoorClose,
            (Self::Copper, true) => Sound::BlockCopperTrapdoorOpen,
            (Self::Copper, false) => Sound::BlockCopperTrapdoorClose,
        }
    }

    #[must_use]
    pub const fn button_sound(self, on: bool) -> Sound {
        match (self, on) {
            (Self::Wood, true) => Sound::BlockWoodenButtonClickOn,
            (Self::Wood, false) => Sound::BlockWoodenButtonClickOff,
            (Self::Cherry, true) => Sound::BlockCherryWoodButtonClickOn,
            (Self::Cherry, false) => Sound::BlockCherryWoodButtonClickOff,
            (Self::Nether, true) => Sound::BlockNetherWoodButtonClickOn,
            (Self::Nether, false) => Sound::BlockNetherWoodButtonClickOff,
            (Self::Bamboo, true) => Sound::BlockBambooWoodButtonClickOn,
            (Self::Bamboo, false) => Sound::BlockBambooWoodButtonClickOff,
            (_, true) => Sound::BlockStoneButtonClickOn,
            (_, false) => Sound::BlockStoneButtonClickOff,
        }
    }

    #[must_use]
    pub const fn pressure_plate_sound(self, on: bool) -> Sound {
        match (self, on) {
            (Self::Wood, true) => Sound::BlockWoodenPressurePlateClickOn,
            (Self::Wood, false) => Sound::BlockWoodenPressurePlateClickOff,
            (Self::Cherry, true) => Sound::BlockCherryWoodPressurePlateClickOn,
            (Self::Cherry, false) => Sound::BlockCherryWoodPressurePlateClickOff,
            (Self::Nether, true) => Sound::BlockNetherWoodPressurePlateClickOn,
            (Self::Nether, false) => Sound::BlockNetherWoodPressurePlateClickOff,
            (Self::Bamboo, true) => Sound::BlockBambooWoodPressurePlateClickOn,
            (Self::Bamboo, false) => Sound::BlockBambooWoodPressurePlateClickOff,
            (Self::Stone, true) => Sound::BlockStonePressurePlateClickOn,
            (Self::Stone, false) => Sound::BlockStonePressurePlateClickOff,
            (_, true) => Sound::BlockMetalPressurePlateClickOn,
            (_, false) => Sound::BlockMetalPressurePlateClickOff,
        }
    }

    /// `canButtonBeActivatedByArrows`: only the wooden sets.
    #[must_use]
    pub const fn button_activated_by_arrows(self) -> bool {
        matches!(
            self,
            Self::Wood | Self::Cherry | Self::Nether | Self::Bamboo
        )
    }

    #[must_use]
    pub const fn fence_gate_sound(self, open: bool) -> Sound {
        match (self, open) {
            (Self::Cherry, true) => Sound::BlockCherryWoodFenceGateOpen,
            (Self::Cherry, false) => Sound::BlockCherryWoodFenceGateClose,
            (Self::Nether, true) => Sound::BlockNetherWoodFenceGateOpen,
            (Self::Nether, false) => Sound::BlockNetherWoodFenceGateClose,
            (Self::Bamboo, true) => Sound::BlockBambooWoodFenceGateOpen,
            (Self::Bamboo, false) => Sound::BlockBambooWoodFenceGateClose,
            (_, true) => Sound::BlockFenceGateOpen,
            (_, false) => Sound::BlockFenceGateClose,
        }
    }
}
