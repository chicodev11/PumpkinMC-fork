use crate::block::blocks::amethyst::{AmethystBlock, BuddingAmethystBlock, SolidAmethystBlock};
use crate::block::blocks::anvil::AnvilBlock;
use crate::block::blocks::banners::BannerBlock;
use crate::block::blocks::barrel::BarrelBlock;
use crate::block::blocks::barrier::BarrierBlock;
use crate::block::blocks::beacon::BeaconBlock;
use crate::block::blocks::bed::BedBlock;
use crate::block::blocks::beehive::BeehiveBlock;
use crate::block::blocks::bonemealable_feature_placer::BonemealableFeaturePlacerBlock;
use crate::block::blocks::brewing_stand::BrewingStandBlock;
use crate::block::blocks::brushable_block::BrushableBlock;
use crate::block::blocks::bubble_column::{BubbleColumnBlock, LiquidBlock};
use crate::block::blocks::cake::CakeBlock;
use crate::block::blocks::campfire::CampfireBlock;
use crate::block::blocks::candle_cakes::CandleCakeBlock;
use crate::block::blocks::candles::CandleBlock;
use crate::block::blocks::carpet::{CarpetBlock, MossCarpetBlock, PaleMossCarpetBlock};
use crate::block::blocks::cartography_table::CartographyTableBlock;
use crate::block::blocks::carved_pumpkin::CarvedPumpkinBlock;
use crate::block::blocks::cauldron::CauldronBlock;
use crate::block::blocks::chests::{ChestBlock, CopperChestBlock, TrappedChestBlock};
use crate::block::blocks::chiseled_bookshelf::ChiseledBookshelfBlock;
use crate::block::blocks::command::CommandBlock;
use crate::block::blocks::composter::ComposterBlock;
use crate::block::blocks::conduit::ConduitBlock;
use crate::block::blocks::coral::coral_block::CoralBlock;
use crate::block::blocks::coral::coral_fan::CoralFanBlock;
use crate::block::blocks::coral::coral_plant::CoralPlantBlock;
use crate::block::blocks::creaking_heart::CreakingHeartBlock;
use crate::block::blocks::decorated_pot::DecoratedPotBlock;
use crate::block::blocks::dirt_path::DirtPathBlock;
use crate::block::blocks::doors::DoorBlock;
use crate::block::blocks::dripstone::DripstoneBlock;
use crate::block::blocks::end_gateway::EndGatewayBlock;
use crate::block::blocks::end_portal::EndPortalBlock;
use crate::block::blocks::end_portal_frame::EndPortalFrameBlock;
use crate::block::blocks::falling::FallingBlock;
use crate::block::blocks::farmland::FarmlandBlock;
use crate::block::blocks::fence_gates::FenceGateBlock;
use crate::block::blocks::fences::FenceBlock;
use crate::block::blocks::fire::fire::FireBlock;
use crate::block::blocks::fire::soul_fire::SoulFireBlock;
use crate::block::blocks::fletching_table::FletchingTableBlock;
use crate::block::blocks::flower_pots::FlowerPotBlock;
use crate::block::blocks::furnace::FurnaceBlock;
use crate::block::blocks::glass_panes::GlassPaneBlock;
use crate::block::blocks::glazed_terracotta::GlazedTerracottaBlock;
use crate::block::blocks::grass_block::GrassBlock;
use crate::block::blocks::grindstone::GrindstoneBlock;
use crate::block::blocks::hay::HayBlock;
use crate::block::blocks::honey::HoneyBlock;
use crate::block::blocks::ice::{BrittleIceBlock, FrostedIceBlock, IceBlock};
use crate::block::blocks::infested::InfestedBlock;
use crate::block::blocks::iron_bars::IronBarsBlock;
use crate::block::blocks::jigsaw::JigsawBlock;
use crate::block::blocks::leaves::LeavesBlock;
use crate::block::blocks::light::LightBlock;
use crate::block::blocks::logs::LogBlock;
use crate::block::blocks::loom::LoomBlock;
use crate::block::blocks::magma::MagmaBlock;
use crate::block::blocks::mangrove_roots::MangroveRootsBlock;
use crate::block::blocks::mud::MudBlock;
use crate::block::blocks::nether_portal::NetherPortalBlock;
use crate::block::blocks::note::NoteBlock;
use crate::block::blocks::nylium::NyliumBlock;
use crate::block::blocks::piston::piston::PistonBlock;
use crate::block::blocks::piston::piston_extension::PistonExtensionBlock;
use crate::block::blocks::piston::piston_head::PistonHeadBlock;
use crate::block::blocks::plant::azalea::AzaleaBlock;
use crate::block::blocks::plant::bamboo::BambooBlock;
use crate::block::blocks::plant::bamboo_sapling::BambooSaplingBlock;
use crate::block::blocks::plant::big_dripleaf::BigDripleafBlock;
use crate::block::blocks::plant::big_dripleaf_stem::BigDripleafStemBlock;
use crate::block::blocks::plant::bush::BushBlock;
use crate::block::blocks::plant::cactus::CactusBlock;
use crate::block::blocks::plant::cactus_flower::CactusFlowerBlock;
use crate::block::blocks::plant::cave_vines::CaveVinesBlock;
use crate::block::blocks::plant::chorus_flower::ChorusFlowerBlock;
use crate::block::blocks::plant::chorus_plant::ChorusPlantBlock;
use crate::block::blocks::plant::cocoa::CocoaBlock;
use crate::block::blocks::plant::crop::beetroot::BeetrootBlock;
use crate::block::blocks::plant::crop::carrot::CarrotBlock;
use crate::block::blocks::plant::crop::nether_wart::NetherWartBlock;
use crate::block::blocks::plant::crop::pitcher_crop::PitcherCropBlock;
use crate::block::blocks::plant::crop::potatoes::PotatoBlock;
use crate::block::blocks::plant::crop::sweet_berry_bush::SweetBerryBushBlock;
use crate::block::blocks::plant::crop::torch_flower::TorchFlowerBlock;
use crate::block::blocks::plant::crop::wheat::WheatBlock;
use crate::block::blocks::plant::dry_vegetation::DryVegetationBlock;
use crate::block::blocks::plant::eyeblossom::EyeblossomBlock;
use crate::block::blocks::plant::flower::FlowerBlock;
use crate::block::blocks::plant::flowerbed::FlowerbedBlock;
use crate::block::blocks::plant::fungus::FungusBlock;
use crate::block::blocks::plant::hanging_roots::HangingRootsBlock;
use crate::block::blocks::plant::kelp::KelpBlock;
use crate::block::blocks::plant::leaf_litter::LeafLitterBlock;
use crate::block::blocks::plant::lily_pad::LilyPadBlock;
use crate::block::blocks::plant::mangrove_propagule::MangrovePropaguleBlock;
use crate::block::blocks::plant::mushroom_plant::MushroomPlantBlock;
use crate::block::blocks::plant::nether_sprouts::NetherSproutsBlock;
use crate::block::blocks::plant::roots::RootsBlock;
use crate::block::blocks::plant::sapling::SaplingBlock;
use crate::block::blocks::plant::sea_pickles::SeaPickleBlock;
use crate::block::blocks::plant::seagrass::SeaGrassBlock;
use crate::block::blocks::plant::shelf_mushroom::ShelfMushroomBlock;
use crate::block::blocks::plant::short_plant::ShortPlantBlock;
use crate::block::blocks::plant::small_dripleaf::SmallDripleafBlock;
use crate::block::blocks::plant::spore_blossom::SporeBlossomBlock;
use crate::block::blocks::plant::sugar_cane::SugarCaneBlock;
use crate::block::blocks::plant::tall_plant::TallPlantBlock;
use crate::block::blocks::plant::tall_seagrass::TallSeaGrassBlock;
use crate::block::blocks::plant::twisting_vines::TwistingVinesBlock;
use crate::block::blocks::plant::weeping_vines::WeepingVinesBlock;
use crate::block::blocks::plant::wither_rose::WitherRoseBlock;
use crate::block::blocks::powder_snow::PowderSnowBlock;
use crate::block::blocks::pumpkin::PumpkinBlock;
use crate::block::blocks::redstone::bell::BellBlock;
use crate::block::blocks::redstone::buttons::ButtonBlock;
use crate::block::blocks::redstone::comparator::ComparatorBlock;
use crate::block::blocks::redstone::copper_bulb::CopperBulbBlock;
use crate::block::blocks::redstone::crafter::CrafterBlock;
use crate::block::blocks::redstone::daylight_detector::DaylightDetectorBlock;
use crate::block::blocks::redstone::dispenser::DispenserBlock;
use crate::block::blocks::redstone::dropper::DropperBlock;
use crate::block::blocks::redstone::lever::LeverBlock;
use crate::block::blocks::redstone::lightning_rod::LightningRodBlock;
use crate::block::blocks::redstone::observer::ObserverBlock;
use crate::block::blocks::redstone::pressure_plate::plate::PressurePlateBlock;
use crate::block::blocks::redstone::pressure_plate::weighted::WeightedPressurePlateBlock;
use crate::block::blocks::redstone::rails::activator_rail::ActivatorRailBlock;
use crate::block::blocks::redstone::rails::detector_rail::DetectorRailBlock;
use crate::block::blocks::redstone::rails::powered_rail::PoweredRailBlock;
use crate::block::blocks::redstone::rails::rail::RailBlock;
use crate::block::blocks::redstone::redstone_block::RedstoneBlock;
use crate::block::blocks::redstone::redstone_lamp::RedstoneLamp;
use crate::block::blocks::redstone::redstone_ore::RedstoneOreBlock;
use crate::block::blocks::redstone::redstone_torch::RedstoneTorchBlock;
use crate::block::blocks::redstone::redstone_wire::RedstoneWireBlock;
use crate::block::blocks::redstone::repeater::RepeaterBlock;
use crate::block::blocks::redstone::sculk_sensor::SculkSensorBlock;
use crate::block::blocks::redstone::target_block::TargetBlock;
use crate::block::blocks::redstone::tripwire::TripwireBlock;
use crate::block::blocks::redstone::tripwire_hook::TripwireHookBlock;
use crate::block::blocks::scaffolding::ScaffoldingBlock;
use crate::block::blocks::sculk::sculk_catalyst::SculkCatalystBlock;
use crate::block::blocks::sculk::sculk_shrieker::SculkShriekerBlock;
use crate::block::blocks::sculk::sculk_vein::MultifaceBlock;
use crate::block::blocks::shelf::ShelfBlock;
use crate::block::blocks::signs::SignBlock;
use crate::block::blocks::slabs::SlabBlock;
use crate::block::blocks::slime::SlimeBlock;
use crate::block::blocks::smithing_table::SmithingTableBlock;
use crate::block::blocks::sniffer_egg::SnifferEggBlock;
use crate::block::blocks::snow::LayeredSnowBlock;
use crate::block::blocks::soul_sand::SoulSandBlock;
use crate::block::blocks::spawner::SpawnerBlock;
use crate::block::blocks::sponge::{SpongeBlock, WetSpongeBlock};
use crate::block::blocks::spreading_snowy_block::{MyceliumBlock, PodzolBlock};
use crate::block::blocks::stairs::StairBlock;
use crate::block::blocks::straw_bed::StrawBedBlock;
use crate::block::blocks::structure_block::StructureBlock;
use crate::block::blocks::structure_void::StructureVoidBlock;
use crate::block::blocks::test_block::{TestBlock, TestInstanceBlock};
use crate::block::blocks::tinted_glass::TintedGlassBlock;
use crate::block::blocks::tnt::TNTBlock;
use crate::block::blocks::torches::TorchBlock;
use crate::block::blocks::trapdoor::TrapDoorBlock;
use crate::block::blocks::trial_spawner::TrialSpawnerBlock;
use crate::block::blocks::turtle_egg::TurtleEggBlock;
use crate::block::blocks::vault::VaultBlock;
use crate::block::blocks::vine::VineBlock;
use crate::block::blocks::walls::WallBlock;
use crate::block::blocks::wither_skull::WitherSkeletonSkullBlock;
use crate::block::fluid::lava::FlowingLava;
use crate::block::fluid::water::FlowingWater;
use crate::block::frozen_states;
use crate::block::{
    BlockBehaviour, BlockHitResult, BlockMetadata, BonemealArgs, BounceOnArgs, FluidMetadata,
    GetInsideCollisionShapeArgs, GetScreenHandlerFactoryArgs, OnEntityCollisionArgs,
    OnEntityStepArgs, OnLandedUponArgs, OnProjectileHitArgs, PathComputationType,
};
use crate::entity::EntityBase;
use crate::entity::player::Player;
use crate::server::Server;
use crate::world::World;
use pumpkin_data::BlockStateId;
use pumpkin_data::HorizontalFacingExt;
use pumpkin_data::block_properties::SnowLikeProperties;
use pumpkin_data::block_rotation::{Mirror, Rotation};
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::fluid::Fluid;
use pumpkin_data::item::Item;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_data::tag::{self, Taggable};
use pumpkin_data::{Block, BlockDirection, BlockId, BlockState};
use pumpkin_inventory::screen_handler::ScreenHandlerFactory;
use pumpkin_protocol::java::server::play::SUseItemOn;
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::position::BlockPos;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_world::world::{BlockAccessor, BlockFlags};
use rustc_hash::FxHashMap;
use std::sync::Arc;

