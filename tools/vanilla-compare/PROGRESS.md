# 바닐라 대조 진행 현황 (vanilla-compare)

생성: 2026-12-24, `node tools/vanilla-compare/compare.mjs scan <srcs> --top 100000 --none` 결과 (26.4 디컴파일 소스, 4422개 .java 파일).
다시 만들려면 같은 명령을 돌리면 됩니다. 2026-12-17부터는 영역 단위로 메서드마다 직접 대조하고, 끝난 클래스를 `done`으로 기록합니다 (도구는 순서만 정함).
checked.txt의 해시는 Vineflower 1.12.0으로 디컴파일한 소스 기준입니다 (다른 디컴파일러로는 해시가 달라 전부 다시 목록에 뜹니다).
도구 기준: 숫자/사운드/파티클/메서드 이름이 Rust 쪽에 없으면 차이 후보로 잡습니다. 클라이언트 전용 코드도 잡히고, 숫자가 맞는데 로직이 틀린 경우는 못 잡습니다.

## 요약

| 구분 | 개수 | 뜻 |
|---|---|---|
| 대조 완료 (checked.txt) | 824 | 메서드 단위로 바닐라와 비교하고 고친 클래스. 바닐라가 바뀌면 다시 목록에 뜸 |
| 차이 후보 있음 (안 함) | 71 | Rust 대응 파일은 있는데 도구가 빠진 값/메서드를 찾은 클래스 |
| Rust 대응 없음 | 2047 | 이름으로 대응 파일을 못 찾음. 미구현이거나, 이름이 달라서 못 찾았거나, 클라이언트/데이터/코덱 클래스 |
| 나머지 | 1480 | 도구 기준 차이 없음, 또는 interface/enum/record라 스캔 대상 아님 |

참고: checked.txt는 2026-12-16부터 기록. 그 전의 대조 작업(26.4 포트에서 바뀐 서버 클래스 전부, 2026-12-13/14 "every vanilla difference" 패스, 몹/블록별 포트 등)은 FORK_TODO.md "Done"과 FORK_DONE.md에 있고 여기 "완료" 수에는 안 들어갑니다. 그래서 "차이 후보 있음"에 있어도 예전에 이미 본 클래스일 수 있습니다.

## 대조 완료 (824)