use super::BlockIsReplacing;
use super::blocks::plant::crop::gourds::attached_stem::AttachedStemBlock;
use super::blocks::plant::crop::gourds::stem::StemBlock;
use super::fluid::FluidBehaviour;
use super::{
    AttackArgs, BrokenArgs, CanPlaceAtArgs, CanUpdateAtArgs, EmitsRedstonePowerArgs, ExplodeArgs,
    GetRedstonePowerArgs, GetStateForNeighborUpdateArgs, NormalUseArgs, OnNeighborUpdateArgs,
    OnPlaceArgs, OnStateReplacedArgs, OnSyncedBlockEventArgs, PlacedArgs, PlayerPlacedArgs,
    PrepareArgs, UseWithItemArgs,
};
use crate::block::blocks::blast_furnace::BlastFurnaceBlock;
use crate::block::blocks::chain::ChainBlock;
use crate::block::blocks::cobweb::CobwebBlock;
use crate::block::blocks::crafting_table::CraftingTableBlock;
use crate::block::blocks::dragon_egg::DragonEggBlock;
use crate::block::blocks::dried_ghast::DriedGhastBlock;
use crate::block::blocks::enchanting_table::EnchantingTableBlock;
use crate::block::blocks::end_rod::EndRodBlock;
use crate::block::blocks::ender_chest::EnderChestBlock;
use crate::block::blocks::frogspawn::FrogspawnBlock;
use crate::block::blocks::hopper::HopperBlock;
use crate::block::blocks::huge_mushroom::HugeMushroomBlock;
use crate::block::blocks::jukebox::JukeboxBlock;
use crate::block::blocks::ladder::LadderBlock;
use crate::block::blocks::lanterns::LanternBlock;
use crate::block::blocks::lectern::LecternBlock;
use crate::block::blocks::netherrack::NetherrackBlock;
use crate::block::blocks::plant::pale_hanging_moss::PaleHangingMossBlock;
use crate::block::blocks::potent_sulfur::PotentSulfurBlock;
use crate::block::blocks::respawn_anchor::RespawnAnchorBlock;
use crate::block::blocks::rooted_dirt::RootedDirtBlock;
use crate::block::blocks::shulker_box::ShulkerBoxBlock;
use crate::block::blocks::skull_block::SkullBlock;
use crate::block::blocks::smoker::SmokerBlock;
use crate::block::blocks::stonecutter::StonecutterBlock;
use crate::block::blocks::weathering_copper::{
    CopperGolemStatueBlock, WeatheringCopperBlock, WeatheringCopperChainBlock,
    WeatheringCopperDoorBlock, WeatheringCopperGrateBlock, WeatheringCopperSlabBlock,
    WeatheringCopperStairBlock, WeatheringCopperTrapDoorBlock,
};

#[must_use]
#[expect(clippy::too_many_lines)]
pub fn default_registry() -> Arc<BlockRegistry> {
    let mut manager = BlockRegistry::default();

    // Blocks
    manager.register(AnvilBlock);
    manager.register(BeaconBlock);
    manager.register(BedBlock);
    manager.register(StrawBedBlock);
    manager.register(SaplingBlock);
    manager.register(MangrovePropaguleBlock);
    manager.register(CactusBlock);
    manager.register(ChorusFlowerBlock);
    manager.register(ChorusPlantBlock);
    manager.register(CocoaBlock);
    manager.register(CarpetBlock);
    manager.register(CarvedPumpkinBlock);
    manager.register(WitherSkeletonSkullBlock);
    manager.register(CampfireBlock);
    manager.register(MossCarpetBlock);
    manager.register(PaleMossCarpetBlock);
    manager.register(ChestBlock);
    manager.register(TrappedChestBlock);
    manager.register(CopperChestBlock);
    manager.register(EnderChestBlock);
    manager.register(CraftingTableBlock);
    manager.register(EnchantingTableBlock);
    manager.register(DirtPathBlock);
    manager.register(DoorBlock);
    manager.register(FarmlandBlock);
    manager.register(FenceGateBlock);
    manager.register(FenceBlock);
    manager.register(FlowerPotBlock);
    manager.register(FurnaceBlock);
    manager.register(BrewingStandBlock);
    manager.register(BlastFurnaceBlock);
    manager.register(SmokerBlock);
    manager.register(GlassPaneBlock);
    manager.register(GlazedTerracottaBlock);
    manager.register(HayBlock);
    manager.register(HugeMushroomBlock);
    manager.register(GrindstoneBlock);
    manager.register(IceBlock);
    manager.register(FrostedIceBlock);
    manager.register(BrittleIceBlock);
    manager.register(IronBarsBlock);
    manager.register(InfestedBlock);
    manager.register(JukeboxBlock);
    manager.register(LogBlock);
    manager.register(LeavesBlock);
    manager.register(BambooBlock);
    manager.register(BambooSaplingBlock);
    manager.register(BannerBlock);
    manager.register(SignBlock);
    manager.register(SlabBlock);
    manager.register(SlimeBlock);
    manager.register(HoneyBlock);
    manager.register(MudBlock);
    manager.register(SoulSandBlock);
    manager.register(ScaffoldingBlock);
    manager.register(LightBlock);
    manager.register(StructureVoidBlock);
    manager.register(TintedGlassBlock);
    manager.register(StairBlock);
    manager.register(StonecutterBlock);
    manager.register(LoomBlock);
    manager.register(CartographyTableBlock);
    manager.register(SmithingTableBlock);
    manager.register(FletchingTableBlock);
    manager.register(StructureBlock);
    manager.register(TestBlock);
    manager.register(TestInstanceBlock);
    manager.register(ShortPlantBlock);
    manager.register(DryVegetationBlock);
    manager.register(LilyPadBlock);
    manager.register(SugarCaneBlock);
    manager.register(VineBlock);
    manager.register(TNTBlock);
    manager.register(TrialSpawnerBlock);
    manager.register(VaultBlock);
    manager.register(DecoratedPotBlock);
    manager.register(CreakingHeartBlock);
    manager.register(DriedGhastBlock);
    manager.register(FrogspawnBlock);
    manager.register(SnifferEggBlock);
    manager.register(TurtleEggBlock);
    manager.register(BrushableBlock);
    manager.register(BushBlock);
    manager.register(FlowerBlock);
    manager.register(EyeblossomBlock);
    manager.register(PotatoBlock);
    manager.register(BeetrootBlock);
    manager.register(TorchFlowerBlock);
    manager.register(PitcherCropBlock);
    manager.register(CaveVinesBlock);
    manager.register(AzaleaBlock);
    manager.register(HangingRootsBlock);
    manager.register(PaleHangingMossBlock);
    manager.register(CarrotBlock);
    manager.register(SweetBerryBushBlock);
    manager.register(SeaGrassBlock);
    manager.register(TallSeaGrassBlock);
    manager.register(KelpBlock);
    manager.register(NetherWartBlock);
    manager.register(WheatBlock);
    manager.register(TorchBlock);
    manager.register(TrapDoorBlock);
    manager.register(MushroomPlantBlock);
    manager.register(ShelfMushroomBlock);
    manager.register(FlowerbedBlock);
    manager.register(LeafLitterBlock);
    manager.register(WallBlock);
    manager.register(RootsBlock);
    manager.register(NetherPortalBlock);
    manager.register(TallPlantBlock);
    manager.register(NoteBlock);
    manager.register(PotentSulfurBlock);
    manager.register(PowderSnowBlock);
    manager.register(SpongeBlock);
    manager.register(PumpkinBlock);
    manager.register(WetSpongeBlock);

    // Weathering copper blocks
    manager.register(CopperGolemStatueBlock);
    manager.register(WeatheringCopperBlock);
    manager.register(WeatheringCopperChainBlock);
    manager.register(WeatheringCopperDoorBlock);
    manager.register(WeatheringCopperGrateBlock);
    manager.register(WeatheringCopperSlabBlock);
    manager.register(WeatheringCopperStairBlock);
    manager.register(WeatheringCopperTrapDoorBlock);
    manager.register(CommandBlock);
    manager.register(TestBlock);
    manager.register(JigsawBlock);
    manager.register(ComposterBlock);
    manager.register(CauldronBlock);
    manager.register(BeehiveBlock);
    manager.register(PressurePlateBlock);
    manager.register(WeightedPressurePlateBlock);
    manager.register(EndGatewayBlock);
    manager.register(EndPortalBlock);
    manager.register(SpawnerBlock);
    manager.register(EndPortalFrameBlock);
    manager.register(RespawnAnchorBlock);
    manager.register(CandleBlock);
    manager.register(SeaPickleBlock);
    manager.register(CakeBlock);
    manager.register(CandleCakeBlock);
    manager.register(SkullBlock);
    manager.register(ChiseledBookshelfBlock);
    manager.register(ShelfBlock);
    manager.register(LecternBlock);
    manager.register(DragonEggBlock);
    manager.register(StemBlock);
    manager.register(AttachedStemBlock);
    manager.register(ChainBlock);
    manager.register(LanternBlock);
    manager.register(EndRodBlock);
    manager.register(BarrierBlock);
    manager.register(MangroveRootsBlock);
    manager.register(LayeredSnowBlock);
    manager.register(CobwebBlock);
    manager.register(WitherRoseBlock);
    manager.register(FungusBlock);
    manager.register(NetherSproutsBlock);
    manager.register(SporeBlossomBlock);
    manager.register(ConduitBlock);
    manager.register(DripstoneBlock);
    manager.register(TwistingVinesBlock);
    manager.register(WeepingVinesBlock);
    manager.register(CactusFlowerBlock);
    manager.register(SmallDripleafBlock);
    manager.register(BigDripleafStemBlock);
    manager.register(BigDripleafBlock);
    manager.register(CoralFanBlock);
    manager.register(CoralPlantBlock);
    manager.register(CoralBlock);
    manager.register(AmethystBlock);
    manager.register(BuddingAmethystBlock);
    manager.register(SolidAmethystBlock);
    manager.register(GrassBlock);
    manager.register(BonemealableFeaturePlacerBlock);
    manager.register(MyceliumBlock);
    manager.register(PodzolBlock);
    manager.register(RootedDirtBlock);
    manager.register(NyliumBlock);
    manager.register(BubbleColumnBlock);
    manager.register(LiquidBlock);
    manager.register(NetherrackBlock);

    manager.register(FallingBlock);

    // Fire
    manager.register(SoulFireBlock);
    manager.register(FireBlock);
    manager.register(MagmaBlock);

    // Redstone
    manager.register(ButtonBlock);
    manager.register(BellBlock);
    manager.register(LeverBlock);
    manager.register(LightningRodBlock);
    manager.register(SculkSensorBlock);
    manager.register(MultifaceBlock);
    manager.register(SculkCatalystBlock);
    manager.register(SculkShriekerBlock);
    manager.register(ObserverBlock);
    manager.register(TripwireBlock);
    manager.register(TripwireHookBlock);

    // Piston
    manager.register(PistonBlock);
    manager.register(PistonExtensionBlock);
    manager.register(PistonHeadBlock);

    manager.register(RedstoneBlock);
    manager.register(RedstoneLamp);
    manager.register(RedstoneOreBlock);
    manager.register(CopperBulbBlock);
    manager.register(RedstoneTorchBlock);
    manager.register(RedstoneWireBlock);
    manager.register(RepeaterBlock);
    manager.register(ComparatorBlock);
    manager.register(CrafterBlock);
    manager.register(TargetBlock);
    manager.register(BarrelBlock);
    manager.register(HopperBlock);
    manager.register(ShulkerBoxBlock);
    manager.register(DropperBlock);
    manager.register(DispenserBlock);
    manager.register(LadderBlock);
    manager.register(DaylightDetectorBlock);

    // Rails
    manager.register(RailBlock);
    manager.register(ActivatorRailBlock);
    manager.register(DetectorRailBlock);
    manager.register(PoweredRailBlock);

    // Fluids
    manager.register_fluid(FlowingWater);
    manager.register_fluid(FlowingLava);
    manager.set_custom_behaviour(Arc::new(crate::block::custom::CustomBlockBehaviour));
    Arc::new(manager)
}

// ActionResult.java
#[derive(PartialEq, Eq)]
pub enum BlockActionResult {
    /// Action was successful | Same as SUCCESS in vanilla
    Success,
    /// Action was successful and we should swing the hand for the server | Same as `SUCCESS_SERVER` in vanilla
    SuccessServer,
    /// Block other actions from being executed | Same as CONSUME in vanilla
    Consume,
    /// Allow other actions from being executed, but indicate it failed | Same as FAIL in vanilla
    Fail,
    /// Allow other actions from being executed | Same as PASS in vanilla
    Pass,
    /// Use default action for the block: `normal_use` | Same as `PASS_TO_DEFAULT_BLOCK_ACTION` in vanilla
    PassToDefaultBlockAction,
}

/// Vanilla `InteractionResult.SwingSource`: who shows the arm swing of a successful use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwingSource {
    /// `CONSUME`: no swing.
    None,
    /// `SUCCESS`: the player's client swings by itself, the others hear of it from the server.
    Predicted,
    /// `SUCCESS_SERVER`: the player's client is told as well.
    ServerOnly,
}

impl BlockActionResult {
    /// Vanilla `InteractionResult.Success.swingSource`, nothing for a result without success.
    #[must_use]
    pub const fn swing_source(&self) -> SwingSource {
        match self {
            Self::Success => SwingSource::Predicted,
            Self::SuccessServer => SwingSource::ServerOnly,
            _ => SwingSource::None,
        }
    }