AABB, AbsorptionMobEffect, AbstractArrow, AbstractBannerBlock, AbstractBedBlock, AbstractBoat, AbstractCandleBlock, AbstractCauldronBlock, AbstractChestBoat, AbstractChestedHorse, AbstractContainerMenu, AbstractCubeMob, AbstractDragonPhaseInstance, AbstractDragonSittingPhase, AbstractFish, AbstractFurnaceBlock, AbstractFurnaceBlockEntity, AbstractHorse, AbstractHurtingProjectile, AbstractIllager, AbstractMinecart, AbstractMinecartContainer, AbstractMountInventoryMenu, AbstractNautilus, AbstractPiglin, AbstractSkeleton, AbstractThrownPotion, AbstractVillager, AbstractWindCharge, Advancement, AdvancementProgress, AdvancementRewards, AgeableMob, AgeableWaterCreature, Allay, AmphibiousPathNavigation, AngerManagement, Animal, AnimalPanic, AreaEffectCloud, Armadillo, ArmadilloAi, ArmorStand, Arrow, AssignProfessionFromJobSite, Attribute, AttributeInstance, AttributeMap, AttributeSupplier, Axolotl, BadOmenMobEffect, BambooSaplingBlock, BambooStalkBlock, BanListEntry, BannerBlock, BannerBlockEntity, BarrelBlockEntity, BarrierBlock, BaseCommandBlock, BaseContainerBlockEntity, BaseCoralFanBlock, BaseCoralPlantTypeBlock, BaseCoralWallFanBlock, BaseEntityBlock, BaseFireBlock, BasePressurePlateBlock, BaseRailBlock, BaseSpawner, Bat, BeaconBlockEntity, BeaconMenu, BedBlock, Bee, BeehiveBlock, BeehiveBlockEntity, Behavior, BehaviorUtils, BellBlock, BellBlockEntity, BigDripleafBlock, BigDripleafStemBlock, Biome, BiomeManager, BlastFurnaceBlock, Blaze, Block, BlockAttachedEntity, BlockBehaviour, BlockCollisions, BlockDataAccessor, BlockEntity, BlockEntityType, BlockInput, BlockItem, BlockPredicate, BlockSetType, BlockTransformer, BlockUtil, Boat, BoatItem, BodyRotationControl, Bogged, BoneMealItem, BossBarCommands, BottleItem, BoundingBox, Brain, BreakDoorGoal, BreedGoal, Breeze, BreezeWindCharge, BrewingStandBlockEntity, BrewingStandMenu, BrittleIceBlock, BrushItem, BrushableBlock, BrushableBlockEntity, BubbleColumnBlock, BucketItem, BuddingAmethystBlock, BundleContents, BundleItem, ButtonBlock, CactusBlock, CakeBlock, CalibratedSculkSensorBlock, CalibratedSculkSensorBlockEntity, Camel, CamelAi, CampfireBlock, CampfireBlockEntity, CandleBlock, CandleCakeBlock, CartographyTableMenu, CarvedPumpkinBlock, Cat, CatSitOnBlockGoal, CauldronBlock, CaveSpider, CeilingHangingSignBlock, CelebrateVillagersSurvivedRaid, ChargeAttack, ChestBlock, ChestBlockEntity, ChestBoat, ChestRaft, Chicken, ChiseledBookShelfBlock, ChiseledBookShelfBlockEntity, ChorusFlowerBlock, ChorusPlantBlock, ChunkGenerator, ChunkGeneratorStructureState, ChunkHolder, ChunkLevel, ChunkMap, ClientDebugInfo, CloneCommands, CollectingNeighborUpdater, CombatTracker, CommandBlock, CommandBlockEntity, CommandResponseTracker, CommandSourceStack, Commands, ComparatorBlock, CompassItem, ComponentUtils, ComposterBlock, CompoundContainer, ConduitBlockEntity, Connection, Consumable, Container, ContainerEntity, ContainerOpenersCounter, Containers, ContextFloatProviders, ContextIntProviders, ConversionTracker, CopperBulbBlock, CopperGolem, CopperGolemAi, CopperGolemStatueBlock, CopperGolemStatueBlockEntity, CopyCustomDataFunction, CoralBlock, CoralFanBlock, CoralPlantBlock, CoralWallFanBlock, Cow, CrackingIceBlock, CrafterBlock, CrafterBlockEntity, CrafterMenu, CraftingMenu, Creaking, CreakingAi, CreakingHeartBlock, CreakingHeartBlockEntity, Creeper, CropBlock, CrossbowAttack, CrossbowAttackMob, CrossbowItem, Cushion, CustomBossEvent, CustomBossEvents, CustomData, DamageSource, DataCommands, DataPackCommand, DaylightDetectorBlock, DebugStickItem, DecoratedPotBlock, DecoratedPotBlockEntity, DedicatedServer, DedicatedServerProperties, DefaultRedstoneWireEvaluator, DetectorRailBlock, DifficultyInstance, DiodeBlock, DirectionalPlaceContext, DiscFragmentItem, DismountHelper, DispenseBehavior, DispenserBlock, DispenserBlockEntity, Display, DistancePredicate, Dolphin, DolphinJumpGoal, Donkey, DoorBlock, DoublePlantBlock, DragonChargePlayerPhase, DragonDeathPhase, DragonEggBlock, DragonFireball, DragonFlightHistory, DragonHoldingPatternPhase, DragonHoverPhase, DragonLandingApproachPhase, DragonLandingPhase, DragonPhaseInstance, DragonRespawnStage, DragonSittingAttackingPhase, DragonSittingFlamingPhase, DragonSittingScanningPhase, DragonStrafePlayerPhase, DragonTakeoffPhase, DriedGhastBlock, DropperBlock, Drowned, DyeItem, DyeRecipe, EffectCommands, ElderGuardian, EnchantingTableBlock, EnchantingTableBlockEntity, Enchantment, EnchantmentHelper, EnchantmentMenu, EndCrystal, EndGatewayBlock, EndGatewayFeature, EndPlatformFeature, EndPodiumFeature, EndPortalBlock, EndPortalFrameBlock, EndSpikeFeature, EnderChestBlockEntity, EnderDragon, EnderDragonFight, EnderDragonPart, EnderDragonPhase, EnderDragonPhaseManager, EnderEyeItem, Enderman, Entity, EntityDataAccessor, EntityFlagsPredicate, EntityFluidInteraction, EntityHasScoreCondition, EntityPredicate, EntitySelector, EntitySelectorOptions, EntitySelectorParser, EntityType, EnvironmentAttributeMap, EnvironmentAttributeSystem, Equippable, Evoker, EvokerFangs, ExecuteCommand, ExperienceOrb, EyeOfEnder, EyeblossomBlock, FallingBlockEntity, FarmlandBlock, FellFromLocation, FenceGateBlock, FetchProfileCommand, FilePackResources, FillBiomeCommand, FireBlock, FireChargeItem, Fireball, FireworkRocketEntity, FishingHook, FlatLevelGeneratorSettings, FlatLevelSource, FleeSunGoal, FlintAndSteelItem, FlowerBlock, FlowerPotBlock, FlowingFluid, FluidPredicate, FlyNodeEvaluator, FlyingMoveControl, FlyingPathNavigation, FollowFlockLeaderGoal, FoodData, Fox, Frog, FrogspawnBlock, Frostbite, FrostedIceBlock, FunctionArgument, FunctionCallback, FunctionCommand, FunctionTagCallback, FurnaceBlock, GameEvent, GameEventDispatcher, GameMasterBlockItem, GameModeCommand, GateBehavior, Ghast, GiveCommand, GiveGiftToHero, GlowItemFrame, GlowLichenBlock, GlowSquid, GoToTargetLocation, GoalSelector, Goat, GolemSensor, GossipContainer, GossipType, GrassBlock, GroundPathNavigation, Guardian, HangingEntity, HangingEntityItem, HangingSignBlockEntity, HangingSignItem, HappyGhast, HappyGhastAi, HarvestFarmland, HealOrHarmMobEffect, Heightmap, HoglinAi, HoneyBlock, HoneycombItem, HopperBlock, HopperBlockEntity, Horse, HungerMobEffect, HurtByTargetGoal, Husk, IceBall, IceBlock, IcicleBlock, Illusioner, ImbueRecipe, InfestedBlock, InfestedMobEffect, InkSacItem, InstantaneousMobEffect, InstrumentItem, Interaction, Inventory, InventoryMenu, InvertableSetOptionState, IronBarsBlock, IronGolem, Item, ItemBasedSteering, ItemContainerContents, ItemCooldowns, ItemEntity, ItemFrame, ItemStack, ItemUtils, JigsawBlockEntity, JigsawPlacement, JukeboxBlock, JukeboxBlockEntity, JukeboxPlayable, JukeboxSongPlayer, JumpOnBed, LargeFireball, LavaCauldronBlock, LavaFluid, LayeredCauldronBlock, LeapAtTargetGoal, LeashFenceKnotEntity, Leashable, LeavesBlock, LecternBlock, LecternBlockEntity, LegacyQueryHandler, Level, LevelChunk, LevelTicks, LeverBlock, LightPredicate, LightningBolt, LightningRodBlock, LiquidBlock, ListOperation, LivingEntity, Llama, LlamaFollowCaravanGoal, LlamaSpit, LocateCommand, LocationPredicate, LongJumpToRandomPos, LookAtPlayerGoal, LootCommand, LootContext, LootTable, MaceItem, MacroFunction, MagmaBlock, MagmaCube, MangrovePropaguleBlock, MapItem, MapItemSavedData, MemorySlot, MerchantMenu, MerchantOffer, MerchantResultSlot, MessageArgument, MinMaxBounds, Minecart, MinecartChest, MinecartCommandBlock, MinecartFurnace, MinecartHopper, MinecartSpawner, MinecartTNT, MinecraftServer, Mob, MobEffect, MobEffectInstance, MobEffectUtil, MobEffectsPredicate, MobSensor, MoveControl, MoveThroughVillageGoal, MoveToSkySeeingSpot, MoveToTargetSink, MovementPredicate, MovingPistonBlock, MudBlock, Mule, MultiPackResourceManager, MultifaceBlock, MultifaceSpreadeableBlock, MultifaceSpreader, MushroomCow, NameTagItem, NaturalSpawner, Nautilus, NautilusAi, NbtContents, NbtUtils, NearestAttackableTargetGoal, NearestBedSensor, NetherFortressStructure, NetherPortalBlock, NetherWartBlock, NewMinecartBehavior, Node, NodeEvaluator, NoiseBasedChunkGenerator, NoteBlock, ObjectiveCriteria, ObjectiveCriteriaArgument, ObserverBlock, Ocelot, OldMinecartBehavior, OminousItemSpawner, OozingMobEffect, PackRepository, Painting, Panda, Parched, Parrot, Path, PathNavigation, PathType, PathTypeCache, PathfindToRaidGoal, PathfinderMob, PathfindingContext, PatrolSpawner, PatrollingMonster, Phantom, PhantomSpawner, Pig, Piglin, PiglinAi, PiglinBrute, PiglinBruteAi, Pillager, PistonBaseBlock, PistonHeadBlock, PistonMovingBlockEntity, PistonStructureResolver, PitcherCropBlock, PktUtils, PlacementInfo, PlayTagWithOtherKids, Player, PlayerAdvancements, PlayerHeadItem, PlayerList, PlayerPredicate, PlayerSpawnFinder, PlayerTeam, PoiManager, PoiRecord, PoiSection, PointedDripstoneBlock, PoisonMobEffect, PolarBear, PotentSulfurBlock, PotentSulfurBlockEntity, PotionItem, PowderSnowBlock, PoweredRailBlock, PrepareRamNearestTarget, PressurePlateBlock, PrimedTnt, Projectile, ProjectileUtil, ProjectileWeaponItem, PumpkinBlock, QueryProperties, QueryThreadGs4, Rabbit, Raft, Raid, RaidOmenMobEffect, Raider, RaiderPredicate, Raids, RailBlock, RailState, RamTarget, RandomStandGoal, RandomStroll, RandomStrollGoal, RandomizableContainerBlockEntity, RangedCrossbowAttackGoal, RangedZombie, Ravager, RconClient, RconConsoleSource, RconThread, RecipeBookSettings, RecipeManager, RedstoneTorchBlock, RedstoneWallTorchBlock, RedstoneWireBlock, RedstoneWireEvaluator, RegenerationMobEffect, RemoveBlockGoal, RepeaterBlock, ResetRaidStatus, ResolutionContext, RespawnAnchorBlock, ResultSlot, ReturnCommand, RunAroundLikeCrazyGoal, Salmon, SaplingBlock, SaturationMobEffect, ScaffoldingBlock, ScaffoldingBlockItem, ScheduleCommand, ScoreAccess, ScoreContents, Scoreboard, ScoreboardSaveData, SculkBehaviour, SculkBlock, SculkCatalystBlock, SculkCatalystBlockEntity, SculkSensorBlock, SculkSensorBlockEntity, SculkShriekerBlock, SculkShriekerBlockEntity, SculkSpreader, SculkVeinBlock, SeaPickleBlock, SelectorContents, Sensor, ServerBossEvent, ServerChunkCache, ServerClockManager, ServerCommandSuggestionsProvider, ServerCommonPacketListenerImpl, ServerExplosion, ServerFunctionLibrary, ServerFunctionManager, ServerGamePacketListenerImpl, ServerHandshakePacketListenerImpl, ServerLevel, ServerLoginPacketListenerImpl, ServerPlaceRecipe, ServerPlayer, ServerPlayerGameMode, ServerRecipeBook, ServerScoreboard, ServerStatsCounter, ServerTickRateManager, ServerWatchdog, ServerWaypointManager, SetAttributesFunction, SetBookCoverFunction, SetCustomModelDataFunction, SetFireworkExplosionFunction, SetFireworksFunction, SetLoreFunction, SetNameFunction, SetRaidStatus, ShapedRecipePattern, Shapes, ShearsItem, Sheep, ShelfBlock, ShelfBlockEntity, ShieldItem, ShootTongue, ShufflingList, Shulker, ShulkerBoxBlock, ShulkerBoxBlockEntity, ShulkerBullet, SideChainPartBlock, SignBlock, SignBlockEntity, SignText, SignalGetter, SignedMessageChain, Silverfish, SimpleContainer, SimpleWaterloggedBlock, SitWhenOrderedToGoal, SkeletonHorse, SkullBlockEntity, SlabBlock, Slime, SlimeBlock, Slot, SmallDripleafBlock, SmallFireball, SmokerBlock, SmoothSwimmingMoveControl, Sniffer, SnowGolem, SocializeAtBell, SonicBoom, SoulFireBlock, SoulSandBlock, SpawnEggItem, SpawnParticlesEffect, SpawnerBlock, SpawnerBlockEntity, SpearUseGoal, SpectralArrow, SpeleothemBlock, SpellcasterIllager, Spider, SpreadPlayersCommand, SpreadingSnowyBlock, Squid, StackedContents, StackedItemContents, StairBlock, StandingAndWallBlockItem, StandingSignBlock, StatePropertiesPredicate, StatsCounter, Stopwatch, Stopwatches, StorageDataAccessor, StoredUserList, StrawBedBlock, Strider, StringTagVisitor, StringUtil, StrollThroughVillageGoal, Structure, StructureBlockEntity, StructureManager, StructurePlacement, StructureTemplate, Style, SugarCaneBlock, SulfurCube, SulfurSpikeBlock, SummonCommand, SweetBerryBushBlock, SynchedEntityData, Tadpole, TagLoader, TallFlowerBlock, TallSeagrassBlock, TamableAnimal, TargetBlock, TargetingConditions, TeamMsgCommand, TestBlock, TestBlockEntity, TestInstanceBlockEntity, TextComponentTagVisitor, TheEndGatewayBlockEntity, ThrownEnderpearl, ThrownLingeringPotion, ThrownSplashPotion, ThrownTrident, TickCommand, TickRateManager, Ticket, TicketStorage, TimeCheck, TimeCommand, Timeline, TimerCallbacks, TimerQueue, TintedGlassBlock, TippedArrowItem, TntBlock, TorchflowerCropBlock, TradeCost, TradeSet, TraderLlama, TransmuteRecipe, TransportItemsBetweenContainers, TrapDoorBlock, TrappedChestBlockEntity, TreeGrower, TrialSpawner, TrialSpawnerBlockEntity, TrialSpawnerConfig, TrialSpawnerState, TrialSpawnerStateData, TridentItem, TripWireBlock, TripWireHookBlock, TropicalFish, TryFindLand, Turtle, TurtleEggBlock, TypedEntityData, UUIDUtil, VaultBlockEntity, VaultConfig, VaultServerData, VaultSharedData, VaultState, VecDeltaCodec, VehicleEntity, Vex, VibrationSelector, VibrationSystem, VillageSiege, Villager, VillagerMakeLove, VillagerTrade, Vindicator, VineBlock, WalkNodeEvaluator, WallBannerBlock, WallBlock, WallClimberNavigation, WallHangingSignBlock, WallSignBlock, WanderingTrader, WanderingTraderSpawner, Warden, WardenEntitySensor, WaterAnimal, WaterBoundPathNavigation, WaterFluid, Waypoint, WaypointCommand, WeatherAttributes, WeavingMobEffect, WeightedPressurePlateBlock, WeightedRandom, WindCharge, WindChargeItem, WindChargedMobEffect, Witch, WitherBoss, WitherMobEffect, WitherRoseBlock, WitherSkeleton, WitherSkull, Wolf, WoodType, WorldBorder, WorldGenRegion, WorldgenRandom, Zombie, ZombieNautilus, ZombieNautilusAi, ZombieVillager

## 차이 후보 있음, 아직 안 함 (71)

점수 = 빠진 항목 가중치 합(높을수록 먼저 볼 만함). 콜론 뒤는 빠진 것 상위 몇 개.

### data/recipes (1)

- [ ] RecipeProvider (74): number 9, number 3, number 6, number 4, number 8, number 16

### util (4)

- [ ] Mth (69): number 10430.378350470453, number 65535, number 16384.0, number 256.0, number 125613361, number 31
- [ ] Util (43): number 1000.0, number 2147483639, number 2147483647, makeExecutor, onTermination, getMaxThreads
- [ ] ExtraCodecs (25): hexColor, intervalCodec, orElsePartial, idResolverCodec, orCompressed, overrideLifecycle
- [ ] FileUtil (12): number 255, number 47, sanitizeName, findAvailableName, isPathPortable, decomposePath

### world/level/levelgen (1)

- [ ] RandomSupport (58): number 30, number 4658895280553007687, number 27, number 7723592293110705685, number 31, number 7640891576956012809

### network/codec (1)

- [ ] ByteBufCodecs (41): number 16, number 64, number 32767, number 1024, number 65536, number 256

### network (1)

- [ ] Connection (31): number 0.75, number 30, channelActive, exceptionCaught, channelRead0, validateListener

### core (4)

- [ ] SectionPos (26): number 15, number 42, number 44, number 22, number 1048576, number 4194303
- [ ] BlockPos (11): asLong, rotate, randomInCube, randomBetweenClosed, computeNext, manhattanOrdered
- [ ] Vec3i (5): offsetCodec, distToCenterSqr, distToLowCornerSqr, distManhattan, distChessboard
- [ ] HolderSet (1): emptyNamed

### . (1)

- [ ] CrashReport (11): number 87, getDetails, getExceptionMessage, copyProperties, replaceMessage, getFriendlyReport

### world/phys/shapes (2)

- [ ] VoxelShape (10): number 0.9999999, singleEncompassing, forAllEdges, forAllBoxes, getFaceShape, calculateFace
- [ ] MinecartCollisionContext (1): setupContext

### resources (2)