    #[must_use]
    pub const fn consumes_action(&self) -> bool {
        matches!(self, Self::Consume | Self::Success | Self::SuccessServer)
    }
}

/// Marks a block with no registered behaviour. Never handed out as a real index.
const NO_BEHAVIOUR: u16 = u16::MAX;

pub struct BlockRegistry {
    block_indices: [u16; pumpkin_data::BlockId::COUNT as usize],
    behaviours: Vec<Arc<dyn BlockBehaviour>>,
    fluids: FxHashMap<u16, Arc<dyn FluidBehaviour>>,
    /// Behaviour shared by every custom (plugin) block, see `block::custom`.
    custom: std::sync::OnceLock<Arc<dyn BlockBehaviour>>,
}

impl Default for BlockRegistry {
    fn default() -> Self {
        Self {
            block_indices: [NO_BEHAVIOUR; pumpkin_data::BlockId::COUNT as usize],
            behaviours: Vec::new(),
            fluids: FxHashMap::default(),
            custom: std::sync::OnceLock::new(),
        }
    }
}

#[derive(Debug)]
pub enum BlockPlacingError {
    InvalidGamemode,
    BlockOutOfWorld,
}

/// `fallback` instead of `state` when the placement logic picked nothing but the default state
/// (or the default state in water).
fn with_fallback_state(
    block: &Block,
    state: BlockStateId,
    fallback: Option<BlockStateId>,
) -> BlockStateId {
    let default = block.default_state.id;
    let is_default = state == default
        || (state.is_custom() && block.set_waterlogged(default, true) == Some(state));
    fallback
        .filter(|fallback| is_default && Block::from_state_id(*fallback).id == block.id)
        .unwrap_or(state)
}

/// [`can_replace_with_other_block`], asking a custom block's `can-be-replaced` callback first.
/// The water a placed block replaces; seagrass and bubble columns hold a source too.
fn replaced_water(block: &Block, state: &BlockState) -> Option<BlockIsReplacing> {
    if block == &Block::WATER {
        let props = pumpkin_data::block_properties::WaterLikeProperties::from_state_id(state.id);
        return Some(BlockIsReplacing::Water(props.level));
    }
    let (fluid, fluid_state) = pumpkin_data::fluid::Fluid::fluid_state_of(state.id);
    (fluid.matches_type(&pumpkin_data::fluid::Fluid::WATER) && fluid_state.is_source)
        .then_some(BlockIsReplacing::Water(0))
}

fn can_be_replaced_by_item(
    world: &World,
    block: &Block,
    state: &BlockState,
    position: &BlockPos,
    player: &Player,
    use_item_on: &SUseItemOn,
) -> bool {
    crate::block::custom::can_be_replaced(world, block, state.id, position, player, use_item_on)
        .unwrap_or_else(|| can_replace_with_other_block(block, state))
}

pub(crate) fn can_replace_with_other_block(block: &Block, state: &BlockState) -> bool {
    // Vanilla SnowLayerBlock.canBeReplaced: only a single layer gives way to another item.
    if block == &Block::SNOW {
        return SnowLikeProperties::from_state_id(state.id).layers == 1;
    }
    // Sculk veins allow replacement by another block despite their state flag.
    block == &Block::SCULK_VEIN || state.replaceable()
}

impl BlockRegistry {
    pub fn bone_meal(
        &self,
        block: &Block,
        world: &Arc<World>,
        position: &BlockPos,
        state_id: BlockStateId,
    ) -> bool {
        let Some(behaviour) = self.get_pumpkin_block(block.id) else {
            return false;
        };
        let args = BonemealArgs {
            world,
            block,
            position,
            state_id,
        };
        if !behaviour.is_valid_bonemeal_target(args) {
            return false;
        }
        if behaviour.is_bonemeal_success(args) {
            if let Some(server) = world.server.upgrade() {
                let mut event =
                    crate::plugin::api::events::block::block_fertilize::BlockFertilizeEvent::new(
                        *position,
                        world.clone(),
                        None,
                        vec![],
                    );
                server.plugin_manager.fire_blocking(&server, &mut event);
                if event.cancelled {
                    return false;
                }
            }
            behaviour.perform_bonemeal(args);
        }
        true
    }

    fn entity_blocks_block_placement(entity: &dyn EntityBase) -> bool {
        let base_entity = entity.get_entity();
        if base_entity.is_removed()
            || base_entity
                .no_physics
                .load(std::sync::atomic::Ordering::Relaxed)
            || entity.is_spectator()
        {
            return false;
        }

        if entity.get_living_entity().is_some() {
            return true;
        }

        let entity_type = base_entity.entity_type;
        let resource_name = entity_type.resource_name;
        entity_type == &pumpkin_data::entity::EntityType::END_CRYSTAL
            || entity_type == &pumpkin_data::entity::EntityType::FALLING_BLOCK
            || entity_type == &pumpkin_data::entity::EntityType::TNT
            || resource_name.ends_with("_minecart")
            || resource_name.ends_with("_boat")
            || resource_name.ends_with("_raft")
    }

    pub(crate) fn has_blocking_entity_in_box(world: &World, placed_box: &BoundingBox) -> bool {
        let players = world.players.load();
        if players.iter().any(|player| {
            Self::entity_blocks_block_placement(player.as_ref())
                && player
                    .get_entity()
                    .bounding_box
                    .load()
                    .intersects(placed_box)
        }) {
            return true;
        }

        world.entities.load().iter().any(|entity| {
            Self::entity_blocks_block_placement(entity.as_ref())
                && entity
                    .get_entity()
                    .bounding_box
                    .load()
                    .intersects(placed_box)
        })
    }

    /// Vanilla `ScaffoldingBlockItem.updatePlacementContext`: scaffolding used on scaffolding goes
    /// on top of the tower, or out from it in the clicked (sneaking) or faced direction. The
    /// outer `None` means the usual placement rules apply.
    fn scaffolding_target(
        world: &World,
        player: &Player,
        use_item_on: &SUseItemOn,
        location: BlockPos,
        face: BlockDirection,
    ) -> Option<Option<(BlockPos, BlockDirection, BlockIsReplacing)>> {
        const MAX_DISTANCE: i32 = 7;
        let relative = BlockPos(location.0 + face.to_offset());
        let (clicked, clicked_state) = world.get_block_and_state(&location);
        let start = if clicked == &Block::SCAFFOLDING {
            location
        } else if !can_be_replaced_by_item(
            world,
            clicked,
            clicked_state,
            &location,
            player,
            use_item_on,
        ) && world.get_block(&relative) == &Block::SCAFFOLDING
        {
            relative
        } else {
            return None;
        };
        let direction = if player.get_entity().is_sneaking() {
            if use_item_on.inside_block {
                face.opposite()
            } else {
                face
            }
        } else if face == BlockDirection::Up {
            player
                .get_entity()
                .get_horizontal_facing()
                .to_block_direction()
        } else {
            BlockDirection::Up
        };

        let mut pos = start.offset(direction.to_offset());
        let mut horizontal_distance = 0;
        while horizontal_distance < MAX_DISTANCE {
            if !world.is_in_build_limit(pos) {
                if pos.0.y > world.get_top_y() {
                    player.send_build_limit_message(true, world.get_top_y());
                }
                break;
            }
            let (block, state) = world.get_block_and_state(&pos);
            if block != &Block::SCAFFOLDING {
                return Some(
                    can_be_replaced_by_item(world, block, state, &pos, player, use_item_on).then(
                        || {
                            let replacing =
                                replaced_water(block, state).unwrap_or(BlockIsReplacing::Other);
                            (pos, direction.opposite(), replacing)
                        },
                    ),
                );
            }
            pos = pos.offset(direction.to_offset());
            if direction.is_horizontal() {
                horizontal_distance += 1;
            }
        }
        Some(None)
    }

    /// Mirrors vanilla `BlockPlaceContext`: where the placed block would go, or `None` when `canPlace()` is false.
    pub fn placement_target(
        &self,
        world: &World,
        player: &Player,
        placed_block: &Block,
        use_item_on: &SUseItemOn,
        location: BlockPos,
        face: BlockDirection,
    ) -> Option<(BlockPos, BlockDirection, BlockIsReplacing)> {
        if placed_block == &Block::SCAFFOLDING
            && let Some(target) =
                Self::scaffolding_target(world, player, use_item_on, location, face)
        {
            return target;
        }

        let clicked_block_pos = BlockPos(location.0);
        let (clicked_block, clicked_block_state) = world.get_block_and_state(&clicked_block_pos);

        let replace_clicked_block = if clicked_block == placed_block {
            self.can_update_at(
                world,
                clicked_block,
                clicked_block_state.id,
                &clicked_block_pos,
                face,
                use_item_on,
                player,
            )
            .then_some(BlockIsReplacing::Itself(clicked_block_state.id))
        } else if can_be_replaced_by_item(
            world,
            clicked_block,
            clicked_block_state,
            &clicked_block_pos,
            player,
            use_item_on,
        ) {
            Some(
                replaced_water(clicked_block, clicked_block_state)
                    .unwrap_or(BlockIsReplacing::Other),
            )
        } else {
            None
        };

        if let Some(replacing) = replace_clicked_block {
            return Some((clicked_block_pos, face.opposite(), replacing));
        }

        let block_pos = BlockPos(location.0 + face.to_offset());
        let (previous_block, previous_block_state) = world.get_block_and_state(&block_pos);

        let replace_previous_block = if previous_block == placed_block {
            self.can_update_at(
                world,
                previous_block,
                previous_block_state.id,
                &block_pos,
                face.opposite(),
                use_item_on,
                player,
            )
            .then_some(BlockIsReplacing::Itself(previous_block_state.id))
        } else {
            can_be_replaced_by_item(
                world,
                previous_block,
                previous_block_state,
                &block_pos,
                player,
                use_item_on,
            )
            .then(|| {
                replaced_water(previous_block, previous_block_state)
                    .unwrap_or(BlockIsReplacing::None)
            })
        };

        replace_previous_block.map(|replacing| (block_pos, face.opposite(), replacing))
    }

    pub fn place_block(
        &self,
        player: &Arc<Player>,
        placed_block: &'static Block,
        server: &Arc<Server>,
        use_item_on: &SUseItemOn,
        location: BlockPos,
        face: BlockDirection,
    ) -> Result<Option<(BlockPos, BlockStateId)>, BlockPlacingError> {
        self.place_block_with_state(
            player,
            placed_block,
            server,
            use_item_on,
            location,
            face,
            None,
        )
    }

    /// [`Self::place_block`] where `fallback_state` replaces the block's default state when the
    /// placement logic (vanilla `getStateForPlacement` or a custom block's `placement-state`)
    /// picks nothing else.
    #[expect(clippy::too_many_lines, clippy::too_many_arguments)]
    pub fn place_block_with_state(
        &self,
        player: &Arc<Player>,
        placed_block: &'static Block,
        server: &Arc<Server>,
        use_item_on: &SUseItemOn,
        location: BlockPos,
        face: BlockDirection,
        fallback_state: Option<BlockStateId>,
    ) -> Result<Option<(BlockPos, BlockStateId)>, BlockPlacingError> {
        let entity = &player.get_entity();
        let held_stack = pumpkin_util::Hand::from_packet_id(use_item_on.hand.0)
            .ok()
            .map(|hand| player.inventory().get_stack_in_hand(hand));
        let clicked_block_pos = BlockPos(location.0);
        let world = entity.world.load_full();
        let clicked_block = world.get_block(&clicked_block_pos);

        // Vanilla `GameMasterBlockItem.getPlacementState`: command, structure, jigsaw and test
        // blocks are only placed by players who `canUseGameMasterBlocks` (creative, op level 2).
        if [
            &Block::COMMAND_BLOCK,
            &Block::CHAIN_COMMAND_BLOCK,
            &Block::REPEATING_COMMAND_BLOCK,
            &Block::STRUCTURE_BLOCK,
            &Block::JIGSAW,
            &Block::TEST_BLOCK,
            &Block::TEST_INSTANCE_BLOCK,
        ]
        .contains(&placed_block)
            && !player.can_use_game_master_blocks()
        {
            return Ok(None);
        }

        match player.gamemode.load() {
            pumpkin_util::GameMode::Spectator => {
                return Err(BlockPlacingError::InvalidGamemode);
            }
            pumpkin_util::GameMode::Adventure => {
                let can_place = held_stack
                    .as_ref()
                    .and_then(|s| {
                        s.get_data_component::<pumpkin_data::data_component_impl::CanPlaceOnImpl>()
                    })
                    .is_some_and(|comp| {
                        comp.matches_block(world.get_block_state_id(&clicked_block_pos), &|| {
                            world.get_block_entity_nbt(&clicked_block_pos)
                        })
                    });
                if !can_place {
                    return Err(BlockPlacingError::InvalidGamemode);
                }
            }
            _ => {}
        }

        let Some((final_block_pos, final_face, replacing)) =
            self.placement_target(&world, player, placed_block, use_item_on, location, face)
        else {
            return Ok(None);
        };

        // Vanilla `handleUseItemOn`, `PlaceOnFluidBlockItem` and `ScaffoldingBlockItem` tell the
        // player which build limit stopped the block.
        if final_block_pos.0.y > world.get_top_y() {
            player.send_build_limit_message(true, world.get_top_y());
            return Err(BlockPlacingError::BlockOutOfWorld);
        }
        if final_block_pos.0.y < world.get_bottom_y() {
            player.send_build_limit_message(false, world.get_bottom_y());
            return Err(BlockPlacingError::BlockOutOfWorld);
        }

        if world.is_in_spawn_protection(player, &final_block_pos) {
            player.send_spawn_protection_message(&final_block_pos);
            return Ok(None);
        }

        // A custom block is asked about the state it would really get (vanilla
        // `BlockItem.getPlacementState`): what it hangs on may depend on it.
        let custom_state = placed_block.default_state.id.is_custom().then(|| {
            let state = self.on_place(
                server,
                &world,
                player,
                placed_block,
                &final_block_pos,
                final_face,
                replacing,
                use_item_on,
            );
            with_fallback_state(placed_block, state, fallback_state)
        });

        // Vanilla `ScaffoldingBlockItem.mustSurvive`: scaffolding put onto scaffolding may be out
        // of reach of the ground, and then falls.
        let extends_scaffolding = placed_block == &Block::SCAFFOLDING
            && Self::scaffolding_target(&world, player, use_item_on, location, face).is_some();
        if !extends_scaffolding
            && !self.can_place_at(
                Some(server),
                Some(&*world),
                &*world,
                Some(player),
                placed_block,
                custom_state.map_or(placed_block.default_state, BlockStateId::to_state),
                &final_block_pos,
                Some(final_face),
                Some(use_item_on),
            )
        {
            return Ok(None);
        }

        let mut new_state = custom_state.unwrap_or_else(|| {
            let state = self.on_place(
                server,
                &world,
                player,
                placed_block,
                &final_block_pos,
                final_face,
                replacing,
                use_item_on,
            );
            with_fallback_state(placed_block, state, fallback_state)
        });

        if let Some(ref stack) = held_stack
            && let Some(block_state_comp) =
                stack.get_data_component::<pumpkin_data::data_component_impl::BlockStateImpl>()
            && let Some(props) = placed_block.properties(new_state)
        {
            let mut prop_list = props.to_props();
            for (k, v) in block_state_comp.properties.iter() {
                for p in &mut prop_list {
                    if p.key().to_str() == k.as_ref() {
                        for state_entry in placed_block.states {
                            if let Some(sp) = placed_block.properties(state_entry.id)
                                && let Some(candidate) = sp
                                    .to_props()
                                    .into_iter()
                                    .find(|cp| cp.key() == p.key() && cp.value_str() == v.as_ref())
                            {
                                *p = candidate;
                                break;
                            }
                        }
                    }
                }
            }
            new_state = placed_block
                .from_properties(&prop_list)
                .to_state_id(placed_block);
        }

        // Mirror vanilla obstruction checks: only entities that block building should prevent
        // placement. (e.g. arrows/xp orbs/displays/markers should not)
        let state = BlockState::from_id(new_state);
        let mut buildable = true;
        for shape in state.get_block_collision_shapes_at(&final_block_pos) {
            let placed_box = shape.at_pos(final_block_pos);

            if Self::has_blocking_entity_in_box(world.as_ref(), &placed_box) {
                buildable = false;
                break;
            }
        }

        let mut can_build_event = crate::plugin::block::block_can_build::BlockCanBuildEvent {
            block_to_build: placed_block,
            buildable,
            player: player.clone(),
            block: clicked_block,
            cancelled: false,
        };
        server
            .plugin_manager
            .fire_blocking(server, &mut can_build_event);
        if can_build_event.cancelled || !can_build_event.buildable {
            return Ok(None);
        }

        // What is at the target before the place handlers run, to see whether one of them put a
        // block there itself.
        let state_before_event = world.get_block_state_id(&final_block_pos);
        let mut event = crate::plugin::block::block_place::BlockPlaceEvent::new(
            player.clone(),
            placed_block,
            clicked_block,
            final_block_pos,
            true,
        );
        server.plugin_manager.fire_blocking(server, &mut event);
        if event.cancelled {
            // CraftBukkit sends the placer the block that is really there after a cancelled
            // place, so a state a handler put there in the same tick (instead of the vanilla
            // one) shows at once rather than after the client's own prediction is undone.
            player.try_send_client_packet(
                &pumpkin_protocol::java::client::play::CBlockUpdate::new(
                    final_block_pos,
                    pumpkin_protocol::codec::var_int::VarInt(i32::from(
                        world.get_block_state_id(&final_block_pos).as_u16(),
                    )),
                ),
            );
            return Ok(None);
        }
        // Paper fires `BlockPlaceEvent` after the block is in the world, so a handler that sets
        // the placed block (`event.getBlock().setBlockData(..)`) keeps its state. Here the event
        // fires first; a state a handler wrote at the target in the meantime wins over the
        // vanilla one, in the same tick, instead of being overwritten by it.
        let state_after_event = world.get_block_state_id(&final_block_pos);
        if state_after_event != state_before_event {
            return Ok(Some((final_block_pos, state_after_event)));
        }

        // Bukkit `BlockMultiPlaceEvent` (a `BlockPlaceEvent` there): beds, doors, tall plants.
        if let Some(behaviour) = self.get_pumpkin_block(placed_block.id) {
            let extra = behaviour.multi_place_extra(
                world.as_ref(),
                placed_block,
                new_state,
                &final_block_pos,
            );
            if !extra.is_empty() {
                let mut placed_blocks = vec![(final_block_pos, new_state)];
                placed_blocks.extend(extra);
                let mut multi =
                    crate::plugin::api::events::block::block_multi_place::BlockMultiPlaceEvent::new(
                        player.clone(),
                        world.clone(),
                        placed_blocks,
                    );
                server.plugin_manager.fire_blocking(server, &mut multi);
                if multi.cancelled {
                    return Ok(None);
                }
            }
        }

        let _replaced_id =
            world.set_block_state(&final_block_pos, new_state, BlockFlags::NOTIFY_ALL);
        // Vanilla BlockItem.place: playSound(player, ...) so the placer (who predicted it) does not hear it twice.
        if !crate::block::custom::play_custom_block_sound(
            &world,
            new_state,
            &final_block_pos,
            crate::block::custom::SoundKind::Place,
        ) {
            let sound_type = BlockState::from_id(new_state).get_sound_type();
            if let Some(place_sound) = sound_type.place_sound {
                world.play_sound_raw_expect(
                    player,
                    place_sound as u16,
                    pumpkin_data::sound::SoundCategory::Blocks,
                    &final_block_pos.to_centered_f64(),
                    f32::midpoint(sound_type.volume, 1.0),
                    sound_type.pitch * 0.8,
                );
            }
        }

        world.play_bedrock_level_sound(
            "place",
            &final_block_pos.to_centered_f64(),
            pumpkin_data::block_remap::bedrock_runtime_id(new_state) as i32,
        );

        if let Some(ref stack) = held_stack
            && placed_block.default_state.has_block_entity()
        {
            if let Some(block_entity_data) =
                stack.get_data_component::<pumpkin_data::data_component_impl::BlockEntityDataImpl>()
                && let Some(existing_be) = world.get_block_entity(&final_block_pos)
            {
                let expected_id = existing_be
                    .resource_location()
                    .strip_prefix("minecraft:")
                    .unwrap_or(existing_be.resource_location());
                let id_matches = block_entity_data
                    .nbt
                    .get_string("id")
                    .is_none_or(|id| id.strip_prefix("minecraft:").unwrap_or(id) == expected_id);
                // Vanilla `BlockEntityTypes.OP_ONLY_CUSTOM_DATA`: only operators in creative may
                // give these their data.
                let op_only = matches!(
                    expected_id,
                    "command_block"
                        | "lectern"
                        | "sign"
                        | "hanging_sign"
                        | "mob_spawner"
                        | "trial_spawner"
                );
                if id_matches && (!op_only || player.can_use_game_master_blocks()) {
                    let mut nbt = pumpkin_nbt::compound::NbtCompound::new();
                    existing_be.write_internal(&mut nbt);
                    for (k, v) in &block_entity_data.nbt.child_tags {
                        if !matches!(k.as_ref(), "x" | "y" | "z" | "id") {
                            nbt.child_tags.insert(k.clone(), v.clone());
                        }
                    }
                    if let Some(reloaded) = crate::block::entities::block_entity_from_nbt(&nbt) {
                        world.add_block_entity(reloaded);
                    }
                }
            }
            if let Some(block_entity) = world.get_block_entity(&final_block_pos) {
                world.apply_item_components(block_entity.as_ref(), stack);
            }
        }

        // Vanilla `BlockItem.place` sends this event last; the state is the placed one.
        self.player_placed(
            &world,
            placed_block,
            new_state,
            &final_block_pos,
            face,
            player,
            held_stack.as_ref(),
        );

        player.trigger_advancement(
            crate::entity::player::advancement::trigger::AdvancementTrigger::PlacedBlock {
                block_id: placed_block.registry_name(),
            },
        );
        world.emit_game_event_on_block(
            Some(player.as_ref()),
            pumpkin_data::game_event::GameEvent::BlockPlace,
            final_block_pos.to_centered_f64(),
            pumpkin_data::BlockState::from_id(new_state),
        );

        Ok(Some((final_block_pos, new_state)))
    }
    /// Vanilla `BlockItem.useOn` for a block chosen by the caller (a plugin placing a custom
    /// block from its item): the block of `state` is placed against `face` of `location` as
    /// a click with `hand` at `cursor` (relative to the block) would place it, running the
    /// game mode, spawn protection, `can-place`/`placement-state`, entity and build checks,
    /// `BlockCanBuildEvent`/`BlockPlaceEvent`, the place sound and the placed callbacks. On
    /// success the placer gets the block, the item in `hand` is used up (not in creative) and
    /// the `used` statistic counts it. `Ok(false)` when something refused the placement.
    #[allow(clippy::too_many_arguments)]
    pub fn place_block_as(
        &self,
        player: &Arc<Player>,
        server: &Arc<Server>,
        hand: pumpkin_util::Hand,
        location: BlockPos,
        face: BlockDirection,
        cursor: pumpkin_util::math::vector3::Vector3<f32>,
        state: BlockStateId,
    ) -> Result<bool, BlockPlacingError> {
        use pumpkin_protocol::codec::var_int::VarInt;
        let block = Block::from_state_id(state);
        let hand_id = match hand {
            pumpkin_util::Hand::Right => 0,
            pumpkin_util::Hand::Left => 1,
        };
        let use_item_on = SUseItemOn {
            hand: VarInt(hand_id),
            position: location,
            face: VarInt(face as i32),
            cursor_pos: cursor,
            inside_block: false,
            is_against_world_border: false,
            sequence: VarInt(0),
        };
        let before = player.inventory().get_stack_in_hand(hand);
        let Some((placed_pos, placed_state)) = self.place_block_with_state(
            player,
            block,
            server,
            &use_item_on,
            location,
            face,
            Some(state),
        )?
        else {
            return Ok(false);
        };
        player.try_send_client_packet(&pumpkin_protocol::java::client::play::CBlockUpdate::new(
            placed_pos,
            VarInt(i32::from(placed_state.as_u16())),
        ));
        if !before.is_empty() {
            player.increment_stat(
                crate::entity::player::statistics::StatisticCategory::Used,
                i32::from(before.item.id),
                1,
            );
            if player.gamemode.load() != pumpkin_util::GameMode::Creative {
                let mut after = before;
                after.decrement(1);
                let inventory = player.inventory();
                let slot = match hand {
                    pumpkin_util::Hand::Right => inventory.get_selected_slot() as usize,
                    pumpkin_util::Hand::Left => {
                        pumpkin_inventory::player::player_inventory::PlayerInventory::OFF_HAND_SLOT
                    }
                };
                inventory.set_stack_in_hand(hand, after.clone());
                player.sync_hand_slot(slot, after);
            }
        }
        Ok(true)
    }