- [ ] Identifier (9): tryBySeparator, compareTo, resolveAgainst, readGreedy, readNonEmpty, isValidPath
- [ ] RegistryDataLoader (3): createContext, printFullDetailsToLog, createReportWithBriefInfo

### server/packs/resources (1)

- [ ] FallbackResourceManager (9): getResourceStack, listResources, createStackMetadataFinder, applyPackFiltersToExistingResources, listPackResources, listResourceStacks

### world/level/block (1)

- [ ] Blocks (8): logProperties, leavesProperties, shulkerBoxProperties, pistonProperties, candleProperties, registerLegacyStair

### world/entity/ai/behavior/declarative (1)

- [ ] BehaviorBuilder (8): create, getRequiredMemories, lift1, tryTrigger, map, ap2

### com/mojang/math (2)

- [ ] MatrixUtil (7): number 8, mulComponentWise, similarityTransform, stepJacobi, checkProperty
- [ ] Transformation (2): ensureDecomposed, slerp

### server (1)

- [ ] Main (7): number 1000, createNewWorldData, writePidFile, loadOrCreateConfig, forceUpgrade

### server/commands (2)

- [ ] ExecuteCommand (6): checkScore, addIfBlocksConditional, checkIfRegions, checkUnlessRegions, createRelationOperations, apply
- [ ] LootContextSources (1): decorate

### server/jsonrpc (1)

- [ ] ManagementServer (5): number 65536, scheduleHeartbeat, initChannel

### util/crypto (2)

- [ ] SessionKeyExchange (4): createKeyPair, pickA, pickB, rekeyIfNeeded
- [ ] StreamCryptoUtils (1): getCipher

### world/phys (2)

- [ ] Vec3 (4): distanceToSqr, zRot, directionFromRotation, align
- [ ] BlockHitResult (2): decode, encode

### tags (1)

- [ ] TagNetworkSerialization (3): serializeToNetwork, deserializeTagsFromNetwork, NetworkPayload

### commands/arguments (6)

- [ ] ResourceArgument (3): getResource, getSummonableEntityType, getLearnableRecipe
- [ ] ResourceOrTagArgument (2): getResourceOrTag, parse
- [ ] StringRepresentableArgument (2): listSuggestions, getExamples
- [ ] EntityAnchorArgument (1): parse
- [ ] ResourceOrIdArgument (1): createGrammar
- [ ] SlotSourceArgument (1): SlotResult

### core/particles (2)

- [ ] SpellParticleOption (3): number 255.0
- [ ] ParticleTypes (1): register

### world/level/gamerules (1)

- [ ] GameRules (3): visitGameRuleTypes, registerBoolean, registerInteger

### data (1)

- [ ] Main (2): addServerConverters, addServerDefinitionProviders

### advancements/triggers (9)

- [ ] PlayerInteractTrigger (2): itemUsedOnEntity, equipmentSheared
- [ ] BeeNestDestroyedTrigger (1): destroyedBeeNest
- [ ] BredAnimalsTrigger (1): validate
- [ ] FishingRodHookedTrigger (1): fishedItem
- [ ] InventoryChangeTrigger (1): hasItems
- [ ] ItemDurabilityTrigger (1): changedDurability
- [ ] ItemUsedOnLocationTrigger (1): placedBlockWithProperties
- [ ] KilledByArrowTrigger (1): crossbowKilled
- [ ] RecipeCraftedTrigger (1): craftedItem

### world/item (1)

- [ ] Items (2): registerBoat, registerItem

### world/item/enchantment (1)

- [ ] ItemEnchantments (2): addToTooltip, getTagOrEmpty

### world/level/levelgen/structure (1)

- [ ] StructureStart (2): placeInChunk, createTag

### network/chat (1)

- [ ] FilterMask (1): applyWithFormatting

### util/random (1)

- [ ] WeightedList (1): entryToNonEmptyListCodec

### world/entity (2)

- [ ] EntityReference (1): readWithOldOwnerConversion
- [ ] EntitySelector (1): notRiding

### commands/execution/tasks (1)

- [ ] BuildContexts (1): traceCommandStart

### network/protocol/game (1)

- [ ] ServerboundMovePlayerPacket (1): packFlags

### server/network/config (1)

- [ ] PrepareSpawnTask (1): spawnPlayer

### server/packs/repository (3)

- [ ] Pack (1): readMetaAndCreate
- [ ] PackDetector (1): detectPackResources
- [ ] ServerPacksSource (1): createVanillaPackSource

### world/item/alchemy (1)

- [ ] Potion (1): hasInstantEffects

### world/item/crafting (2)

- [ ] Ingredient (1): displayForSingleItem
- [ ] SmithingTransformRecipe (1): display

### world/level/material (1)

- [ ] Fluid (1): getAABB

### world/level/storage/loot (1)

- [ ] BuiltInLootTables (1): register

### world/level/block/state/pattern (1)

- [ ] BlockPattern (1): translateAndRotate

### world/level/block/state/properties (1)

- [ ] RotationSegment (1): convertToDirection

### world/level/storage/loot/predicates (1)

- [ ] LootItemCondition (1): validateConstantConditions

## Rust 대응 없음 (2047)

미구현만 있는 게 아닙니다: 다른 이름으로 구현된 것, 클라이언트 전용, 코덱/데이터 클래스가 섞여 있습니다.