    #[allow(clippy::expect_used)]
    /// Sets the behaviour every custom block uses (once; later calls are ignored).
    pub fn set_custom_behaviour(&self, behaviour: Arc<dyn BlockBehaviour>) {
        let _ = self.custom.set(behaviour);
    }

    #[expect(
        clippy::expect_used,
        reason = "a full index table is a programming error at startup"
    )]
    pub fn register<T: BlockBehaviour + BlockMetadata + 'static>(&mut self, block: T) {
        let ids = T::ids();
        let idx = u16::try_from(self.behaviours.len())
            .ok()
            .filter(|idx| *idx != NO_BEHAVIOUR)
            .expect("Too many block behaviours for the index table");
        self.behaviours.push(Arc::new(block));
        for i in ids {
            self.block_indices[i.as_u16() as usize] = idx;
        }
    }

    pub fn register_fluid<T: FluidBehaviour + FluidMetadata + 'static>(&mut self, fluid: T) {
        let ids = T::ids();
        let val = Arc::new(fluid);
        self.fluids.reserve(ids.len());
        for i in ids {
            self.fluids.insert(i, val.clone());
        }
    }

    pub fn on_synced_block_event(
        &self,
        block: &Block,
        world: &Arc<World>,
        position: &BlockPos,
        r#type: u8,
        data: u8,
    ) -> bool {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.on_synced_block_event(OnSyncedBlockEventArgs {
                world,
                block,
                position,
                r#type,
                data,
            });
        }
        false
    }

    pub fn on_entity_collision(
        &self,
        block: &Block,
        world: &Arc<World>,
        entity: &dyn EntityBase,
        position: &BlockPos,
        state: &BlockState,
        server: &Server,
    ) {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.on_entity_collision(OnEntityCollisionArgs {
                server,
                world,
                block,
                state,
                position,
                entity,
            });
        }
    }

    pub fn on_entity_step(
        &self,
        block: &Block,
        world: &Arc<World>,
        entity: &dyn EntityBase,
        position: &BlockPos,
        state: &BlockState,
        below_supporting_block: bool,
    ) {
        if let Some(pumpkin_block) = self.get_pumpkin_block(block.id) {
            pumpkin_block.on_entity_step(OnEntityStepArgs {
                world,
                block,
                state,
                position,
                entity,
                below_supporting_block,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn on_projectile_hit(
        &self,
        block: &Block,
        world: &Arc<World>,
        projectile: &dyn EntityBase,
        position: &BlockPos,
        state: &BlockState,
        hit_pos: &Vector3<f64>,
        face: &BlockDirection,
        server: &Server,
    ) {
        if let Some(pumpkin_block) = self.get_pumpkin_block(block.id) {
            pumpkin_block.on_projectile_hit(OnProjectileHitArgs {
                server,
                world,
                block,
                state,
                position,
                projectile,
                hit_pos,
                face,
            });
        }
    }

    pub fn on_entity_collision_fluid(&self, fluid: &'static Fluid, entity: &dyn EntityBase) {
        let pumpkin_fluid = self.get_pumpkin_fluid(fluid.id);
        if let Some(pumpkin_fluid) = pumpkin_fluid {
            pumpkin_fluid.on_entity_collision(entity);
        }
    }

    pub fn on_use(
        &self,
        block: &Block,
        player: &Arc<Player>,
        position: &BlockPos,
        hit: &BlockHitResult<'_>,
        server: &Server,
        world: &Arc<World>,
    ) -> BlockActionResult {
        if frozen_states::is_frozen_at(world, position) {
            return BlockActionResult::Pass;
        }
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.normal_use(NormalUseArgs {
                server,
                world,
                block,
                position,
                player,
                hit,
            });
        }
        BlockActionResult::Pass
    }

    pub fn get_screen_handler_factory(
        &self,
        block: &Block,
        player: &Arc<Player>,
        position: &BlockPos,
        server: &Server,
        world: &Arc<World>,
    ) -> Option<Box<dyn ScreenHandlerFactory>> {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.get_screen_handler_factory(GetScreenHandlerFactoryArgs {
                server,
                world,
                block,
                position,
                player,
            });
        }
        None
    }

    pub fn explode(
        &self,
        block: &Block,
        world: &Arc<World>,
        position: &BlockPos,
        explosion: &crate::world::Explosion<'_>,
    ) {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            let indirect = explosion.indirect_source();
            pumpkin_block.explode(ExplodeArgs {
                world,
                block,
                position,
                attacker: indirect.get(),
            });
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub fn use_with_item(
        &self,
        block: &Block,
        player: &Arc<Player>,
        position: &BlockPos,
        hit: &BlockHitResult<'_>,
        item_stack: &mut ItemStack,
        equipment_slot: &EquipmentSlot,
        server: &Server,
        world: &Arc<World>,
    ) -> BlockActionResult {
        if frozen_states::is_frozen_at(world, position) {
            return BlockActionResult::PassToDefaultBlockAction;
        }
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.use_with_item(UseWithItemArgs {
                server,
                world,
                block,
                position,
                player,
                hit,
                item_stack,
                equipment_slot,
            });
        }
        BlockActionResult::Pass
    }

    pub fn use_with_item_fluid(
        &self,
        fluid: &'static Fluid,
        player: &Arc<Player>,
        position: BlockPos,
        item: &Item,
        server: &Server,
        world: &Arc<World>,
    ) -> BlockActionResult {
        let pumpkin_fluid = self.get_pumpkin_fluid(fluid.id);
        if let Some(pumpkin_fluid) = pumpkin_fluid {
            return pumpkin_fluid.use_with_item(fluid, player, position, item, server, world);
        }
        BlockActionResult::Pass
    }

    #[expect(clippy::too_many_arguments)]
    pub fn can_place_at(
        &self,
        server: Option<&Server>,
        world: Option<&World>,
        block_accessor: &dyn BlockAccessor,
        player: Option<&Player>,
        block: &Block,
        state: &BlockState,
        position: &BlockPos,
        direction: Option<BlockDirection>,
        use_item_on: Option<&SUseItemOn>,
    ) -> bool {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.can_place_at(CanPlaceAtArgs {
                server,
                world,
                block_accessor,
                block,
                state,
                position,
                direction,
                player,
                use_item_on,
            });
        }
        true
    }

    #[expect(clippy::too_many_arguments)]
    pub fn can_update_at(
        &self,
        world: &World,
        block: &Block,
        state_id: BlockStateId,
        position: &BlockPos,
        direction: BlockDirection,
        use_item_on: &SUseItemOn,
        player: &Player,
    ) -> bool {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.can_update_at(CanUpdateAtArgs {
                world,
                block,
                state_id,
                position,
                direction,
                player,
                use_item_on,
            });
        }
        false
    }

    #[expect(clippy::too_many_arguments)]
    pub fn on_place(
        &self,
        server: &Server,
        world: &World,
        player: &Player,
        block: &Block,
        position: &BlockPos,
        direction: BlockDirection,
        replacing: BlockIsReplacing,
        use_item_on: &SUseItemOn,
    ) -> BlockStateId {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.on_place(OnPlaceArgs {
                server,
                world,
                block,
                position,
                direction,
                player,
                replacing,
                use_item_on,
            });
        }
        block.default_state.id
    }

    #[expect(clippy::too_many_arguments)]
    pub fn player_placed(
        &self,
        world: &Arc<World>,
        block: &Block,
        state_id: BlockStateId,
        position: &BlockPos,
        direction: BlockDirection,
        player: &Player,
        item_stack: Option<&ItemStack>,
    ) {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.player_placed(PlayerPlacedArgs {
                world,
                block,
                state_id,
                position,
                direction,
                player,
                item_stack,
            });
        }
    }

    /// Whether the block's `placed` runs on every state change (vanilla `onPlace` without an
    /// `oldState.is(this)` check).
    #[must_use]
    pub fn on_place_on_state_change(&self, block: &Block) -> bool {
        self.get_pumpkin_block(block.id)
            .is_some_and(|pumpkin_block| pumpkin_block.on_place_on_state_change())
    }

    pub fn on_placed(
        &self,
        world: &Arc<World>,
        block: &Block,
        state_id: BlockStateId,
        position: &BlockPos,
        old_state_id: BlockStateId,
        notify: bool,
    ) {
        let state = world.get_block_state(position);
        if state.has_block_entity()
            && world.get_block_entity(position).is_none()
            && let Some(entity) =
                crate::block::entities::create_block_entity_for_state(state.id, *position)
        {
            world.add_block_entity(entity);
        }

        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.placed(PlacedArgs {
                world,
                block,
                state_id,
                old_state_id,
                position,
                notify,
            });
        }
    }

    pub fn on_placed_fluid(
        &self,
        world: &Arc<World>,
        fluid: &'static Fluid,
        state_id: BlockStateId,
        position: &BlockPos,
        old_state_id: BlockStateId,
        notify: bool,
    ) {
        let pumpkin_fluid = self.get_pumpkin_fluid(fluid.id);
        if let Some(pumpkin_fluid) = pumpkin_fluid {
            pumpkin_fluid.placed(world, fluid, state_id, position, old_state_id, notify);
        }
    }

    pub fn on_landed_upon(
        &self,
        block: &Block,
        world: &Arc<World>,
        fall_distance: f32,
        entity: &dyn EntityBase,
    ) {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.on_landed_upon(OnLandedUponArgs {
                world,
                block,
                fall_distance,
                entity,
            });
        } else {
            let reduced_fall_distance = fall_distance * (1.0 - block.fall_distance_reduction);
            crate::entity::cause_fall_damage(
                entity,
                reduced_fall_distance,
                1.0,
                pumpkin_data::damage::DamageType::FALL,
            );
        }
    }

    pub fn bounce_on(
        &self,
        world: &Arc<World>,
        block: &Block,
        position: &BlockPos,
        entity: &dyn EntityBase,
        fall_distance: f64,
    ) {
        if let Some(pumpkin_block) = self.get_pumpkin_block(block.id) {
            pumpkin_block.bounce_on(BounceOnArgs {
                world,
                block,
                position,
                entity,
                fall_distance,
            });
        }
    }

    pub fn attack(
        &self,
        world: &Arc<World>,
        block: &Block,
        state: &BlockState,
        position: &BlockPos,
        player: &Arc<Player>,
    ) {
        if frozen_states::is_frozen(state.id) {
            return;
        }
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.attack(AttackArgs {
                world,
                block,
                state,
                position,
                player,
            });
        }
    }

    pub fn broken(
        &self,
        world: &Arc<World>,
        block: &Block,
        player: &Arc<Player>,
        position: &BlockPos,
        server: &Server,
        state: &BlockState,
    ) {
        // Vanilla `Block.playerWillDestroy`
        if block.has_tag(&pumpkin_data::tag::Block::MINECRAFT_GUARDED_BY_PIGLINS) {
            crate::entity::mob::piglin_ai::anger_nearby_piglins(world, player, false);
        }
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.broken(BrokenArgs {
                block,
                player,
                position,
                server,
                world,
                state,
            });
        }
    }

    pub fn on_state_replaced(
        &self,
        world: &Arc<World>,
        block: &Block,
        position: &BlockPos,
        old_state_id: BlockStateId,
        moved: bool,
        flags: BlockFlags,
    ) {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.on_state_replaced(OnStateReplacedArgs {
                world,
                block,
                old_state_id,
                position,
                moved,
                flags,
            });
        }
    }

    /// Updates state of all neighbors of the block
    pub fn post_process_state(
        &self,
        world: &Arc<World>,
        position: &BlockPos,
        block: &Block,
        flags: BlockFlags,
    ) {
        let state_id = world.get_block_state_id(position);
        for direction in BlockDirection::all() {
            let neighbor_pos = position.offset(direction.to_offset());
            let neighbor_state_id = world.get_block_state_id(&neighbor_pos);
            let pumpkin_block = self.get_pumpkin_block(block.id);
            if let Some(pumpkin_block) = pumpkin_block {
                let new_state =
                    pumpkin_block.get_state_for_neighbor_update(GetStateForNeighborUpdateArgs {
                        world,
                        block,
                        state_id,
                        position,
                        direction: direction.opposite(),
                        neighbor_position: &neighbor_pos,
                        neighbor_state_id,
                    });
                world.set_block_state(&neighbor_pos, new_state, flags);
            }
        }
    }

    pub fn prepare(
        &self,
        world: &Arc<World>,
        position: &BlockPos,
        block: &Block,
        state_id: BlockStateId,
        flags: BlockFlags,
    ) {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.prepare(PrepareArgs {
                world,
                block,
                state_id,
                position,
                flags,
            });
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub fn get_state_for_neighbor_update(
        &self,
        world: &World,
        block: &Block,
        state_id: BlockStateId,
        position: &BlockPos,
        direction: BlockDirection,
        neighbor_location: &BlockPos,
        neighbor_state_id: BlockStateId,
    ) -> BlockStateId {
        if frozen_states::is_frozen(state_id) {
            return state_id;
        }
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.get_state_for_neighbor_update(GetStateForNeighborUpdateArgs {
                world,
                block,
                state_id,
                position,
                direction,
                neighbor_position: neighbor_location,
                neighbor_state_id,
            });
        }
        state_id
    }

    pub fn update_neighbors(&self, world: &Arc<World>, position: &BlockPos, flags: BlockFlags) {
        for direction in BlockDirection::abstract_block_update_order() {
            let pos = position.offset(direction.to_offset());

            world.replace_with_state_for_neighbor_update(&pos, direction.opposite(), flags);
        }
    }

    pub fn on_neighbor_update(
        &self,
        world: &Arc<World>,
        block: &Block,
        position: &BlockPos,
        source_block: &Block,
        notify: bool,
    ) {
        if frozen_states::is_frozen_at(world, position) {
            return;
        }
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            pumpkin_block.on_neighbor_update(OnNeighborUpdateArgs {
                world,
                block,
                position,
                source_block,
                notify,
            });
        }
    }

    #[inline]
    #[must_use]
    pub fn get_pumpkin_block(&self, block: BlockId) -> Option<&Arc<dyn BlockBehaviour>> {
        let Some(&idx) = self.block_indices.get(block.as_u16() as usize) else {
            return self.custom.get();
        };
        if idx == NO_BEHAVIOUR {
            None
        } else {
            self.behaviours.get(idx as usize)
        }
    }

    #[must_use]
    pub fn get_pumpkin_fluid(&self, fluid_id: u16) -> Option<&Arc<dyn FluidBehaviour>> {
        self.fluids.get(&fluid_id)
    }

    #[must_use]
    pub fn emits_redstone_power(
        &self,
        block: &Block,
        state: &BlockState,
        direction: BlockDirection,
    ) -> bool {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.emits_redstone_power(EmitsRedstonePowerArgs {
                block,
                state,
                direction,
            });
        }
        false
    }

    pub fn get_weak_redstone_power(
        &self,
        block: &Block,
        world: &World,
        position: &BlockPos,
        state: &BlockState,
        direction: BlockDirection,
    ) -> u8 {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.get_weak_redstone_power(GetRedstonePowerArgs {
                world,
                block,
                state,
                position,
                direction,
            });
        }
        0
    }

    pub fn get_strong_redstone_power(
        &self,
        block: &Block,
        world: &World,
        position: &BlockPos,
        state: &BlockState,
        direction: BlockDirection,
    ) -> u8 {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.get_strong_redstone_power(GetRedstonePowerArgs {
                world,
                block,
                state,
                position,
                direction,
            });
        }
        0
    }

    pub fn get_inside_collision_shape(
        &self,
        block: &Block,
        world: &World,
        state: &BlockState,
        position: &BlockPos,
    ) -> BoundingBox {
        let pumpkin_block = self.get_pumpkin_block(block.id);
        if let Some(pumpkin_block) = pumpkin_block {
            return pumpkin_block.get_inside_collision_shape(GetInsideCollisionShapeArgs {
                world,
                block,
                state,
                position,
            });
        }
        BoundingBox::full_block()
    }

    #[must_use]
    pub fn mirror(
        &self,
        block: &Block,
        state_id: BlockStateId,
        mirror: Mirror,
    ) -> &'static BlockState {
        self.get_pumpkin_block(block.id).map_or_else(
            || block.mirror(state_id, mirror),
            |pumpkin_block| pumpkin_block.mirror(block, state_id, mirror),
        )
    }

    #[must_use]
    pub fn rotate(
        &self,
        block: &Block,
        state_id: BlockStateId,
        rotation: Rotation,
    ) -> &'static BlockState {
        self.get_pumpkin_block(block.id).map_or_else(
            || block.rotate(state_id, rotation),
            |pumpkin_block| pumpkin_block.rotate(block, state_id, rotation),
        )
    }

    #[must_use]
    pub fn is_pathfindable(
        &self,
        block: &Block,
        state: &BlockState,
        computation_type: PathComputationType,
    ) -> bool {
        self.get_pumpkin_block(block.id).map_or_else(
            || match computation_type {
                PathComputationType::Water => pumpkin_data::fluid::Fluid::of_block_state(state.id)
                    .has_tag(&tag::Fluid::MINECRAFT_WATER),
                PathComputationType::Land | PathComputationType::Air => !state.is_full_cube(),
            },
            |pumpkin_block| pumpkin_block.is_pathfindable(state, computation_type),
        )
    }
}

#[cfg(test)]
mod replacement_tests {
    use super::can_replace_with_other_block;
    use pumpkin_data::{
        Block, BlockState,
        block_properties::{GlowLichenLikeProperties, SnowLikeProperties},
    };

    #[test]
    fn sculk_vein_can_be_replaced_when_dry_or_waterlogged() {
        let block = &Block::SCULK_VEIN;
        for waterlogged in [false, true] {
            let mut properties = GlowLichenLikeProperties::default(block);
            properties.down = true;
            properties.waterlogged = waterlogged;
            let state = BlockState::from_id(properties.to_state_id(block));
            assert!(!state.replaceable());
            assert!(can_replace_with_other_block(block, state));
        }
    }

    #[test]
    fn only_single_layer_snow_can_be_replaced() {
        let block = &Block::SNOW;
        for (layers, expected) in [(1, true), (2, false), (8, false)] {
            let mut properties = SnowLikeProperties::default(block);
            properties.layers = layers;
            let state = BlockState::from_id(properties.to_state_id(block));
            assert!(state.replaceable());
            assert_eq!(can_replace_with_other_block(block, state), expected);
        }
    }

    #[test]
    fn other_blocks_keep_their_replacement_flags() {
        for (block, expected) in [
            (&Block::AIR, true),
            (&Block::WATER, true),
            (&Block::SHORT_GRASS, true),
            (&Block::GLOW_LICHEN, true),
            (&Block::RESIN_CLUMP, true),
            (&Block::STONE, false),
            (&Block::OAK_SLAB, false),
        ] {
            assert_eq!(
                can_replace_with_other_block(block, block.default_state),
                expected
            );
        }
    }
}

#[cfg(test)]
mod behaviour_tests {
    use std::sync::Arc;

    use pumpkin_data::BlockId;

    use super::default_registry;

    /// A later `register` overwrites an earlier one: the suspicious blocks once fell like gravel
    /// and landed, where vanilla's `BrushableBlock` breaks them on landing.
    #[test]
    fn suspicious_blocks_are_brushable_not_plain_falling() {
        let registry = default_registry();
        let behaviour = |id| registry.get_pumpkin_block(id).expect("registered");
        let brushable = behaviour(BlockId::SUSPICIOUS_GRAVEL);
        assert!(Arc::ptr_eq(brushable, behaviour(BlockId::SUSPICIOUS_SAND)));
        assert!(!Arc::ptr_eq(brushable, behaviour(BlockId::GRAVEL)));
    }
}