- **.** (11): CrashReportCategory, CrashReportUtil, DefaultUncaughtExceptionHandler, DefaultUncaughtExceptionHandlerWithName, DetectedVersion, ExitCodes, IdentifierException, Optionull, ReportedException, SharedConstants, SystemReport
- **advancements** (3): AdvancementNode, AdvancementTree, TreeNodePosition
- **advancements/predicates** (4): CollectionContentsPredicate, CollectionCountsPredicate, DataComponentMatchers, FoodPredicate
- **advancements/predicates/entity** (2): EntityEquipmentPredicate, EntitySubPredicates
- **advancements/triggers** (12): ChangeDimensionTrigger, ConstructBeaconTrigger, ConsumeItemTrigger, EffectsChangedTrigger, FilledBucketTrigger, ImpossibleTrigger, PlayerTrigger, RecipeUnlockedTrigger, ShotCrossbowTrigger, SpearMobsTrigger, StartRidingTrigger, UsedTotemTrigger
- **com/mojang/math** (2): Constants, Divisor
- **commands** (11): ArgumentUtils, ArgumentVisitor, BrigadierExceptions, CacheableFunction, CommandBox, CommandPermissionLevels, ParseBox, ParserUtils, PlaceholderRegistries, ServerPlayerSuggestionContext, SuggestionBox
- **commands/arguments** (42): AngleArgument, BooleanArgument, BrigadierWrapperArgument, CompoundTagArgument, ContextFloatProviderArgument, ContextIntProviderArgument, DialogArgument, DimensionArgument, DoubleArgument, EntityArgument, FeatureArgument, FloatArgument, GameModeArgument, GameProfileArgument, HeightmapTypeArgument, HexColorArgument, IdentifierArgument, IntegerArgument, LongArgument, LootModifierArgument, LootPredicateArgument, LootTableArgument, NbtPathArgument, NbtTagArgument, OperationArgument, ParticleArgument, RangeArgument, ResourceSelectorArgument, ScoreHolderArgument, SerializableArgumentTypes, SlotArgument, SlotsArgument, StringArgument, SwingAnimationArgument, TeamArgument, TeamColorArgument, TemplateMirrorArgument, TemplateRotationArgument, TimeArgument, UuidArgument, ValidatableResourceOrIdArgument, ValidationWrapper
- **commands/arguments/blocks** (3): BlockPredicateArgument, BlockStateArgument, BlockStateParser
- **commands/arguments/coordinates** (6): BlockPosArgument, ColumnPosArgument, RotationArgument, SwizzleArgument, Vec2Argument, Vec3Argument
- **commands/arguments/item** (4): ComponentPredicateParser, ItemArgument, ItemParser, ItemPredicateArgument
- **commands/arguments/selector/options** (1): SetOnceOptionState
- **commands/execution** (1): CustomCommandExecutor
- **commands/functions** (1): FunctionBuilder
- **commands/suggestions** (7): AskServer, SerializableSuggestionTypes, ServerOnlyCustomSuggestion, SuggestAvailableSounds, SuggestPostEffects, SuggestSummonableEntities, SuggestionProviders
- **core** (14): BlockMath, Cloner, Cursor3D, DefaultedMappedRegistry, Holder, IdMapper, LayeredRegistryAccess, MappedRegistry, NonNullList, PositionAndRotation, QuartPos, RegistryAccess, RegistrySetBuilder, RegistrySynchronization
- **core/cauldron** (2): CauldronInteraction, CauldronInteractions
- **core/component** (9): DataComponentExactPredicate, DataComponentInitializers, DataComponentLookup, DataComponentMap, DataComponentPatch, DataComponentType, DataComponents, PatchedDataComponentMap, Removed
- **core/component/predicates** (3): DataComponentPredicate, DataComponentPredicates, EnchantmentsPredicate
- **core/dispenser** (18): BrushArmadilloDispenseBehavior, ChargeRespawnAnchorDispenseBehavior, ConvertToMudDispenseBehavior, EmptyBucketDispenseBehavior, EquipChestBehavior, EquipSulfurCubeDispenseBehavior, FillBottleDispenseBehavior, FillBucketDispenseBehavior, GrowPlantDispenseBehavior, IgniteDispenseBehavior, PlaceArmorStandDispenseBehavior, PlaceBoatDispenseBehavior, PlaceMinecartDispenseBehavior, ShearDispenseBehavior, SpawnGolemFromCarvedPumpkinDispenseBehavior, SpawnMobDispenseBehavior, SpawnTNTDispenseBehavior, SpawnWitherFromWitherSkeletonSkullDispenseBehavior
- **core/particles** (11): BlockParticleOption, ColorParticleOption, DustColorTransitionOptions, DustParticleOptions, ItemParticleOption, ParticleLimit, ParticleType, ScalableParticleOptionsBase, ShriekParticleOption, SimpleParticleType, VibrationParticleOption
- **core/registries** (4): BootstrapRegistry, BuiltinRegistryBuilder, ConcurrentHolderGetter, PatchedRegistry
- **core/registries/codec** (4): HolderSetCodec, RegistryCodecs, RegistryFileCodec, RegistryFixedCodec
- **data** (6): AtlasIds, BlockFamilies, BlockFamily, DataGenerator, HashCache, PackOutput
- **data/advancements** (2): AdvancementProvider, AdvancementSubProvider
- **data/advancements/packs** (6): VanillaAdvancementProvider, VanillaAdventureAdvancements, VanillaHusbandryAdvancements, VanillaNetherAdvancements, VanillaStoryAdvancements, VanillaTheEndAdvancements
- **data/info** (8): BiomeParametersDumpReport, BlockListReport, CommandsReport, DatapackStructureReport, LootContextReport, PacketReport, RegistryComponentsReport, RegistryDumpReport
- **data/loot** (3): BlockLootSubProvider, EntityLootSubProvider, LootTableProvider
- **data/loot/packs** (15): TradeRebalanceChestLoot, TradeRebalanceLootTableProvider, VanillaArchaeologyLoot, VanillaBlockInteractLoot, VanillaBlockLoot, VanillaChargedCreeperExplosionLoot, VanillaChestLoot, VanillaEntityInteractLoot, VanillaEntityLoot, VanillaEquipmentLoot, VanillaFishingLoot, VanillaGiftLoot, VanillaLootTableProvider, VanillaPiglinBarterLoot, VanillaShearingLoot
- **data/metadata** (1): PackMetadataGenerator
- **data/recipes** (12): BrewingProvider, BrewingRecipeBuilder, CustomCraftingRecipeBuilder, RecipeUnlockAdvancementBuilder, ShapedRecipeBuilder, ShapelessRecipeBuilder, SimpleCookingRecipeBuilder, SingleItemRecipeBuilder, SmithingTransformRecipeBuilder, SmithingTrimRecipeBuilder, SpecialRecipeBuilder, TransmuteRecipeBuilder
- **data/recipes/packs** (2): VanillaBrewingProvider, VanillaRecipeProvider
- **data/registries** (4): RegistriesDatapackGenerator, RegistryPatchGenerator, TradeRebalanceRegistries, VanillaRegistries
- **data/structures** (4): NbtToSnbt, SnbtDatafixer, SnbtToNbt, StructureUpdater
- **data/tags** (28): BannerPatternTagsProvider, BiomeTagsProvider, BlockItemTagAppender, BlockItemTagsProvider, BlockSoundSetTagsProvider, DamageTypeTagsProvider, DialogTagsProvider, EnchantmentTagsProvider, EntityTypeTagsProvider, FeatureTagsProvider, FlatLevelGeneratorPresetTagsProvider, FluidTagsProvider, GameEventTagsProvider, InstrumentTagsProvider, PaintingVariantTagsProvider, PoiTypeTagsProvider, PotionTagsProvider, StructureTagsProvider, TagsProvider, TimelineTagsProvider, TradeRebalanceEnchantmentTagsProvider, TradeRebalanceTradeTagsProvider, VanillaBlockItemTagsProvider, VanillaBlockTagsProvider, VanillaEnchantmentTagsProvider, VanillaItemTagsProvider, VillagerTradesTagsProvider, WorldPresetTagsProvider
- **data/worldgen** (25): AbandonedCampStructurePools, AncientCityStructurePieces, AncientCityStructurePools, BastionBridgePools, BastionHoglinStablePools, BastionHousingUnitsPools, BastionPieces, BastionSharedPools, BastionTreasureRoomPools, BiomeDefaultFeatures, DesertVillagePools, DimensionTypes, NoiseData, PillagerOutpostPools, PlainVillagePools, Pools, ProcessorLists, SavannaVillagePools, SnowyVillagePools, Structures, TaigaVillagePools, TerrainProvider, TrailRuinsStructurePools, TrialChambersStructurePools, VillagePools
- **data/worldgen/biome** (4): BiomeData, EndBiomes, NetherBiomes, OverworldBiomes
- **data/worldgen/features** (10): AquaticFeatures, CaveFeatures, EndFeatures, FeatureUtils, MiscOverworldFeatures, NetherFeatures, OreFeatures, PileFeatures, TreeFeatures, VegetationFeatures
- **data/worldgen/material** (5): EndMaterialRules, NetherMaterialRules, OverworldMaterialRules, VanillaMaterialConditions, VanillaMaterialRules
- **data/worldgen/placement** (10): AquaticPlacements, CavePlacements, EndPlacements, MiscOverworldPlacements, NetherPlacements, OrePlacements, PlacementUtils, TreePlacements, VegetationPlacements, VillagePlacements
- **gametest/framework** (31): BlockBasedTestInstance, BuiltinTestFunctions, ExhaustedAttemptsException, FailedTestTracker, FunctionGameTestInstance, GameTestAssertException, GameTestAssertPosException, GameTestBatchFactory, GameTestEntityBuilder, GameTestEvent, GameTestException, GameTestHelper, GameTestInfo, GameTestMainUtil, GameTestMobBuilder, GameTestRunner, GameTestSequence, GameTestServer, GameTestTicker, GameTestTimeoutException, GlobalTestReporter, JUnitLikeTestReporter, LogTestReporter, MultipleTestTracker, ReportGameListener, StructureGridSpawner, StructureUtils, TestCommand, TestEnvironmentDefinition, TestFinder, UnknownGameTestException
- **gizmos** (2): Gizmos, SimpleGizmoCollector
- **locale** (1): Language
- **nbt** (23): ByteArrayTag, ByteTag, CompoundTag, EndTag, IntArrayTag, IntTag, ListTag, LongArrayTag, LongTag, NbtAccounter, NbtAccounterException, NbtException, NbtFormatException, NbtIo, NbtOps, ReportedNbtException, ShortTag, SnbtGrammar, SnbtOperations, SnbtPrinterTagVisitor, TagParser, TagTypes, TagUtil
- **nbt/visitors** (3): CollectFields, CollectToTag, SkipFields
- **network** (28): BandwidthDebugMonitor, CipherBase, CipherDecoder, CipherEncoder, CompressionDecoder, CompressionEncoder, FriendlyByteBuf, HandlerNames, LocalFrameDecoder, LocalFrameEncoder, LpVec3, MonitoredLocalFrameDecoder, PacketBundlePacker, PacketBundleUnpacker, PacketDecoder, PacketEncoder, PacketProcessor, PacketSendListener, RateKickingConnection, RegistryFriendlyByteBuf, SkipPacketDecoderException, SkipPacketEncoderException, UnconfiguredPipelineHandler, Utf8String, VarInt, VarLong, Varint21FrameDecoder, Varint21LengthFieldPrepender
- **network/chat** (9): CommonComponents, ComponentSerialization, HoverEvent, LastSeenMessagesTracker, MutableComponent, SignedMessageValidator, SubStringSource, TextColor, ThrowingComponent
- **network/chat/contents** (4): KeybindContents, KeybindResolver, TranslatableContents, TranslatableFormatException
- **network/chat/contents/data** (1): DataSources
- **network/chat/contents/objects** (1): ObjectInfos
- **network/chat/numbers** (1): BlankFormat
- **network/codec** (2): EnumStreamCodec, IdDispatchCodec
- **network/protocol** (5): BundleDelimiterPacket, BundlePacket, PacketUtils, ProtocolCodecBuilder, ProtocolInfoBuilder
- **network/protocol/common** (6): ClientboundClearDialogPacket, ClientboundKeepAlivePacket, ClientboundPingPacket, CommonPacketTypes, ServerboundKeepAlivePacket, ServerboundPongPacket
- **network/protocol/configuration** (5): ClientboundFinishConfigurationPacket, ClientboundResetChatPacket, ConfigurationPacketTypes, ConfigurationProtocols, ServerboundFinishConfigurationPacket
- **network/protocol/cookie** (1): CookiePacketTypes
- **network/protocol/game** (78): ClientboundAddEntityPacket, ClientboundAddTransientBlockPacket, ClientboundAnimatePacket, ClientboundBlockDestructionPacket, ClientboundBlockEntityDataPacket, ClientboundBlockEventPacket, ClientboundBlockUpdatePacket, ClientboundBossEventPacket, ClientboundBundleDelimiterPacket, ClientboundBundlePacket, ClientboundChunkBatchStartPacket, ClientboundClearTitlesPacket, ClientboundCommandsPacket, ClientboundContainerClosePacket, ClientboundContainerSetDataPacket, ClientboundContainerSetSlotPacket, ClientboundEntityEventPacket, ClientboundGameEventPacket, ClientboundInitializeBorderPacket, ClientboundLevelChunkPacketData, ClientboundLevelEventPacket, ClientboundLowDiskSpaceWarningPacket, ClientboundMerchantOffersPacket, ClientboundMountScreenOpenPacket, ClientboundMoveEntityPacket, ClientboundOpenScreenPacket, ClientboundPlayerAbilitiesPacket, ClientboundPlayerCombatEndPacket, ClientboundPlayerCombatEnterPacket, ClientboundPlayerInfoUpdatePacket, ClientboundPlayerLookAtPacket, ClientboundProjectilePowerPacket, ClientboundRotateHeadPacket, ClientboundSectionBlocksUpdatePacket, ClientboundSelectAdvancementsTabPacket, ClientboundSetBorderCenterPacket, ClientboundSetBorderLerpSizePacket, ClientboundSetBorderSizePacket, ClientboundSetBorderWarningDelayPacket, ClientboundSetBorderWarningDistancePacket, ClientboundSetChunkCacheCenterPacket, ClientboundSetDisplayObjectivePacket, ClientboundSetEntityLinkPacket, ClientboundSetEquipmentPacket, ClientboundSetExperiencePacket, ClientboundSetHealthPacket, ClientboundSetObjectivePacket, ClientboundSetPassengersPacket, ClientboundSetPlayerTeamPacket, ClientboundSetTitlesAnimationPacket, ClientboundSoundPacket, ClientboundStartConfigurationPacket, ClientboundStopSoundPacket, ClientboundTagQueryPacket, ClientboundUpdateAttributesPacket, ClientboundUpdateMobEffectPacket, DebugEntityNameGenerator, GamePacketTypes, GameProtocols, ServerboundBlockEntityTagQueryPacket, ServerboundClientCommandPacket, ServerboundConfigurationAcknowledgedPacket, ServerboundContainerClosePacket, ServerboundEntityTagQueryPacket, ServerboundJigsawGeneratePacket, ServerboundLockDifficultyPacket, ServerboundPaddleBoatPacket, ServerboundPlayerActionPacket, ServerboundRecipeBookChangeSettingsPacket, ServerboundRenameItemPacket, ServerboundSeenAdvancementsPacket, ServerboundSelectTradePacket, ServerboundSetCarriedItemPacket, ServerboundSetCommandBlockPacket, ServerboundSetCommandMinecartPacket, ServerboundSetJigsawBlockPacket, ServerboundSetStructureBlockPacket, ServerboundTeleportToEntityPacket
- **network/protocol/handshake** (2): HandshakePacketTypes, HandshakeProtocols
- **network/protocol/login** (4): LoginPacketTypes, LoginProtocols, ServerboundLoginAcknowledgedPacket, ServerboundOptionsAppliedPacket
- **network/protocol/ping** (2): PingPacketTypes, ServerboundPingRequestPacket
- **network/protocol/status** (3): ServerboundStatusRequestPacket, StatusPacketTypes, StatusProtocols
- **network/syncher** (1): EntityDataSerializers
- **references** (2): BlockIds, ItemIds
- **resources** (5): DelegatingOps, NetworkRegistryLoadTask, RegistryLoadTask, RegistryOps, ResourceManagerRegistryLoadTask
- **server** (11): Bootstrap, ChainedJsonException, DebugLoggedPrintStream, Eula, LoggedPrintStream, ReloadableServerRegistries, ReloadableServerResources, RunningOnDifferentThreadException, SuppressedExceptionCollector, TickTask, WorldLoader
- **server/advancements** (1): AdvancementVisibilityEvaluator
- **server/chase** (2): ChaseClient, ChaseServer
- **server/commands** (73): AdvancementCommands, AttributeCommand, BanIpCommands, BanListCommands, BanPlayerCommands, ChaseCommand, ClearInventoryCommands, ComputeCommand, DamageCommand, DeOpCommands, DebugCommand, DebugConfigCommand, DebugMobSpawningCommand, DebugPathCommand, DefaultGameModeCommands, DialogCommand, DifficultyCommand, EmoteCommands, EnchantCommand, EnvironmentAttributeCommand, ExperienceCommand, FillCommand, ForceLoadCommand, GameRuleCommand, HelpCommand, JfrCommand, KickCommand, KillCommand, ListPlayersCommand, OpCommand, PardonCommand, PardonIpCommand, ParticleCommand, PerfCommand, PlaceCommand, PlaySoundCommand, PostEffectCommand, PublishCommand, RaidCommand, RandomCommand, RecipeCommand, ReloadCommand, RideCommand, RotateCommand, SaveAllCommand, SaveOffCommand, SaveOnCommand, SayCommand, ScoreboardCommand, SeedCommand, ServerPackCommand, SetBlockCommand, SetPlayerIdleTimeoutCommand, SetSpawnCommand, SetWorldSpawnCommand, SpawnArmorTrimsCommand, SpectateCommand, StopCommand, StopSoundCommand, StopwatchCommand, SwingCommand, TagCommand, TeamCommand, TeleportCommand, TellRawCommand, TitleCommand, TransferCommand, TriggerCommand, UnpublishCommand, WardenSpawnTrackerCommand, WeatherCommand, WhitelistCommand, WorldBorderCommand
- **server/commands/item** (1): ItemCommands
- **server/dedicated** (3): DedicatedPlayerList, DedicatedServerSettings, Settings
- **server/dialog** (2): DialogTypes, Dialogs
- **server/dialog/action** (2): ActionTypes, ParsedTemplate
- **server/dialog/body** (1): DialogBodyTypes
- **server/dialog/input** (1): InputControlTypes
- **server/gui** (3): MinecraftServerGui, PlayerListComponent, StatsComponent
- **server/jsonrpc** (9): HandshakeTimeoutHandler, IncomingRpcMethod, IncomingRpcMethods, JsonRPCUtils, JsonRpc, JsonRpcLogger, JsonRpcNotificationService, OutgoingRpcMethod, OutgoingRpcMethods
- **server/jsonrpc/api** (1): ReferenceUtil
- **server/jsonrpc/dataprovider** (1): JsonRpcApiSchema
- **server/jsonrpc/internalapi** (9): MinecraftAllowListServiceImpl, MinecraftApi, MinecraftBanListServiceImpl, MinecraftExecutorServiceImpl, MinecraftGameRuleServiceImpl, MinecraftOperatorListServiceImpl, MinecraftPlayerListServiceImpl, MinecraftServerSettingsServiceImpl, MinecraftServerStateServiceImpl
- **server/jsonrpc/methods** (14): AllowlistService, BanlistService, DiscoveryService, EncodeJsonRpcException, GameRulesService, InvalidParameterJsonRpcException, InvalidRequestJsonRpcException, IpBanlistService, MethodNotFoundJsonRpcException, OperatorService, PlayerService, RemoteRpcErrorException, ServerSettingsService, ServerStateService
- **server/jsonrpc/security** (2): AuthenticationHandler, JsonRpcSslContextProvider
- **server/jsonrpc/websocket** (2): JsonToWebSocketEncoder, WebSocketToJsonCodec
- **server/level** (15): BlockDestructionProgress, ChunkGenerationTask, ChunkLoadCounter, ChunkTaskDispatcher, ChunkTaskPriorityQueue, ChunkTracker, DemoMode, DistanceManager, GenerationChunkHolder, LoadingChunkTracker, PlayerMap, SectionTracker, SimulationChunkTracker, ThreadedLevelLightEngine, ThrottlingChunkTaskDispatcher
- **server/level/progress** (2): LevelLoadProgressTracker, LoggingLevelLoadListener
- **server/network** (10): EventLoopGroupHolder, LegacyProtocolUtils, LegacyTextFilter, MemoryServerHandshakePacketListenerImpl, PlayerChunkSender, PlayerSafetyServiceTextFilter, ServerConfigurationPacketListenerImpl, ServerConnectionListener, ServerStatusPacketListenerImpl, ServerTextFilter
- **server/network/config** (4): JoinWorldTask, ServerCodeOfConductConfigurationTask, ServerResourcePackConfigurationTask, SynchronizeRegistriesTask
- **server/notifications** (3): EmptyNotificationService, NotificationManager, ServerActivityMonitor
- **server/packs** (6): AbstractPackMetadataResources, FixedPathPackResources, OverlayedPackResources, PathPackResources, VanillaPackResources, VanillaPackResourcesBuilder
- **server/packs/linkfs** (4): LinkFSFileStore, LinkFSPath, LinkFSProvider, LinkFileSystem
- **server/packs/repository** (2): BuiltInPackSource, FolderRepositorySource
- **server/packs/resources** (8): PreparableReloadListener, ProfiledReloadInstance, ReloadableResourceManager, Resource, ResourceMetadata, SimpleJsonResourceReloadListener, SimplePreparableReloadListener, SimpleReloadInstance
- **server/permissions** (4): PermissionCheck, PermissionCheckTypes, PermissionSetUnion, PermissionTypes
- **server/players** (12): CachedUserNameToIdResolver, IpBanList, IpBanListEntry, OldUsersConverter, ProfileResolver, ServerOpList, ServerOpListEntry, StoredUserEntry, UserBanList, UserBanListEntry, UserWhiteList, UserWhiteListEntry
- **server/rcon** (1): NetworkDataOutputStream
- **server/rcon/thread** (1): GenericThread
- **sounds** (2): Musics, SoundEvents
- **stats** (3): Stat, StatType, Stats
- **tags** (15): BannerPatternTags, BiomeTags, BlockItemTags, BlockTags, DialogTags, FeatureTags, FlatLevelGeneratorPresetTags, GameEventTags, ItemTags, PaintingVariantTags, PoiTypeTags, TagBuilder, TagEntry, VillagerTradeTags, WorldPresetTags
- **util** (56): ARGB, AbstractListBuilder, ArrayListDeque, BinaryAnimator, ByIdMap, ClassInstanceMultiMap, ClassTreeIdRegistry, CommonColors, CommonLinks, CompilableString, CrudeIncrementalIntIdentityHashBiMap, CsvOutput, CubicSpline, DelegateDataOutput, DependencySorter, DevUtil, DirectoryLock, DummyFileAttributes, Ease, EasingType, EncoderCache, ExceptionCollector, FastBufferedInputStream, FileSystemUtil, FileZipper, Graph, GsonHelper, HashOps, HttpUtil, IdentifierPattern, Interval, KeyframeTrack, KeyframeTrackSampler, LenientJsonParser, LightCoordsUtil, LinearCongruentialGenerator, MemoryReserve, NativeModuleLister, NullOps, ParticleUtils, PlaceholderLookupProvider, ProblemReporter, SegmentedAnglePrecision, SequencedPriorityIterator, SimpleBitStorage, SingleKeyCache, SmoothDouble, SortedArraySet, StaticCache2D, StrictJsonParser, StringDecomposer, StringRepresentable, ThreadingDetector, TickThrottler, TriBool, ZeroBitStorage
- **util/context** (3): ContextKey, ContextKeySet, ContextMap
- **util/crypto** (2): CryptException, SigningCryptoUtils
- **util/datafix** (4): DataFixers, ExtraDataFixUtils, LegacyComponentDataFixUtils, PackedBitStorage
- **util/datafix/fixes** (287): AbstractArrowPickupFix, AbstractPoiSectionFix, AbstractUUIDFix, AddFlagIfNotPresentFix, AddNewChoices, AdvancementsFix, AdvancementsRenameFix, AreaEffectCloudDurationScaleFix, AreaEffectCloudPotionFix, AttributeIdPrefixFix, AttributeModifierIdFix, AttributesRenameFix, AttributesRenameLegacy, BannerEntityCustomNameToOverrideComponentFix, BannerPatternFormatFix, BedItemColorFix, BeehiveFieldRenameFix, BiomeFix, BitStorageAlignFix, BlendingDataFix, BlendingDataNoValueHeightFix, BlendingDataRemoveFromNetherEndFix, BlockEntityBannerColorFix, BlockEntityBlockStateFix, BlockEntityCustomNameToComponentFix, BlockEntityFurnaceBurnTimeFix, BlockEntityIdFix, BlockEntityJukeboxFix, BlockEntityKeepPacked, BlockEntityRenameFix, BlockEntityShulkerBoxColorFix, BlockEntitySignDoubleSidedEditableTextFix, BlockEntityUUIDFix, BlockNameFlatteningFix, BlockPosFormatAndRenamesFix, BlockStateData, BlockStateFieldNamesFix, BlockStateStructureTemplateFix, BoatSplitFix, CatTypeFix, CauldronRenameFix, CavesAndCliffsRenames, ChestedHorsesInventoryZeroIndexingFix, ChunkBedBlockEntityInjecterFix, ChunkBiomeFix, ChunkDeleteIgnoredLightDataFix, ChunkDeleteLightFix, ChunkHeightAndBiomeFix, ChunkLightRemoveFix, ChunkPalettedStorageFix, ChunkProtoTickListFix, ChunkRenamesFix, ChunkStatusFix, ChunkStatusFix2, ChunkStructuresTemplateRenameFix, ChunkTicketUnpackPosFix, ChunkToProtochunkFix, ColorlessShulkerEntityFix, CommandBlockBlockEntityCustomNameFix, CommandBlockMinecartCustomNameFix, ContainerBlockEntityLockPredicateFix, CopperGolemWeatherStateFix, CriteriaRenameFix, CustomModelDataExpandFix, DataComponentRemainderFix, DayTimeToClockFix, DebugProfileLookingAtSplitFix, DebugProfileOverlayReferenceFix, DebugProfileRenameEntryFix, DecoratedPotFieldRenameFix, DefaultComponentSoundRemainderFix, DropChancesFormatFix, DropInvalidSignDataFix, DyeItemRenameFix, EffectDurationFix, EmptyItemInHotbarFix, EmptyItemInVillagerTradeFix, EntityArmorStandSilentFix, EntityAttributeBaseValueFix, EntityBlockStateFix, EntityBrushableBlockFieldsRenameFix, EntityCatSplitFix, EntityCodSalmonFix, EntityCustomNameToComponentFix, EntityElderGuardianSplitFix, EntityEquipmentToArmorAndHandFix, EntityFallDistanceFloatToDoubleFix, EntityFieldsRenameFix, EntityGoatMissingStateFix, EntityHealthFix, EntityHorseSaddleFix, EntityHorseSplitFix, EntityIdFix, EntityItemFrameDirectionFix, EntityMinecartIdentifiersFix, EntityPaintingItemFrameDirectionFix, EntityPaintingMotiveFix, EntityProjectileOwnerFix, EntityPufferfishRenameFix, EntityRavagerRenameFix, EntityRedundantChanceTagsFix, EntityRenameFix, EntityRidingToPassengersFix, EntitySalmonSizeFix, EntityShulkerColorFix, EntityShulkerRotationFix, EntitySkeletonSplitFix, EntitySpawnerItemVariantComponentFix, EntityStringUuidFix, EntityTheRenameningFix, EntityTippedArrowFix, EntityUUIDFix, EntityVariantFix, EntityWolfColorFix, EntityZombieSplitFix, EntityZombieVillagerTypeFix, EntityZombifiedPiglinRenameFix, EquipmentFormatFix, EquippableAssetRenameFix, ExplorerMapItemFix, FeatureFlagRemoveFix, FilteredBooksFix, FilteredSignsFix, FireResistantToDamageResistantComponentFix, FixProjectileStoredItem, FixWolfHealth, FluidRenameFix, FoodToConsumableFix, ForcePoiRebuild, ForcedChunkToTicketFix, FurnaceRecipeFix, GameRuleRegistryFix, GoatHornIdFix, GossipUUIDFix, HeightmapRenamingFix, HorseBodyArmorItemFix, IglooMetadataRemovalFix, InlineBlockPosFormatFix, InvalidBlockEntityLockFix, InvalidLockComponentFix, ItemBannerColorFix, ItemCustomNameToComponentFix, ItemIdFix, ItemLoreFix, ItemPotionFix, ItemRenameFix, ItemShulkerBoxColorFix, ItemSpawnEggFix, ItemStackComponentizationFix, ItemStackCustomNameToOverrideComponentFix, ItemStackEnchantmentNamesFix, ItemStackMapIdFix, ItemStackSpawnEggFix, ItemStackTagFix, ItemStackTagRemainderFix, ItemStackTheFlatteningFix, ItemStackUUIDFix, ItemWaterPotionFix, JigsawPropertiesFix, JukeboxTicksSinceSongStartedFix, LeavesFix, LegacyAbstractBlockPropertyFix, LegacyBlockPropertyRenameAndFix, LegacyBlockRenameFix, LegacyDimensionIdFix, LegacyDragonFightFix, LegacyHoverEventFix, LegacyJigsawRotationFix, LegacyWorldBorderFix, LevelDatDifficultyFix, LevelDatToSavedDataPreparationFix, LevelDataGeneratorOptionsFix, LevelFlatGeneratorInfoFix, LevelLegacyWorldGenSettingsFix, LevelUUIDFix, LocatorBarIconStyleFix, LockComponentPredicateFix, LodestoneCompassComponentFix, MapBannerBlockPosFormatFix, MapIdFix, MemoryExpiryDataFix, MergeTerrainChunkStatusFix, MissingDimensionFix, MobEffectIdFix, MobSpawnerEntityIdentifiersFix, MoveNoiseBiomesFix, NamedEntityConvertUncheckedFix, NamedEntityFix, NamedEntityWriteReadFix, NamespacedStringRenameFix, NamespacedTypeRenameFix, NewVillageFix, ObjectiveRenderTypeFix, OminousBannerBlockEntityRenameFix, OminousBannerRarityFix, OminousBannerRenameFix, OptionsAccessibilityOnboardFix, OptionsAddTextBackgroundFix, OptionsAmbientOcclusionFix, OptionsFancyGraphicsToGraphicsModeFix, OptionsForceDefaultGraphicsApiFix, OptionsForceVBOFix, OptionsGraphicsModeSplitFix, OptionsKeyLwjgl3Fix, OptionsKeyTranslationFix, OptionsLowerCaseLanguageFix, OptionsMenuBlurrinessFix, OptionsMusicToastFix, OptionsProgrammerArtFix, OptionsRenameFieldFix, OptionsSetGraphicsPresetToCustomFix, OverreachingTickFix, ParticleUnflatteningFix, PlayerEquipmentFix, PlayerHeadBlockProfileFix, PlayerRespawnDataFix, PlayerUUIDFix, PoiTypeRemoveFix, PoiTypeRenameFix, PotDecorationsBlockEntityUnflatteningFix, PotDecorationsComponentUnflatteningFix, PrimedTntBlockStateFixer, ProjectileStoredWeaponFix, RaidRenamesDataFix, RandomSequenceSettingsFix, RecipesFix, RecipesRenameningFix, RedstoneWireConnectionsFix, References, RemapChunkStatusFix, RemoveBlockEntityTagFix, RemoveBlockTransformerComponentFix, RemoveDataComponentFix, RemoveEmptyItemInBrushableBlockFix, RemoveGolemGossipFix, RenameEnchantmentsFix, RenameNameplateToNameTagFix, RenamedCoralFansFix, RenamedCoralFix, ReorganizePoi, SaddleEquipmentSlotFix, SavedDataFeaturePoolElementFix, SavedDataUUIDFix, ScoreboardDisplayNameFix, ScoreboardDisplaySlotFix, SignTextStrictJsonFix, SignsOpFlagFix, SimpleEntityRenameFix, SimplestEntityRenameFix, SpawnerDataFix, StatsCounterFix, StatsRenameFix, StonecutterRecipeRenameFix, StriderGravityFix, StructureReferenceCountFix, StructureSettingsFlattenFix, StructuresBecomeConfiguredFix, SwingAnimationComponentSplitFix, TextComponentHoverAndClickEventFix, TextComponentStringifiedFlagsFix, ThrownPotionSplitFix, TippedArrowPotionToItemFix, TooltipDisplayComponentFix, TrappedChestBlockEntityFix, TrialSpawnerConfigFix, TrialSpawnerConfigInRegistryFix, TridentAnimationFix, UnfilledBuriedTreasureMapFix, UnflattenTextComponentFix, VariantRenameFix, VillagerDataFix, VillagerFollowRangeFix, VillagerRebuildLevelAndXpFix, VillagerSetCanPickUpLootFix, VillagerSetVillagerDataFinalized, VillagerTradeFix, WallPropertyFix, WeaponSmithChestLootTableFix, WorldBorderWarningTimeFix, WorldGenSettingsDisallowOldCustomWorldsFix, WorldGenSettingsFix, WorldGenSettingsHeightAndBiomeFix, WorldSpawnDataFix, WriteAndReadFix, WrittenBookPagesStrictJsonFix, ZombieVillagerRebuildXpFix, ZombieVillagerSetVillagerDataFinalized
- **util/datafix/schemas** (125): NamespacedSchema, V100, V102, V1022, V106, V107, V1125, V135, V143, V1451, V1451_1, V1451_2, V1451_3, V1451_4, V1451_5, V1451_6, V1458, V1460, V1466, V1470, V1481, V1483, V1486, V1488, V1510, V1800, V1801, V1904, V1906, V1909, V1920, V1928, V1929, V1931, V2100, V2501, V2502, V2505, V2509, V2511_1, V2519, V2522, V2551, V2568, V2571, V2684, V2686, V2688, V2704, V2707, V2831, V2832, V2842, V3076, V3078, V3081, V3082, V3083, V3202, V3203, V3204, V3325, V3326, V3327, V3328, V3438, V3439, V3439_1, V3448, V3682, V3683, V3685, V3689, V3799, V3807, V3808, V3808_1, V3808_2, V3813, V3816, V3818, V3818_3, V3818_4, V3818_5, V3825, V3938, V4059, V4067, V4070, V4071, V4290, V4292, V4300, V4301, V4302, V4306, V4307, V4312, V4420, V4421, V4531, V4532, V4533, V4543, V4648, V4656, V4771, V4881, V4885, V4996, V4996_1, V4997, V5000, V501, V5116, V5121, V5123, V700, V701, V702, V703, V704, V705, V808, V99
- **util/debug** (5): DebugSubscription, DebugSubscriptions, LevelDebugSynchronizers, ServerDebugSubscribers, TrackingDebugSynchronizer
- **util/debugchart** (3): AbstractSampleLogger, LocalSampleLogger, RemoteSampleLogger
- **util/eventlog** (2): EventLogDirectory, JsonEventLog
- **util/filefix** (8): AbortedFileFixException, AtomicMoveNotSupportedFileFixException, CanceledFileFixException, FailedCleanupFileFixException, FileFix, FileFixException, FileFixUtil, FileFixerUpper
- **util/filefix/access** (9): ChunkNbt, CompressedNbt, FileAccess, FileAccessProvider, FileResourceType, FileResourceTypes, LevelDat, PlayerData, SavedDataNbt
- **util/filefix/fixes** (8): DimensionStorageFileFix, GeneratedStructuresRenameFileFix, LegacyStructureFileFix, LevelDatToSavedDataFileFix, PlayerStorageFileFix, ReenableSpectatorsGenerateChunksInHardcoreWorldsFileFix, RemoveObsoleteFilesFileFix, ResourcePackLocationFileFix
- **util/filefix/operations** (2): FileFixOperations, ModifyContent
- **util/filefix/virtualfilesystem** (6): CopyOnWriteFSPath, CopyOnWriteFSProvider, CopyOnWriteFileStore, CopyOnWriteFileSystem, DirectoryNode, FileNode
- **util/filefix/virtualfilesystem/exception** (8): CowFSCreationException, CowFSDirectoryNotEmptyException, CowFSFileAlreadyExistsException, CowFSFileSystemException, CowFSIllegalArgumentException, CowFSNoSuchFileException, CowFSNotDirectoryException, CowFSSymlinkException
- **util/monitoring/jmx** (1): MinecraftServerStatistics
- **util/monomorphizer** (3): GeneratedDelegate, MonomorphicDelegateTemplate, MonomorphizableDelegate
- **util/parsing/packrat** (4): CachedParseState, Dictionary, ErrorCollector, Scope
- **util/parsing/packrat/commands** (10): GreedyPatternParseRule, GreedyPredicateParseRule, IdentifierParseRule, NumberRunParseRule, ParserBasedArgument, ResourceLookupRule, StringReaderParserState, StringReaderTerms, TagParseRule, UnquotedStringParseRule
- **util/profiling** (11): ActiveProfiler, ContinuousProfiler, EmptyProfileResults, FilledProfileResults, InactiveProfiler, Profiler, ProfilerFiller, ResultField, SingleTickProfiler, TracyZoneFiller, Zone
- **util/profiling/jfr** (4): JfrProfiler, JvmProfiler, Percentiles, SummaryReporter
- **util/profiling/jfr/event** (10): ChunkGenerationEvent, ChunkRegionIoEvent, ChunkRegionReadEvent, ChunkRegionWriteEvent, ClientFpsEvent, NetworkSummaryEvent, PacketEvent, ServerTickTimeEvent, StructureGenerationEvent, WorldLoadFinishedEvent
- **util/profiling/jfr/parse** (1): JfrStatsParser
- **util/profiling/jfr/serialize** (1): JfrResultJsonSerializer
- **util/profiling/jfr/stats** (1): IoSummary
- **util/profiling/metrics** (2): MetricSampler, MetricsRegistry
- **util/profiling/metrics/profiling** (4): ActiveMetricsRecorder, InactiveMetricsRecorder, ProfilerSamplerAdapter, ServerMetricsSamplersProvider
- **util/profiling/metrics/storage** (2): MetricsPersister, RecordedDeviation
- **util/thread** (7): AbstractConsecutiveExecutor, BlockableEventLoop, ConsecutiveExecutor, ParallelMapTransform, PriorityConsecutiveExecutor, ReentrantBlockableEventLoop, StrictQueue
- **util/valueproviders** (4): FloatProviders, IntProviders, MultipliedFloats, WeightedListInt
- **util/worldupdate** (4): RegionStorageUpgrader, UpgradeProgress, UpgradeStatusTranslator, WorldUpgrader
- **world** (3): BossEvent, ContainerHelper, SimpleMenuProvider
- **world/attribute** (6): EnvironmentAttribute, EnvironmentAttributeDebugFormat, EnvironmentAttributeDebugger, EnvironmentAttributeProbe, GaussianSampler, SpatialAttributeInterpolator
- **world/effect** (1): MobEffectIds
- **world/entity** (14): AbstractInterpolationHandler, AnimationState, Avatar, ElytraAnimationState, EntityAttachments, EntityEvent, EntityTypeIds, InsideBlockEffectApplier, InterpolationHandler, LinearInterpolationHandler, SpawnPlacements, SteppedInterpolationHandler, SulfurCubeArchetypes, WalkAnimationState
- **world/entity/ai/attributes** (1): DefaultAttributes
- **world/entity/ai/behavior** (6): LongJumpToPreferredBlock, LongJumpUtil, RunOne, TriggerGate, TryFindLandNearLiquid, VillagerGoalPackages
- **world/entity/ai/behavior/declarative** (1): MemoryAccessor
- **world/entity/ai/control** (1): StandardLookControl
- **world/entity/ai/goal** (8): EatBlockGoal, FloatGoal, JumpGoal, LandOnOwnersShoulderGoal, MoveToBlockGoal, SwellGoal, WaterAvoidingRandomStrollGoal, WrappedGoal
- **world/entity/ai/goal/target** (1): ResetUniversalAngerTargetGoal
- **world/entity/ai/memory** (1): MemoryMap
- **world/entity/ai/sensing** (1): NearestVisibleLivingEntitySensor
- **world/entity/ai/village/poi** (2): PoiTypeIds, PoiTypes
- **world/entity/ambient** (1): AmbientCreature
- **world/entity/animal/allay** (1): AllayAi
- **world/entity/animal/camel** (1): CamelHusk
- **world/entity/animal/chicken** (2): ChickenSoundVariants, ChickenVariants
- **world/entity/animal/cow** (3): AbstractCow, CowSoundVariants, CowVariants
- **world/entity/animal/feline** (1): CatSoundVariants
- **world/entity/animal/frog** (2): FrogAi, TadpoleAi
- **world/entity/animal/golem** (1): CopperGolemOxidationLevels
- **world/entity/animal/nautilus** (1): ZombieNautilusVariants
- **world/entity/animal/parrot** (1): ShoulderRidingEntity
- **world/entity/animal/pig** (2): PigSoundVariants, PigVariants
- **world/entity/animal/sheep** (1): SheepColorSpawnRules
- **world/entity/animal/wolf** (2): WolfSoundVariants, WolfVariants
- **world/entity/decoration/painting** (1): PaintingVariants
- **world/entity/monster/piglin** (6): RememberIfHoglinWasKilled, StartAdmiringItemIfSeen, StartHuntingHoglin, StopAdmiringIfItemTooFarAway, StopAdmiringIfTiredOfTryingToReachItem, StopHoldingItemIfNoLongerAdmiring
- **world/entity/npc** (1): ClientSideMerchant
- **world/entity/npc/villager** (1): VillagerType
- **world/entity/player** (2): PlayerEquipment, ProfilePublicKey
- **world/entity/projectile** (1): ThrowableProjectile
- **world/entity/projectile/throwableitemprojectile** (2): ThrownEgg, ThrownExperienceBottle
- **world/entity/variant** (2): SpawnConditions, VariantUtils
- **world/flag** (4): FeatureFlag, FeatureFlagRegistry, FeatureFlagSet, FeatureFlagUniverse
- **world/food** (2): FoodConstants, Foods
- **world/inventory** (30): AbstractCraftingMenu, AbstractFurnaceMenu, AnvilMenu, BlastFurnaceMenu, ChestMenu, DataSlot, DispenserMenu, FurnaceFuelSlot, FurnaceMenu, FurnaceResultSlot, GrindstoneMenu, HopperMenu, HorseInventoryMenu, ItemCombinerMenu, ItemCombinerMenuSlotDefinition, LecternMenu, LoomMenu, MenuType, MerchantContainer, NautilusInventoryMenu, PlayerEnderChestContainer, RemoteSlot, ShulkerBoxMenu, ShulkerBoxSlot, SimpleContainerData, SlotRanges, SmithingMenu, SmokerMenu, StonecutterMenu, TransientCraftingContainer
- **world/item** (16): AdventureModePredicate, AirItem, ArrayItemProvider, CreativeModeTab, CreativeModeTabs, DoubleHighBlockItem, EnderpearlItem, FoodOnAStickItem, GlowInkSacItem, ItemStackLinkedSet, MobBucketItem, ServerItemCooldowns, SmithingTemplateItem, SpectralArrowItem, ThrowablePotionItem, WrittenBookItem
- **world/item/alchemy** (1): PotionIds
- **world/item/component** (6): BlockTransformers, ChargedProjectiles, Consumables, ItemAttributeModifiers, ResolvableProfile, SimpleMutableContainer
- **world/item/context** (1): UseOnContext
- **world/item/crafting** (28): AbstractCookingRecipe, BannerDuplicateRecipe, BlastingRecipe, BookCloningRecipe, BrewingRecipe, CampfireCookingRecipe, CraftingInput, DecoratedPotRecipe, FireworkRocketRecipe, FireworkStarFadeRecipe, FireworkStarRecipe, MapExtendingRecipe, NormalCraftingRecipe, RecipeBookCategories, RecipeBookCategory, RecipeCache, RecipeMap, RecipeSerializers, RepairItemRecipe, ShapedRecipe, ShapelessRecipe, ShieldDecorationRecipe, SimpleSmithingRecipe, SingleItemRecipe, SmeltingRecipe, SmithingTrimRecipe, SmokingRecipe, StonecutterRecipe
- **world/item/crafting/display** (4): RecipeDisplays, SlotDisplay, SlotDisplayContext, SlotDisplays
- **world/item/enchantment** (1): Enchantments
- **world/item/equipment** (1): EquipmentAsset
- **world/item/equipment/trim** (2): TrimMaterials, TrimPatterns
- **world/item/slot** (9): CompositeSlotSource, ContentsSlotSource, CountingModifier, FilteredSlotSource, GroupSlotSource, LimitSlotSource, RangeSlotSource, TrackingSlotSelector, TransformedSlotSource
- **world/item/trading** (4): MerchantOffers, TradeRebalanceVillagerTrades, TradeSets, VillagerTrades
- **world/level** (8): ClipBlockStateContext, DataPackConfig, DryFoliageColor, EmptyStructureManager, EntityBasedExplosionDamageCalculator, FoliageColor, GrassColor, PathNavigationRegion
- **world/level/biome** (17): BiomeGenerationSettings, BiomeSource, BiomeSources, BiomeSpecialEffects, Biomes, CachedChunkBiomeResolver, CheckerboardColumnBiomeSource, Climate, FeatureSorter, FixedBiomeSource, MobSpawnSettings, MultiNoiseBiomeSource, MultiNoiseBiomeSourceParameterList, MultiNoiseBiomeSourceParameterLists, NoiseBiomeChunk, OverworldBiomeBuilder, TheEndBiomeSource
- **world/level/block** (63): AbstractChestBlock, AbstractSkullBlock, AirBlock, AmethystClusterBlock, BaseCoralPlantBlock, BaseTorchBlock, CaveVinesPlantBlock, ColoredFallingBlock, CrossCollisionBlock, CryingObsidianBlock, DirectionalBlock, DropExperienceEntityBlock, FaceAttachedHorizontalDirectionalBlock, FallingParticlesLeavesBlock, FireflyBushBlock, FlowerBedBlock, GrowingPlantBlock, GrowingPlantBodyBlock, GrowingPlantHeadBlock, HalfTransparentBlock, HangingMossBlock, HeavyCoreBlock, HorizontalDirectionalBlock, InfestedRotatedPillarBlock, KelpPlantBlock, MangroveLeavesBlock, MossyCarpetBlock, MushroomBlock, NetherFungusBlock, NetherRootsBlock, NetherVines, PiglinWallSkullBlock, PipeBlock, PlayerHeadBlock, PlayerWallHeadBlock, PoweredBlock, RedStoneOreBlock, RodBlock, RotatedPillarBlock, SandBlock, ShortDryGrassBlock, StainedGlassBlock, StainedGlassPaneBlock, TallDryGrassBlock, TallGrassBlock, TintedParticleLeavesBlock, TransparentBlock, TwistingVinesPlantBlock, UntintedParticleLeavesBlock, VegetationBlock, WallTorchBlock, WaterloggedTransparentBlock, WeatheringCopperBarsBlock, WeatheringCopperBulbBlock, WeatheringCopperChestBlock, WeatheringCopperFullBlock, WeatheringCopperGolemStatueBlock, WeatheringLanternBlock, WeatheringLightningRodBlock, WebBlock, WeepingVinesPlantBlock, WitherWallSkullBlock, WoolCarpetBlock
- **world/level/block/entity** (7): BannerPatternLayers, BannerPatterns, BeaconBeamOwner, BlockEntityTypeIds, ChestLidController, DecoratedPotPatterns, TheEndPortalBlockEntity
- **world/level/block/entity/trialspawner** (1): TrialSpawnerConfigs
- **world/level/block/entity/vault** (1): VaultClientData
- **world/level/block/sounds** (4): AmbientDesertBlockSoundsPlayer, AmbientIceBlockSoundsPlayer, AmbientIceCrystalBlockSoundsPlayer, BlockSoundSets
- **world/level/block/state** (3): SolidDebugger, StateDefinition, StateHolder
- **world/level/block/state/pattern** (2): BlockInWorld, BlockPatternBuilder
- **world/level/block/state/predicate** (1): BlockStatePredicate
- **world/level/block/state/properties** (5): BlockStateProperties, BooleanProperty, EnumProperty, IntegerProperty, Property
- **world/level/blockscan** (5): BlockMatcher, BlockScanUtils, BoxBlockMatcher, FilteredSectionCache, OrderedBlockMatcher
- **world/level/chunk** (18): BulkSectionAccess, CarvingMask, ChunkAccess, ChunkGenerators, ChunkSource, DataLayer, EmptyLevelChunk, GlobalPalette, HashMapPalette, ImposterProtoChunk, LevelChunkSection, LinearPalette, MissingPaletteEntryException, PalettedContainer, ProtoChunk, SingleValuePalette, Strategy, UpgradeData
- **world/level/chunk/status** (5): ChunkDependencies, ChunkPyramid, ChunkStatus, ChunkStatusTasks, ChunkStep
- **world/level/chunk/storage** (10): EntityStorage, IOWorker, RecreatingSimpleRegionStorage, RegionBitmap, RegionFile, RegionFileStorage, RegionFileVersion, SectionStorage, SerializableChunkData, SimpleRegionStorage
- **world/level/dimension** (2): BuiltinDimensionTypes, DimensionDefaults
- **world/level/entity** (8): ChunkEntities, EntityLookup, EntitySection, EntitySectionStorage, EntityTickList, LevelEntityGetterAdapter, PersistentEntitySectionManager, TransientEntitySectionManager
- **world/level/gameevent** (4): BlockPositionSource, DynamicGameEventListener, EntityPositionSource, EuclideanGameEventListenerRegistry
- **world/level/gamerules** (2): GameRule, GameRuleMap
- **world/level/levelgen** (25): Aquifer, Beardifier, ChunkTerrainBuilder, Column, DebugLevelSource, Density, GenerationStep, GeodeCrackSettings, GeodeLayerSettings, LegacyRandomSource, MarsagliaPolarGaussian, NoiseChunk, NoiseColumn, NoiseRouterData, NoiseSpawnFinder, Noises, RandomState, RetroGen, SingleThreadedRandomSource, SurfaceExtensions, ThreadSafeLegacyRandomSource, WorldGenSettings, WorldOptions, Xoroshiro128PlusPlus, XoroshiroRandomSource
- **world/level/levelgen/blending** (2): Blender, BlendingData
- **world/level/levelgen/blockpredicates** (15): AllOfPredicate, AnyOfPredicate, CombiningPredicate, HasSturdyFacePredicate, InsideWorldBoundsPredicate, MatchingBiomesPredicate, MatchingBlockTagPredicate, MatchingBlocksPredicate, MatchingFluidsPredicate, NotPredicate, ReplaceablePredicate, SolidPredicate, StateTestingPredicate, TrueBlockPredicate, WouldSurvivePredicate
- **world/level/levelgen/densityfunction** (6): DensityBuffer, DensityBufferPool, DensityFunctionCompiler, DensityFunctions, SamplerContext, ScopedDensityBuffer
- **world/level/levelgen/densityfunction/op** (1): SplineFunction
- **world/level/levelgen/densityfunction/op/upscale** (1): Upscaler
- **world/level/levelgen/feature** (10): AbstractOreFeature, FallenTreeFeature, FeatureCountTracker, LargeSpeleothemFeature, OreFeature, ScatteredOreFeature, SpeleothemUtils, TreeFeature, VegetationPatchFeature, WaterloggedVegetationPatchFeature
- **world/level/levelgen/feature/featuresize** (4): FeatureSize, FeatureSizeType, ThreeLayersFeatureSize, TwoLayersFeatureSize
- **world/level/levelgen/feature/foliageplacers** (14): AcaciaFoliagePlacer, BlobFoliagePlacer, BushFoliagePlacer, CherryFoliagePlacer, DarkOakFoliagePlacer, FancyFoliagePlacer, FoliagePlacer, FoliagePlacerType, MegaJungleFoliagePlacer, MegaPineFoliagePlacer, PineFoliagePlacer, PoplarFoliagePlacer, RandomSpreadFoliagePlacer, SpruceFoliagePlacer
- **world/level/levelgen/feature/rootplacers** (3): MangroveRootPlacer, RootPlacer, RootPlacerType
- **world/level/levelgen/feature/stateproviders** (6): DualNoiseProvider, NoiseBasedStateProvider, NoiseProvider, NoiseThresholdProvider, RandomizedIntStateProvider, RuleBasedStateProvider
- **world/level/levelgen/feature/treedecorators** (13): AlterGroundDecorator, AttachedToLeavesDecorator, AttachedToLogsDecorator, BeehiveDecorator, CocoaDecorator, CreakingHeartDecorator, LeaveVineDecorator, PaleMossDecorator, PlaceOnGroundDecorator, ShelfMushroomDecorator, TreeDecorator, TreeDecoratorType, TrunkVineDecorator
- **world/level/levelgen/feature/trunkplacers** (12): BendingTrunkPlacer, CherryTrunkPlacer, DarkOakTrunkPlacer, FancyTrunkPlacer, ForkingTrunkPlacer, GiantTrunkPlacer, MegaJungleTrunkPlacer, PoplarTrunkPlacer, StraightTrunkPlacer, TrunkPlacer, TrunkPlacerType, UpwardsBranchingTrunkPlacer
- **world/level/levelgen/flat** (2): FlatLayerInfo, FlatLevelGeneratorPresets
- **world/level/levelgen/heightproviders** (7): BiasedToBottomHeight, ConstantHeight, HeightProvider, TrapezoidHeight, UniformHeight, VeryBiasedToBottomHeight, WeightedListHeight
- **world/level/levelgen/material** (3): MaterialRuleContext, MaterialRules, MaterialSystem
- **world/level/levelgen/placement** (3): BiomeFilter, FeaturePlacer, InSquarePlacement
- **world/level/levelgen/presets** (2): WorldPreset, WorldPresets
- **world/level/levelgen/structure** (6): PoolElementStructurePiece, ScatteredFeaturePiece, SinglePieceStructure, StructureCheck, StructurePiece, TemplateStructurePiece
- **world/level/levelgen/structure/pieces** (1): StructurePiecesBuilder
- **world/level/levelgen/structure/placement** (4): AbstractSpreadingStructurePlacement, ConcentricRingsStructurePlacement, DimensionOriginStructurePlacement, RandomSpreadStructurePlacement
- **world/level/levelgen/structure/pools** (8): EmptyPoolElement, FeaturePoolElement, JigsawJunction, LegacySinglePoolElement, ListPoolElement, SinglePoolElement, StructurePoolElement, StructureTemplatePool
- **world/level/levelgen/structure/pools/alias** (1): PoolAliasBindings
- **world/level/levelgen/structure/structures** (30): BuriedTreasurePieces, BuriedTreasureStructure, DesertPyramidPiece, DesertPyramidStructure, EndCityPieces, EndCityStructure, IglooPieces, IglooStructure, JigsawStructure, JungleTemplePiece, JungleTempleStructure, MineshaftPieces, MineshaftStructure, NetherFortressPieces, NetherFossilPieces, NetherFossilStructure, OceanMonumentPieces, OceanMonumentStructure, OceanRuinPieces, OceanRuinStructure, RuinedPortalPiece, RuinedPortalStructure, ShipwreckPieces, ShipwreckStructure, StrongholdPieces, StrongholdStructure, SwampHutPiece, SwampHutStructure, WoodlandMansionPieces, WoodlandMansionStructure
- **world/level/levelgen/structure/templatesystem** (20): AxisAlignedLinearPosTest, BlackstoneReplaceProcessor, BlockAgeProcessor, BlockIgnoreProcessor, BlockRotProcessor, CappedProcessor, GravityProcessor, JigsawReplacementProcessor, LavaSubmergedBlockProcessor, LinearPosTest, NopProcessor, PosAlwaysTrueTest, PosRuleTest, ProcessorRule, RuleProcessor, RuleTestTypes, StructurePlaceSettings, StructureProcessorList, StructureProcessorTypes, StructureTemplateManager
- **world/level/levelgen/structure/templatesystem/loader** (4): DirectoryTemplateSource, ResourceManagerTemplateSource, TemplatePathFactory, TemplateSource
- **world/level/levelgen/structure/templatesystem/rule/blockentity** (3): AppendLoot, AppendStatic, Passthrough
- **world/level/levelgen/synth** (8): GradientNoise, LegacyFbmInitializer, NoiseStack, NoiseUtils, NormalNoise, PerlinNoise, SimplexNoise, SmearedPerlinNoise
- **world/level/lighting** (12): BlockLightEngine, BlockLightSectionStorage, ChunkSkyLightSources, DataLayerStorageMap, DynamicGraphMinFixedPoint, LayerLightSectionStorage, LevelLightEngine, LeveledPriorityQueue, LightEngine, SkyLightEngine, SkyLightSectionStorage, SpatialLongSet
- **world/level/material** (1): FluidIds
- **world/level/portal** (2): PortalForcer, PortalShape
- **world/level/redstone** (4): ExperimentalRedstoneUtils, ExperimentalRedstoneWireEvaluator, InstantNeighborUpdater, Orientation
- **world/level/saveddata** (3): SavedData, WanderingTraderData, WeatherData
- **world/level/saveddata/maps** (2): MapDecorationTypes, MapIndex
- **world/level/storage** (12): CommandStorage, DerivedLevelData, FileNameDateFormatter, LevelStorageException, LevelStorageSource, LevelSummary, LevelVersion, PrimaryLevelData, SavedDataStorage, TagValueInput, TagValueOutput, ValueInputContextHelper
- **world/level/storage/loot** (7): FloatRangePredicate, IntLimit, IntRangePredicate, LootParams, LootPool, ValidationContext, ValidationContextSource
- **world/level/storage/loot/entries** (14): AlternativesEntry, CompositeEntryBase, DynamicLoot, EmptyLootItem, EntryGroup, ExpandableContainerBase, LootPoolEntries, LootPoolEntryContainer, NestedLootTable, SequentialEntry, SingleEntryContainerBase, SlotLoot, TagEntry, UniformContainerBase
- **world/level/storage/loot/functions** (9): ApplyBonusCount, ApplyExplosionDecay, EnchantedCountIncreaseFunction, LimitCount, LootItemConditionalFunction, LootItemFunctions, SequenceFunction, SetItemCountFunction, SetStewEffectFunction
- **world/level/storage/loot/parameters** (2): LootContextParamSets, LootContextParams
- **world/level/storage/loot/predicates** (8): AllOfCondition, AnyOfCondition, CompositeLootItemCondition, ExplosionCondition, LootItemConditionTypes, LootItemKilledByPlayerCondition, LootPredicates, WeatherCheck
- **world/level/storage/loot/providers/nbt** (2): ContextNbtProvider, NbtProviders
- **world/level/storage/loot/providers/number/floats** (1): ContextFloatProviderTypes
- **world/level/storage/loot/providers/number/ints** (1): ContextIntProviderTypes
- **world/level/storage/loot/providers/score** (1): ScoreboardNameProviders
- **world/level/validation** (3): ContentValidationException, DirectoryValidator, PathAllowList
- **world/phys** (3): EntityHitResult, HitResult, Vec2
- **world/phys/shapes** (14): ArrayVoxelShape, BitSetDiscreteVoxelShape, CubePointRange, CubeVoxelShape, DiscreteCubeMerger, DiscreteVoxelShape, EntityCollisionContext, IdenticalMerger, IndirectMerger, NonOverlappingMerger, OffsetDoubleList, PositionCollisionContext, SliceShape, SubShape
- **world/scores** (2): PlayerScores, Score
- **world/ticks** (4): BlackholeTickAccess, LevelChunkTicks, ProtoChunkTicks, WorldGenTickAccess
- **world/timeline** (1): AttributeTrackSampler
- **world/waypoints** (2): TrackedWaypoint, WaypointStyleAsset
