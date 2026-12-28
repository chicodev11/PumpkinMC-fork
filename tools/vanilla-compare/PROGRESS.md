# 바닐라 대조 진행 현황 (vanilla-compare)

생성: 2026-12-28, `node tools/vanilla-compare/compare.mjs scan <srcs> --top 100000 --none` 결과 (26.4 디컴파일 소스, 4422개 .java 파일).
다시 만들려면 같은 명령을 돌리면 됩니다. 2026-12-17부터는 영역 단위로 메서드마다 직접 대조하고, 끝난 클래스를 `done`으로 기록합니다 (도구는 순서만 정함).
checked.txt의 해시는 IntelliJ 2026.2 java-decompiler로 디컴파일한 `srcs4` 기준입니다 (2026-12-24에 Vineflower 기준에서 바꿈. 다른 디컴파일러로는 해시가 달라 전부 다시 목록에 뜹니다).
도구 기준: 숫자/사운드/파티클/메서드 이름이 Rust 쪽에 없으면 차이 후보로 잡습니다. 클라이언트 전용 코드도 잡히고, 숫자가 맞는데 로직이 틀린 경우는 못 잡습니다.

## 요약

| 구분 | 개수 | 뜻 |
|---|---|---|
| 대조 완료 (checked.txt) | 698 | 메서드 단위로 바닐라와 비교하고 고친 클래스. 바닐라가 바뀌면 다시 목록에 뜸 |
| 차이 후보 있음 (안 함) | 203 | Rust 대응 파일은 있는데 도구가 빠진 값/메서드를 찾은 클래스 |
| Rust 대응 없음 | 1627 | 이름으로 대응 파일을 못 찾음. 미구현이거나, 이름이 달라서 못 찾았거나, 클라이언트/데이터/코덱 전용 |
| 나머지 | 1894 | 도구 기준 차이 없음, 또는 interface/enum/record라 스캔 대상 아님 |

참고: checked.txt는 2026-12-16부터 기록. 그 전의 대조 작업(26.4 포트에서 바뀐 서버 클래스 전부, 2026-12-13/14 "every vanilla difference" 패스, 몹/블록별 포트 등)은 FORK_TODO.md "Done"과 FORK_DONE.md에 있고 여기 "완료" 수에는 안 들어갑니다. 그래서 "차이 후보 있음"에 있어도 예전에 이미 본 클래스일 수 있습니다.

## 대조 완료 (698)

AbsorptionMobEffect, AbstractArrow, AbstractBannerBlock, AbstractBedBlock, AbstractBoat, AbstractCandleBlock, AbstractCauldronBlock, AbstractChestBoat, AbstractChestedHorse, AbstractContainerMenu, AbstractCow, AbstractCubeMob, AbstractDragonPhaseInstance, AbstractDragonSittingPhase, AbstractFish, AbstractFurnaceBlock, AbstractFurnaceBlockEntity, AbstractHorse, AbstractHurtingProjectile, AbstractMinecart, AbstractMinecartContainer, AbstractMountInventoryMenu, AbstractNautilus, AbstractPiglin, AbstractSkeleton, AbstractSkullBlock, AbstractThrownPotion, AbstractVillager, AbstractWindCharge, AdvancementVisibilityEvaluator, Allay, AllayAi, AngerManagement, Animal, AnimalPanic, AreaEffectCloud, Armadillo, ArmadilloAi, ArmorStand, Arrow, AssignProfessionFromJobSite, Axolotl, BadOmenMobEffect, BambooSaplingBlock, BambooStalkBlock, BanIpCommands, BanListCommands, BanPlayerCommands, BannerBlock, BannerBlockEntity, BarrelBlockEntity, BarrierBlock, BaseCommandBlock, BaseContainerBlockEntity, BaseCoralFanBlock, BaseCoralPlantTypeBlock, BaseCoralWallFanBlock, BaseEntityBlock, BaseFireBlock, BasePressurePlateBlock, BaseRailBlock, BaseSpawner, BaseTorchBlock, Bat, BeaconBlockEntity, BeaconMenu, BedBlock, Bee, BeehiveBlock, BeehiveBlockEntity, Behavior, BehaviorUtils, BellBlock, BellBlockEntity, BigDripleafBlock, BigDripleafStemBlock, BlastFurnaceBlock, Blaze, BlockAttachedEntity, BlockEntityType, BlockItem, BlockSetType, Boat, BoatItem, Bogged, BoneMealItem, BossBarCommands, BottleItem, BreakDoorGoal, BreedGoal, Breeze, BreezeWindCharge, BrewingStandBlockEntity, BrewingStandMenu, BrittleIceBlock, BrushItem, BrushableBlock, BrushableBlockEntity, BubbleColumnBlock, BucketItem, BuddingAmethystBlock, BundleContents, BundleItem, BuriedTreasurePieces, BuriedTreasureStructure, ButtonBlock, CactusBlock, CakeBlock, CalibratedSculkSensorBlock, CalibratedSculkSensorBlockEntity, Camel, CamelAi, CamelHusk, CampfireBlock, CampfireBlockEntity, CandleBlock, CandleCakeBlock, CartographyTableMenu, CarvedPumpkinBlock, Cat, CatSitOnBlockGoal, CauldronBlock, CaveSpider, CaveVinesPlantBlock, CeilingHangingSignBlock, CelebrateVillagersSurvivedRaid, ChargeAttack, ChestBlock, ChestBlockEntity, ChestBoat, ChestRaft, Chicken, ChiseledBookShelfBlock, ChiseledBookShelfBlockEntity, ChorusFlowerBlock, ChorusPlantBlock, ChunkMap, ClearInventoryCommands, ClientDebugInfo, CommandBlock, CommandBlockEntity, CommandResponseTracker, ComparatorBlock, ComposterBlock, ConduitBlockEntity, ConstructBeaconTrigger, ContainerEntity, ContainerOpenersCounter, ConversionTracker, ConversionType, CopperBulbBlock, CopperGolem, CopperGolemAi, CopperGolemStatueBlock, CopperGolemStatueBlockEntity, CoralBlock, CoralFanBlock, CoralPlantBlock, CoralWallFanBlock, Cow, CrackingIceBlock, CrafterBlock, CrafterBlockEntity, CrafterMenu, Creaking, CreakingHeartBlock, CreakingHeartBlockEntity, Creeper, CropBlock, CrossCollisionBlock, CrossbowAttack, CrossbowAttackMob, CrossbowItem, Cushion, DataPackCommand, DaylightDetectorBlock, DeOpCommands, DebugStickItem, DecoratedPotBlock, DecoratedPotBlockEntity, DefaultGameModeCommands, DefaultRedstoneWireEvaluator, DetectorRailBlock, DiodeBlock, DismountHelper, DispenserBlock, DispenserBlockEntity, Display, DisplayInfo, Dolphin, DolphinJumpGoal, Donkey, DoorBlock, DoublePlantBlock, DragonChargePlayerPhase, DragonDeathPhase, DragonEggBlock, DragonFireball, DragonFlightHistory, DragonHoldingPatternPhase, DragonHoverPhase, DragonLandingApproachPhase, DragonLandingPhase, DragonPhaseInstance, DragonRespawnStage, DragonSittingAttackingPhase, DragonSittingFlamingPhase, DragonSittingScanningPhase, DragonStrafePlayerPhase, DragonTakeoffPhase, DriedGhastBlock, DropperBlock, Drowned, DyeItem, EatBlockGoal, EffectCommands, EffectsChangedTrigger, ElderGuardian, EnchantingTableBlock, EnchantingTableBlockEntity, EnchantmentMenu, EndCityPieces, EndCityStructure, EndCrystal, EndGatewayBlock, EndGatewayFeature, EndPlatformFeature, EndPodiumFeature, EndPortalBlock, EndPortalFrameBlock, EndSpikeFeature, EnderChestBlockEntity, EnderDragon, EnderDragonFight, EnderDragonPart, EnderDragonPhase, EnderDragonPhaseManager, EnderEyeItem, Enderman, EnderpearlItem, Entity, EntityExactDataComponentsPredicate, EntityFlagsPredicate, EntityFluidInteraction, EntityLocationPredicate, EntitySelector, EntityType, Evoker, EvokerFangs, ExecuteCommand, ExperienceOrb, EyeOfEnder, EyeblossomBlock, FaceAttachedHorizontalDirectionalBlock, FarmlandBlock, FenceGateBlock, FetchProfileCommand, FillBiomeCommand, FilledBucketTrigger, FireBlock, FireChargeItem, Fireball, FireworkRocketEntity, FishingHook, FleeSunGoal, FlintAndSteelItem, FlowerBedBlock, FlowerBlock, FlowerPotBlock, FlowingFluid, Fluid, FollowFlockLeaderGoal, FoodData, ForceLoadCommand, Fox, Frog, FrogAi, FrogspawnBlock, Frostbite, FrostedIceBlock, FunctionCommand, FurnaceBlock, FurnaceRecipeDisplay, GameMasterBlockItem, GameRuleCommand, GateBehavior, Ghast, GiveCommand, GiveGiftToHero, GlowItemFrame, GlowLichenBlock, GlowSquid, GoToTargetLocation, GoalSelector, Goat, GrassBlock, GrowingPlantBlock, GrowingPlantBodyBlock, GrowingPlantHeadBlock, Guardian, HangingEntity, HangingEntityItem, HangingMossBlock, HangingSignBlockEntity, HangingSignItem, HappyGhast, HealOrHarmMobEffect, HeavyCoreBlock, HoneyBlock, HoneycombItem, HopperBlock, HopperBlockEntity, Horse, HungerMobEffect, HurtByTargetGoal, Husk, IceBall, IceBlock, IcicleBlock, IglooPieces, IglooStructure, Illusioner, InfestedBlock, InfestedMobEffect, InkSacItem, InsideBlockEffectApplier, InstantaneousMobEffect, InstrumentItem, Interaction, InventoryMenu, IpBanList, IronBarsBlock, IronGolem, Item, ItemBasedSteering, ItemCooldowns, ItemFrame, ItemUtils, JigsawBlockEntity, JukeboxBlock, JukeboxBlockEntity, JukeboxPlayable, JukeboxSongPlayer, JumpOnBed, KelpPlantBlock, LandOnOwnersShoulderGoal, LargeFireball, LavaCauldronBlock, LavaFluid, LayeredCauldronBlock, LeapAtTargetGoal, LeashFenceKnotEntity, Leashable, LeavesBlock, LecternBlock, LecternBlockEntity, LegacyQueryHandler, LegacySinglePoolElement, LevelChunkTicks, LeverBlock, LightningBolt, LightningRodBlock, LiquidBlock, ListPlayersCommand, LivingEntity, Llama, LlamaFollowCaravanGoal, LlamaSpit, LocateCommand, LongJumpMidJump, LongJumpToPreferredBlock, LongJumpToRandomPos, LongJumpUtil, LookAtPlayerGoal, LootCommand, MaceItem, MagmaBlock, MagmaCube, MangrovePropaguleBlock, MapItem, MerchantMenu, MerchantResultSlot, Minecart, MinecartChest, MinecartCommandBlock, MinecartFurnace, MinecartHopper, MinecartSpawner, MinecartTNT, MineshaftPieces, MineshaftStructure, Mob, MobEffect, MobEffectInstance, MoveThroughVillageGoal, MoveToSkySeeingSpot, MoveToTargetSink, MovingPistonBlock, MudBlock, Mule, MultifaceBlock, MultifaceSpreadeableBlock, MultifaceSpreader, MushroomBlock, MushroomCow, NameTagItem, NaturalSpawner, Nautilus, NearestAttackableTargetGoal, NetherFortressPieces, NetherFossilPieces, NetherFungusBlock, NetherPortalBlock, NetherRootsBlock, NetherVines, NetherWartBlock, NoteBlock, ObserverBlock, Ocelot, OldMinecartBehavior, OminousItemSpawner, OozingMobEffect, Painting, Panda, Parched, PardonIpCommand, Parrot, PathfindToRaidGoal, PathfinderMob, PatrolSpawner, PatrollingMonster, PeriodicEntityTickPredicate, Phantom, PhantomSpawner, Pig, Piglin, PiglinAi, Pillager, PistonBaseBlock, PistonHeadBlock, PistonMovingBlockEntity, PistonStructureResolver, PitcherCropBlock, Player, PlayerAdvancements, PlayerList, PlayerSpawnFinder, PointedDripstoneBlock, PoisonMobEffect, PolarBear, PortalShape, PotentSulfurBlock, PotentSulfurBlockEntity, PotionItem, PowderSnowBlock, PoweredBlock, PoweredRailBlock, PrepareRamNearestTarget, PressurePlateBlock, Projectile, ProjectileUtil, ProjectileWeaponItem, PumpkinBlock, Rabbit, Raft, RaidOmenMobEffect, Raider, RaiderPredicate, RailBlock, RailState, RamTarget, RandomSpreadType, RandomStandGoal, RandomStroll, RandomStrollGoal, RandomizableContainerBlockEntity, RangedCrossbowAttackGoal, RangedZombie, Ravager, RecipeDisplay, RecipeDisplayEntry, RecipeDisplays, RecipeUnlockedTrigger, RedstoneTorchBlock, RedstoneWallTorchBlock, RedstoneWireBlock, RedstoneWireEvaluator, RegenerationMobEffect, RemoveBlockGoal, RepeaterBlock, ResetRaidStatus, ResetUniversalAngerTargetGoal, RespawnAnchorBlock, ResultSlot, ReturnCommand, RodBlock, RotatedPillarBlock, RunAroundLikeCrazyGoal, Salmon, SaplingBlock, SaturationMobEffect, SaveOffCommand, SaveOnCommand, SavedTick, ScaffoldingBlock, SculkBehaviour, SculkBlock, SculkCatalystBlock, SculkCatalystBlockEntity, SculkSensorBlock, SculkSensorBlockEntity, SculkShriekerBlock, SculkShriekerBlockEntity, SculkSpreader, SculkVeinBlock, SeaPickleBlock, SegmentableBlock, ServerBossEvent, ServerChunkCache, ServerCommonPacketListenerImpl, ServerGamePacketListenerImpl, ServerItemCooldowns, ServerLevel, ServerLoginPacketListenerImpl, ServerOpList, ServerOpListEntry, ServerPlayer, ServerPlayerGameMode, SetBlockCommand, SetPlayerIdleTimeoutCommand, SetRaidStatus, SetSpawnCommand, SetWorldSpawnCommand, ShapedCraftingRecipeDisplay, ShapelessCraftingRecipeDisplay, Sheep, SheepColorSpawnRules, ShelfBlock, ShelfBlockEntity, ShipwreckPieces, ShipwreckStructure, ShotCrossbowTrigger, ShoulderRidingEntity, ShufflingList, Shulker, ShulkerBoxBlock, ShulkerBoxBlockEntity, ShulkerBullet, SideChainPartBlock, SignBlock, SignBlockEntity, SignText, SignalGetter, Silverfish, SimpleWaterloggedBlock, SitWhenOrderedToGoal, SkeletonHorse, SkullBlockEntity, SlabBlock, Slime, SlimeBlock, Slot, SlotDisplay, SlotDisplays, SmallDripleafBlock, SmallFireball, SmithingRecipeDisplay, SmokerBlock, Sniffer, SnowGolem, Snowball, SocializeAtBell, SoulFireBlock, SoulSandBlock, SpawnEggItem, SpawnPlacementTypes, SpawnPlacements, SpawnerBlock, SpawnerBlockEntity, SpectralArrow, SpeleothemBlock, SpellcasterIllager, Spider, SpreadPlayersCommand, SpreadingSnowyBlock, Squid, StairBlock, StandardLookControl, StandingAndWallBlockItem, StandingSignBlock, StonecutterRecipeDisplay, StoredUserEntry, StrawBedBlock, Strider, StrollThroughVillageGoal, StrongholdStructure, StructureBlockEntity, StructurePiecesBuilder, SugarCaneBlock, SulfurCube, SulfurSpikeBlock, SummonCommand, SwampHutStructure, SweetBerryBushBlock, SwellGoal, Tadpole, TadpoleAi, TallFlowerBlock, TallGrassBlock, TallSeagrassBlock, TamableAnimal, TargetBlock, TeamMsgCommand, TellRawCommand, TestBlock, TestBlockEntity, TheEndGatewayBlockEntity, ThrowableBallProjectile, ThrowableItemProjectile, ThrowableProjectile, ThrownEgg, ThrownEnderpearl, ThrownExperienceBottle, ThrownLingeringPotion, ThrownSplashPotion, ThrownTrident, TickCommand, TimeCommand, TintedGlassBlock, TntBlock, TorchflowerCropBlock, TraderLlama, TransportItemsBetweenContainers, TrapDoorBlock, TrappedChestBlockEntity, TreeGrower, TrialSpawner, TrialSpawnerBlockEntity, TrialSpawnerState, TrialSpawnerStateData, TridentItem, TriggerGate, TripWireBlock, TripWireHookBlock, TropicalFish, Turtle, TurtleEggBlock, TwistingVinesPlantBlock, UsedTotemTrigger, UserBanList, UserWhiteList, VaultBlockEntity, VaultConfig, VaultServerData, VaultSharedData, VaultState, VegetationBlock, VehicleEntity, Vex, VibrationSelector, VibrationSystem, VillageSiege, Villager, VillagerGoalPackages, VillagerMakeLove, Vindicator, VineBlock, WallBannerBlock, WallBlock, WallHangingSignBlock, WallSignBlock, WallTorchBlock, WanderingTrader, WanderingTraderSpawner, Warden, WaterFluid, WaterloggedTransparentBlock, WaypointCommand, WeavingMobEffect, WebBlock, WeepingVinesPlantBlock, WeightedPressurePlateBlock, WindCharge, WindChargeItem, WindChargedMobEffect, Witch, WitherBoss, WitherMobEffect, WitherRoseBlock, WitherSkeleton, WitherSkull, Wolf, WoodType, WoodlandMansionPieces, WorldBorderCommand, WrappedGoal, Zombie, ZombieVillager

## 차이 후보 있음, 아직 안 함 (203)

점수 = 빠진 항목 가중치 합(높을수록 먼저 볼 만함). 콜론 뒤는 빠진 것 상위 몇 개.

### server (6)

- [ ] MinecraftServer (73): number 80, number 100000, number 0.8, number 0.19999999, number 300, number 300.0
- [ ] ServerScoreboard (18): onScoreChanged, onPlayerRemoved, onPlayerScoreRemoved, setDisplayObjective, addPlayerToTeam, removePlayerFromTeam
- [ ] Main (7): number 1000, createNewWorldData, writePidFile, loadOrCreateConfig, forceUpgrade
- [ ] ServerFunctionLibrary (2): close, readLines
- [ ] ServerFunctionManager (1): executeTagFunctions
- [ ] ServerTickRateManager (1): checkShouldSprintThisTick

### util (6)

- [ ] Mth (71): number 10430.378350470453, number 65535, number 16384.0, number 256.0, number 125613361, number 27
- [ ] Util (43): number 1000.0, number 2147483639, number 2147483647, makeExecutor, onTermination, getMaxThreads
- [ ] ExtraCodecs (21): hexColor, intervalCodec, orElsePartial, idResolverCodec, orCompressed, overrideLifecycle
- [ ] FileUtil (12): number 255, number 47, sanitizeName, findAvailableName, isPathPortable, decomposePath
- [ ] StringUtil (9): number 256, number 167, formatTickDuration, lineCount, filterText
- [ ] BlockUtil (4): getTopConnectedBlock, packDifferenceInPosition, checkDifferenceInBounds, unpackDifferenceInPosition

### world/level/levelgen (4)

- [ ] RandomSupport (58): number 30, number 4658895280553007687, number 27, number 7723592293110705685, number 31, number 7640891576956012809
- [ ] WorldgenRandom (23): number 10000, number 341873128712, number 132897987541, number 4987142, number 5947611, number 4392871
- [ ] NoiseBasedChunkGenerator (14): number 54, number 7, createFluidPicker, createNoiseChunk, chunkSamplerFields, getOrigin
- [ ] Heightmap (3): primeHeightmaps, update, setRawData

### world/level/storage/loot/providers/number/ints (1)

- [ ] ContextIntProviders (50): number 30, number 65, number 85, number 100, number 67, number 150

### world/level/biome (2)

- [ ] Biome (47): number 17, number 8.0, number 0.05, number 40.0, number 1024, number 10
- [ ] BiomeManager (11): number 24, number 1024, number 1024.0, getFiddledDistance, prepareFiddleSeed

### world/level/block/state (1)

- [ ] BlockBehaviour (29): number 0.25, number 0.2, number 8, number 4, number 0.7291666666666666, number 512

### world/item (4)

- [ ] ItemStack (27): number 31, validateStrict, createOptionalStreamCodec, validatedStreamCodec, validateComponents, validateContainedItemSizes
- [ ] Items (1): registerItem
- [ ] ScaffoldingBlockItem (1): updatePlacementContext
- [ ] ShieldItem (1): getName

### core (5)

- [ ] SectionPos (26): number 15, number 42, number 44, number 22, number 1048576, number 4194303
- [ ] BlockPos (8): asLong, clampLocationWithin, randomBetweenClosed, computeNext, manhattanOrdered, neighborColumn
- [ ] UUIDUtil (4): number 4294967295, readUUID
- [ ] Vec3i (4): distToCenterSqr, distToLowCornerSqr, distManhattan, distChessboard
- [ ] HolderSet (1): emptyNamed

### server/dedicated (2)

- [ ] DedicatedServer (24): number 1024, number 512, number 1.0E9, number 5000, readCodeOfConducts, initServer
- [ ] ServerWatchdog (4): number 10000, createWatchdogCrashReport

### world/level/chunk (3)

- [ ] LevelChunk (24): number 256, number 512, setUnsavedListener, markUnsaved, getListenerRegistry, getFluidState
- [ ] ChunkGeneratorStructureState (23): number 4, number 6, number 2.5, number 8, number 112, number 1000.0
- [ ] ChunkGenerator (11): createNoiseBiomes, doCreateNoiseBiomes, createBiomes, getNearestGeneratedStructure, getStructureGeneratingAt, applyBiomeDecoration

### world/level/levelgen/structure (3)

- [ ] Structure (22): number 12, number 3, number 4, number 5, generate, onTopOfChunkCenterWithoutBiomeCheck
- [ ] BoundingBox (8): orientBox, intersectingChunks, encapsulatingPositions, encapsulatingBoxes, encapsulate, forAllCorners
- [ ] StructureStart (2): placeInChunk, createTag

### world/level/levelgen/structure/templatesystem (1)

- [ ] StructureTemplate (20): number 820, number 16, createFromWorld, fillFromWorld, buildInfoList, getJigsaws

### world/item/equipment (1)

- [ ] Equippable (16): SoundEvents.LLAMA_SWAG, SoundEvents.LLAMA_CARPET_UNEQUIP, SoundEvents.SADDLE_UNEQUIP, SoundEvents.HARNESS_EQUIP, SoundEvents.HARNESS_UNEQUIP, equipOnTarget

### world/level/block/entity (2)

- [ ] TestInstanceBlockEntity (14): number 818, getTestHolder, setChanged, saveAdditional, getBeamSections, getTransformedSize
- [ ] BlockEntity (5): validateBlockState, getPosFromTag, saveMetadata, fillCrashReportCategory, BlockEntityPathElement

### server/level (2)

- [ ] WorldGenRegion (13): number 3, getFluidState, getBlockEntity, warnIfReadOutsideWriteZone, findBlocksIn, ensureCanWrite
- [ ] ChunkHolder (7): addSendDependency, addSaveDependency, blockChanged, sectionLightChanged, broadcastChanges, scheduleFullChunkPromotion

### world/ticks (1)

- [ ] LevelTicks (13): addContainer, removeContainer, collectTicks, sortContainersToTick, drainContainers, rescheduleLeftoverContainers

### server/rcon/thread (1)

- [ ] RconClient (13): number 10, number 4, number 3, number 1248, closeSocket

### world/entity/player (2)

- [ ] Inventory (13): getFreeSlot, addAndPickItem, pickSlot, findSlotMatchingItem, findSlotMatchingCraftingIngredient, getSuitableHotbarSlot
- [ ] StackedContents (8): getUniqueAvailableIngredientItems, anyIngredientMatches, getResultUpperBound, setInitialConnections, findNewItemAssignmentPath, getConnectionIndex

### world/phys/shapes (4)

- [ ] Shapes (13): number 1.0000001, number 256, findBits, joinUnoptimized, joinIsNotEmpty, blockOccludes
- [ ] VoxelShape (8): number 0.9999999, forAllBoxes, getFaceShape, calculateFace, isCubeLike, collideX
- [ ] DiscreteVoxelShape (5): fixupCoordinate, isFullWide, firstFull, forAllAxisEdges, forAllAxisFaces
- [ ] MinecartCollisionContext (1): setupContext

### world/level (5)

- [ ] Level (12): number 34, number 1013904223, guardEntityTick, loadedAndEntityCanStandOnFace, getWorldBorderAdjustedRespawnData, hasEntities
- [ ] TicketStorage (10): fromPacked, packTickets, forEachTicket, activateAllDeactivatedTickets, shouldKeepDimensionActive, getLowestTicket
- [ ] StructureManager (4): forWorldGenRegion, startsForStructure, fillStartsForStructure, matching
- [ ] ServerExplosion (3): getSeenPercent, canTriggerBlocks, tryMerge
- [ ] BlockCollisions (2): getChunk, computeNext

### world/entity/ai/control (4)

- [ ] SmoothSwimmingMoveControl (12): number 2.5000003E-7, number 180, number 1.0E-5, number 50.0
- [ ] FlyingMoveControl (9): number 2.5000003E-7, number 180, number 1.0E-5
- [ ] MoveControl (7): number 180, number 2.5000003E-7, isWalkable
- [ ] BodyRotationControl (3): number 2.5000003E-7

### commands (2)

- [ ] CommandSourceStack (11): number 180, getEntityOrException, getPlayerOrException, shouldFilterMessageTo, sendChatMessage, sendSuccess
- [ ] Commands (5): registerVanillaCommands, finishParsing, createValidator, validateParseResults, getParseException

### server/jsonrpc (2)

- [ ] Connection (11): number 5000, exceptionCaught, channelRead0, handleBatchRequest, sendRequest, handleIncomingRequest
- [ ] ManagementServer (5): number 65536, scheduleHeartbeat, initChannel

### world/attribute (2)

- [ ] EnvironmentAttributeSystem (11): bakeLayerSampler, addDynamicLayers, describeModifier, kindName, addConstantLayer, addConstantEntry
- [ ] WeatherAttributes (1): addBuiltinLayers

### commands/arguments/selector (1)

- [ ] EntitySelectorParser (11): number 359.0, getSelector, createAabb, finalizePredicates, createRotationPredicate, shouldInvertValue

### world/entity/ai (1)

- [ ] Brain (11): accept, getMemorySlot, eraseMemory, setMemoryInternal, checkMemory, getRunningBehaviors

### world/item/enchantment (3)

- [ ] Enchantment (11): number 1024, number 255, getSlotItems, getFullname, isImmuneToDamage, modifyUnfilteredValue
- [ ] EnchantmentHelper (6): runIterationOnEquipment, doPostAttackEffectsWithItemSourceOnBreak, getHighestLevel, getRandomItemWith, getEnchantmentCost, isEnchantmentCompatible
- [ ] ItemEnchantments (2): addToTooltip, getTagOrEmpty

### world/entity/ai/village/poi (1)

- [ ] PoiManager (11): number 16, number 6, getInSquare, take, checkConsistencyWithBlocks, updateFromSection

### world (5)

- [ ] SimpleContainer (10): removeItem, removeItemType, canAddItem, removeItemNoUpdate, fillStackedContents, moveItemToEmptySlots
- [ ] Containers (3): number 0.05
- [ ] DifficultyInstance (2): getSpecialMultiplier, calculateDifficulty
- [ ] CompoundContainer (1): setItem
- [ ] Container (1): countItem

### world/entity/vehicle/minecart (1)

- [ ] NewMinecartBehavior (10): number 20.0, number 0.997, number 0.975, getCurrentLerpStep

### world/level/levelgen/structure/structures (1)

- [ ] NetherFortressStructure (10): number 64, number 48, number 70, generatePieces

### server/packs (1)

- [ ] FilePackResources (9): number 47, getNamespaces, extractNamespace, listResources, getOrCreateZipFile, close

### world/phys (4)

- [ ] AABB (9): number 1.0E-7, inflate, minmax, getDirection, clipPoint, collidedAlongVector
- [ ] Vec3 (4): distanceToSqr, zRot, directionFromRotation, align
- [ ] Vec2 (3): number 1.0E-4
- [ ] BlockHitResult (2): decode, encode

### world/scores (3)

- [ ] Scoreboard (9): setLocked, listPlayerScores, resetAllPlayerScores, resetSinglePlayerScore, addPlayerTeam, removePlayerTeam
- [ ] PlayerTeam (2): setDisplayName, packOptions
- [ ] ScoreboardSaveData (1): setData

### world/effect (1)

- [ ] MobEffectUtil (8): MobEffects.HASTE, MobEffects.BREATH_OF_THE_NAUTILUS, formatDuration, getDigSpeedAmplification

### world/entity/ai/behavior/declarative (1)

- [ ] BehaviorBuilder (8): create, getRequiredMemories, lift1, tryTrigger, map, ap2

### server/bossevents (1)

- [ ] CustomBossEvent (7): number 100, addPlayer, removePlayer, removeAllPlayers, onPlayerConnect

### world/timeline (1)

- [ ] Timeline (7): validateRegistry, validateInternal, getPeriodCount, registerTimeMarkers, createTrackSampler, TimeMarkerInfo

### world/item/component (4)

- [ ] ItemContainerContents (7): fromSlots, findLastNonEmptySlot, asSlots, createStackFromSlot, copyInto, asMutable
- [ ] Consumable (5): number 0.21875, startConsuming, canConsume
- [ ] TypedEntityData (5): decode, encode, asNbtOps, stripId, addToTooltip
- [ ] CustomData (1): update

### world/item/crafting (8)

- [ ] RecipeManager (7): finalizeRecipeLoading, listDisplaysForRecipe, createCheck, getRecipeFor, unpackRecipeInfo, forSingleInput
- [ ] TransmuteRecipe (5): number 8, assemble, createPlacementInfo
- [ ] ImbueRecipe (4): number 9, assemble
- [ ] ShapedRecipePattern (4): unpack, firstNonEmpty, lastNonEmpty, matches
- [ ] AbstractCookingRecipe (2): cookingStreamCodec, CookingBookInfo
- [ ] DyeRecipe (2): matches, assemble
- [ ] PlacementInfo (2): createFromOptionals, create
- [ ] Ingredient (1): displayForSingleItem

### world/entity/ai/attributes (4)

- [ ] AttributeInstance (7): setBaseValue, addModifier, addOrUpdateTransientModifier, addPermanentModifiers, removeModifiers, getValue
- [ ] AttributeMap (7): onAttributeModified, addTransientAttributeModifiers, removeAttributeModifiers, assignAllValues, assignBaseValues, assignPermanentModifiers
- [ ] AttributeSupplier (3): getAttributeInstance, getModifierValue, createInstance
- [ ] Attribute (1): getStyle

### world/level/border (1)

- [ ] WorldBorder (6): number 5.9999968E7, setSafeZone, setWarningBlocks, updateBox

### world/entity/ai/sensing (4)

- [ ] NearestBedSensor (6): number 20, number 48
- [ ] GolemSensor (1): checkForNearbyGolem
- [ ] MobSensor (1): checkForMobsNearby
- [ ] Sensor (1): updateTargetingConditionRanges

### world/level/saveddata/maps (1)

- [ ] MapItemSavedData (6): mapMatcher, decorationTypeForPlayerOutsideMap, getHoldingPlayer, addClientSideDecorations, applyToMap, createPatch

### util/random (1)

- [ ] WeightedRandom (5): number 2147483647, getTotalWeight, getWeightedItem

### server/packs/repository (2)

- [ ] PackRepository (5): displayPackList, discoverAvailable, addPack, removePack, rebuildSelected
- [ ] PackDetector (1): detectPackResources

### world/level/portal (1)

- [ ] PortalForcer (5): number 18, findClosestPortalPosition, canHostFrame

### world/level/redstone (1)

- [ ] CollectingNeighborUpdater (5): runUpdates, SimpleNeighborUpdate, FullNeighborUpdate, runNext, forEachUpdatedPos

### world/scores/criteria (1)

- [ ] ObjectiveCriteria (5): number 58, registerForEveryTeamColor, byName

### recipebook (1)

- [ ] ServerPlaceRecipe (4): tryPlaceRecipe, clampToMaxStackSize, calculateAmountToCraft, getAmountOfFreeSlotsInInventory

### advancements/predicates (3)

- [ ] StatePropertiesPredicate (4): checkState, PropertyMatcher, ExactMatcher, RangedMatcher
- [ ] LocationPredicate (1): PositionPredicate
- [ ] MobEffectsPredicate (1): MobEffectInstancePredicate

### core/component (1)

- [ ] BlockTransformer (4): number 11, BlockTransformData

### server/commands (2)

- [ ] ExecuteCommand (4): checkScore, checkIfRegions, checkUnlessRegions, createRelationOperations
- [ ] GameModeCommand (2): logGamemodeChange, setMode

### util/crypto (2)

- [ ] SessionKeyExchange (4): createKeyPair, pickA, pickB, rekeyIfNeeded
- [ ] StreamCryptoUtils (1): getCipher

### world/entity/raid (2)

- [ ] Raids (4): number 200, getId
- [ ] Raid (2): validPlayer, getBannerComponentPatch

### world/level/pathfinder (5)

- [ ] Node (4): number 255, createDebugStreamCodec
- [ ] PathTypeCache (3): number 4095
- [ ] WalkNodeEvaluator (3): getPathTypeStatic, checkNeighbourBlocks, getPathTypeFromState
- [ ] FlyNodeEvaluator (1): iteratePathfindingStartNodeCandidatePositions
- [ ] Path (1): DebugData

### advancements (2)

- [ ] AdvancementProgress (3): getPercent, getProgressText, compareTo
- [ ] Advancement (1): decorateName

### commands/arguments (5)

- [ ] MessageArgument (3): resolveSignedMessage, toComponent, parseText
- [ ] ResourceArgument (3): getResource, getSummonableEntityType, getLearnableRecipe
- [ ] ResourceOrTagArgument (2): getResourceOrTag, parse
- [ ] EntityAnchorArgument (1): parse
- [ ] ResourceOrIdArgument (1): createGrammar

### core/particles (2)

- [ ] SpellParticleOption (3): number 255.0
- [ ] ParticleTypes (1): register

### server/players (1)

- [ ] StoredUserList (3): add, clear, removeExpired

### world/waypoints (1)

- [ ] Waypoint (3): number 13619152

### core/registries/codec (1)

- [ ] HolderSetCodec (3): decode, lookupTag, encode

### server/commands/data (1)

- [ ] BlockDataAccessor (3): number 3

### server/packs/resources (1)

- [ ] MultiPackResourceManager (3): getPackFilterSection, listResources, listResourceStacks

### world/entity/animal (1)

- [ ] AgeableWaterCreature (3): number 300

### world/entity/item (3)

- [ ] PrimedTnt (3): ParticleTypes.SMOKE
- [ ] FallingBlockEntity (2): addAdditionalSaveData, readAdditionalSaveData
- [ ] ItemEntity (1): restoreFrom

### world/item/trading (2)

- [ ] MerchantOffer (3): satisfiedBy, writeToStream, createFromStream
- [ ] VillagerTrade (1): validate

### world/level/block (2)

- [ ] Block (3): popResourceFromFace, getShapeForEachState, ShapePairKey
- [ ] Blocks (1): wallVariant

### world/level/gameevent (2)

- [ ] GameEvent (3): number 16
- [ ] GameEventDispatcher (1): handleGameEventMessagesInQueue

### world/entity/animal/fish (1)

- [ ] WaterAnimal (3): number 300

### world/entity/animal/frog (1)

- [ ] ShootTongue (3): number 3

### world/entity/ai/behavior/warden (1)

- [ ] SonicBoom (3): number 62

### server/waypoints (1)

- [ ] ServerWaypointManager (2): addPlayer, remakeConnections

### world/clock (1)

- [ ] ServerClockManager (2): getInstance, moveToTimeMarker

### advancements/predicates/entity (2)

- [ ] PlayerPredicate (2): AdvancementDonePredicate, AdvancementCriterionsPredicate
- [ ] EntityPredicate (1): combine

### world/entity/ai/gossip (1)

- [ ] GossipContainer (2): getGossipEntries, makeSureValueIsntTooLowOrTooHigh

### world/entity/ai/navigation (2)

- [ ] PathNavigation (2): resetTimeout, advancePath
- [ ] WaterBoundPathNavigation (1): createPathFinder

### world/level/storage/loot/functions (8)

- [ ] CopyCustomDataFunction (2): CopyOperation, apply
- [ ] ListOperation (1): apply
- [ ] SetAttributesFunction (1): updateModifiers
- [ ] SetBookCoverFunction (1): apply
- [ ] SetCustomModelDataFunction (1): apply
- [ ] SetFireworkExplosionFunction (1): apply
- [ ] SetLoreFunction (1): updateLore
- [ ] SetNameFunction (1): createResolver

### world/level/storage/loot/predicates (2)

- [ ] LootItemCondition (2): validateConstantConditions, ConstantConditionEvaluationContext
- [ ] EntityHasScoreCondition (1): hasScore

### advancements/triggers (2)

- [ ] BredAnimalsTrigger (1): validate
- [ ] InventoryChangeTrigger (1): hasItems

### commands/execution (1)

- [ ] ExecutionContext (1): close

### commands/functions (1)

- [ ] MacroFunction (1): substituteAndParse

### core/dispenser (1)

- [ ] DispenseBehavior (1): addToInventoryOrDispense

### world/damagesource (1)

- [ ] DamageSource (1): getLocalizedDeathMessage

### world/entity (1)

- [ ] EntitySelector (1): notRiding

### world/inventory (1)

- [ ] CraftingMenu (1): quickMoveStack

### commands/arguments/blocks (1)

- [ ] BlockInput (1): overwriteWithDefinedProperties

### commands/arguments/item (1)

- [ ] FunctionArgument (1): parse

### commands/execution/tasks (1)

- [ ] BuildContexts (1): traceCommandStart

### world/item/alchemy (1)

- [ ] Potion (1): hasInstantEffects

### world/item/context (1)

- [ ] DirectionalPlaceContext (1): getNearestLookingDirections

### world/level/gamerules (1)

- [ ] GameRules (1): visitGameRuleTypes

### world/entity/ai/memory (1)

- [ ] MemorySlot (1): visit

### world/entity/ai/targeting (1)

- [ ] TargetingConditions (1): copy

### world/entity/animal/wolf (1)

- [ ] WolfVariants (1): bootstrap

### world/entity/monster/creaking (1)

- [ ] CreakingAi (1): isAttackTargetStillValid

### world/entity/monster/hoglin (1)

- [ ] HoglinAi (1): getSoundForActivity

### world/level/storage/loot (3)

- [ ] BuiltInLootTables (1): register
- [ ] LootContext (1): getByName
- [ ] LootTable (1): getRandomItemsRaw

### world/level/block/state/pattern (1)

- [ ] BlockPattern (1): translateAndRotate

### world/level/block/state/properties (1)

- [ ] RotationSegment (1): convertToDirection

## Rust 대응 없음 (1627)

미구현만 있는 게 아닙니다: 다른 이름으로 구현된 것, 클라이언트 전용, 코덱/데이터 클래스가 섞여 있습니다.

- **advancements** (3): AdvancementNode, AdvancementTree, TreeNodePosition
- **advancements/predicates** (7): BlockPredicate, CollectionContentsPredicate, CollectionCountsPredicate, DataComponentMatchers, FluidPredicate, FoodPredicate, LightPredicate
- **advancements/predicates/entity** (2): EntityEquipmentPredicate, EntitySubPredicates
- **advancements/triggers** (6): ChangeDimensionTrigger, ConsumeItemTrigger, ImpossibleTrigger, PlayerTrigger, SpearMobsTrigger, StartRidingTrigger
- **commands** (11): ArgumentUtils, ArgumentVisitor, BrigadierExceptions, CacheableFunction, CommandBox, CommandPermissionLevels, ParseBox, ParserUtils, PlaceholderRegistries, ServerPlayerSuggestionContext, SuggestionBox
- **commands/arguments** (42): AngleArgument, BooleanArgument, BrigadierWrapperArgument, CompoundTagArgument, ContextFloatProviderArgument, ContextIntProviderArgument, DimensionArgument, DoubleArgument, EntityArgument, FeatureArgument, FloatArgument, GameModeArgument, GameProfileArgument, HeightmapTypeArgument, HexColorArgument, IdentifierArgument, IntegerArgument, LongArgument, LootModifierArgument, LootPredicateArgument, LootTableArgument, NbtPathArgument, NbtTagArgument, ObjectiveCriteriaArgument, OperationArgument, ParticleArgument, RangeArgument, ResourceSelectorArgument, ScoreHolderArgument, SerializableArgumentTypes, SlotArgument, SlotsArgument, StringArgument, SwingAnimationArgument, TeamArgument, TeamColorArgument, TemplateMirrorArgument, TemplateRotationArgument, TimeArgument, UuidArgument, ValidatableResourceOrIdArgument, ValidationWrapper
- **commands/arguments/blocks** (3): BlockPredicateArgument, BlockStateArgument, BlockStateParser
- **commands/arguments/coordinates** (6): BlockPosArgument, ColumnPosArgument, RotationArgument, SwizzleArgument, Vec2Argument, Vec3Argument
- **commands/arguments/item** (4): ComponentPredicateParser, ItemArgument, ItemParser, ItemPredicateArgument
- **commands/arguments/selector/options** (3): EntitySelectorOptions, InvertableSetOptionState, SetOnceOptionState
- **commands/execution** (1): CustomCommandExecutor
- **commands/functions** (1): FunctionBuilder
- **commands/suggestions** (7): AskServer, SerializableSuggestionTypes, ServerOnlyCustomSuggestion, SuggestAvailableSounds, SuggestPostEffects, SuggestSummonableEntities, SuggestionProviders
- **core** (14): BlockMath, Cloner, Cursor3D, DefaultedMappedRegistry, Holder, IdMapper, LayeredRegistryAccess, MappedRegistry, NonNullList, PositionAndRotation, QuartPos, RegistryAccess, RegistrySetBuilder, RegistrySynchronization
- **core/cauldron** (2): CauldronInteraction, CauldronInteractions
- **core/component** (9): DataComponentExactPredicate, DataComponentInitializers, DataComponentLookup, DataComponentMap, DataComponentPatch, DataComponentType, DataComponents, PatchedDataComponentMap, Removed
- **core/component/predicates** (3): DataComponentPredicate, DataComponentPredicates, EnchantmentsPredicate
- **core/dispenser** (18): BrushArmadilloDispenseBehavior, ChargeRespawnAnchorDispenseBehavior, ConvertToMudDispenseBehavior, EmptyBucketDispenseBehavior, EquipChestBehavior, EquipSulfurCubeDispenseBehavior, FillBottleDispenseBehavior, FillBucketDispenseBehavior, GrowPlantDispenseBehavior, IgniteDispenseBehavior, PlaceArmorStandDispenseBehavior, PlaceBoatDispenseBehavior, PlaceMinecartDispenseBehavior, ShearDispenseBehavior, SpawnGolemFromCarvedPumpkinDispenseBehavior, SpawnMobDispenseBehavior, SpawnTNTDispenseBehavior, SpawnWitherFromWitherSkeletonSkullDispenseBehavior
- **core/particles** (11): BlockParticleOption, ColorParticleOption, DustColorTransitionOptions, DustParticleOptions, ItemParticleOption, ParticleLimit, ParticleType, ScalableParticleOptionsBase, ShriekParticleOption, SimpleParticleType, VibrationParticleOption
- **core/registries** (5): BootstrapRegistry, BuiltInRegistries, BuiltinRegistryBuilder, ConcurrentHolderGetter, PatchedRegistry
- **core/registries/codec** (3): RegistryCodecs, RegistryFileCodec, RegistryFixedCodec
- **data/worldgen** (25): AbandonedCampStructurePools, AncientCityStructurePieces, AncientCityStructurePools, BastionBridgePools, BastionHoglinStablePools, BastionHousingUnitsPools, BastionPieces, BastionSharedPools, BastionTreasureRoomPools, BiomeDefaultFeatures, DesertVillagePools, DimensionTypes, NoiseData, PillagerOutpostPools, PlainVillagePools, Pools, ProcessorLists, SavannaVillagePools, SnowyVillagePools, Structures, TaigaVillagePools, TerrainProvider, TrailRuinsStructurePools, TrialChambersStructurePools, VillagePools
- **data/worldgen/biome** (4): BiomeData, EndBiomes, NetherBiomes, OverworldBiomes
- **data/worldgen/features** (10): AquaticFeatures, CaveFeatures, EndFeatures, FeatureUtils, MiscOverworldFeatures, NetherFeatures, OreFeatures, PileFeatures, TreeFeatures, VegetationFeatures
- **data/worldgen/material** (5): EndMaterialRules, NetherMaterialRules, OverworldMaterialRules, VanillaMaterialConditions, VanillaMaterialRules
- **data/worldgen/placement** (10): AquaticPlacements, CavePlacements, EndPlacements, MiscOverworldPlacements, NetherPlacements, OrePlacements, PlacementUtils, TreePlacements, VegetationPlacements, VillagePlacements
- **server** (11): Bootstrap, ChainedJsonException, DebugLoggedPrintStream, Eula, LoggedPrintStream, ReloadableServerRegistries, ReloadableServerResources, RunningOnDifferentThreadException, SuppressedExceptionCollector, TickTask, WorldLoader
- **server/bossevents** (1): CustomBossEvents
- **server/chase** (2): ChaseClient, ChaseServer
- **server/commands** (57): AdvancementCommands, AttributeCommand, ChaseCommand, CloneCommands, ComputeCommand, DamageCommand, DebugCommand, DebugConfigCommand, DebugMobSpawningCommand, DebugPathCommand, DialogCommand, DifficultyCommand, EmoteCommands, EnchantCommand, EnvironmentAttributeCommand, ExperienceCommand, FillCommand, HelpCommand, JfrCommand, KickCommand, KillCommand, OpCommand, PardonCommand, ParticleCommand, PerfCommand, PlaceCommand, PlaySoundCommand, PostEffectCommand, PublishCommand, RaidCommand, RandomCommand, RecipeCommand, ReloadCommand, RideCommand, RotateCommand, SaveAllCommand, SayCommand, ScheduleCommand, ScoreboardCommand, SeedCommand, ServerPackCommand, SpawnArmorTrimsCommand, SpectateCommand, StopCommand, StopSoundCommand, StopwatchCommand, SwingCommand, TagCommand, TeamCommand, TeleportCommand, TitleCommand, TransferCommand, TriggerCommand, UnpublishCommand, WardenSpawnTrackerCommand, WeatherCommand, WhitelistCommand
- **server/commands/data** (1): DataCommands
- **server/commands/item** (1): ItemCommands
- **server/dedicated** (4): DedicatedPlayerList, DedicatedServerProperties, DedicatedServerSettings, Settings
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
- **server/level** (17): BlockDestructionProgress, ChunkGenerationTask, ChunkLevel, ChunkLoadCounter, ChunkTaskDispatcher, ChunkTaskPriorityQueue, ChunkTracker, DemoMode, DistanceManager, GenerationChunkHolder, LoadingChunkTracker, PlayerMap, SectionTracker, SimulationChunkTracker, ThreadedLevelLightEngine, ThrottlingChunkTaskDispatcher, Ticket
- **server/level/progress** (2): LevelLoadProgressTracker, LoggingLevelLoadListener
- **server/network** (12): EventLoopGroupHolder, LegacyProtocolUtils, LegacyTextFilter, MemoryServerHandshakePacketListenerImpl, PlayerChunkSender, PlayerSafetyServiceTextFilter, ServerCommandSuggestionsProvider, ServerConfigurationPacketListenerImpl, ServerConnectionListener, ServerHandshakePacketListenerImpl, ServerStatusPacketListenerImpl, ServerTextFilter
- **server/network/config** (5): JoinWorldTask, PrepareSpawnTask, ServerCodeOfConductConfigurationTask, ServerResourcePackConfigurationTask, SynchronizeRegistriesTask
- **server/notifications** (3): EmptyNotificationService, NotificationManager, ServerActivityMonitor
- **server/packs** (6): AbstractPackMetadataResources, FixedPathPackResources, OverlayedPackResources, PathPackResources, VanillaPackResources, VanillaPackResourcesBuilder
- **server/packs/linkfs** (4): LinkFSFileStore, LinkFSPath, LinkFSProvider, LinkFileSystem
- **server/packs/repository** (2): BuiltInPackSource, FolderRepositorySource
- **server/packs/resources** (10): FallbackResourceManager, PreparableReloadListener, ProfiledReloadInstance, ReloadableResourceManager, Resource, ResourceFilterSection, ResourceMetadata, SimpleJsonResourceReloadListener, SimplePreparableReloadListener, SimpleReloadInstance
- **server/permissions** (4): PermissionCheck, PermissionCheckTypes, PermissionSetUnion, PermissionTypes
- **server/players** (5): CachedUserNameToIdResolver, IpBanListEntry, OldUsersConverter, UserBanListEntry, UserWhiteListEntry
- **server/rcon** (2): NetworkDataOutputStream, PktUtils
- **server/rcon/thread** (3): GenericThread, QueryThreadGs4, RconThread
- **sounds** (2): Musics, SoundEvents
- **util** (57): ARGB, AbstractListBuilder, ArrayListDeque, BinaryAnimator, ByIdMap, ClassInstanceMultiMap, ClassTreeIdRegistry, CommonColors, CommonLinks, CompilableString, CrudeIncrementalIntIdentityHashBiMap, CsvOutput, CubicSpline, DelegateDataOutput, DependencySorter, DevUtil, DirectoryLock, DummyFileAttributes, Ease, EasingType, EncoderCache, ExceptionCollector, FastBufferedInputStream, FileSystemUtil, FileZipper, Graph, GsonHelper, HashOps, HttpUtil, IdentifierPattern, Interval, KeyframeTrack, KeyframeTrackSampler, LenientJsonParser, LightCoordsUtil, LinearCongruentialGenerator, MemoryReserve, NativeModuleLister, NullOps, ParticleUtils, PlaceholderLookupProvider, ProblemReporter, SegmentedAnglePrecision, SequencedPriorityIterator, SimpleBitStorage, SingleKeyCache, SmoothDouble, SortedArraySet, SpecialDates, StaticCache2D, StrictJsonParser, StringDecomposer, StringRepresentable, ThreadingDetector, TickThrottler, TriBool, ZeroBitStorage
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
- **world** (2): ContainerHelper, SimpleMenuProvider
- **world/attribute** (6): EnvironmentAttribute, EnvironmentAttributeDebugFormat, EnvironmentAttributeDebugger, EnvironmentAttributeProbe, GaussianSampler, SpatialAttributeInterpolator
- **world/effect** (1): MobEffectIds
- **world/entity** (12): AbstractInterpolationHandler, AnimationState, Avatar, ElytraAnimationState, EntityAttachments, EntityEvent, EntityTypeIds, InterpolationHandler, LinearInterpolationHandler, SteppedInterpolationHandler, SulfurCubeArchetypes, WalkAnimationState
- **world/entity/ai/attributes** (1): DefaultAttributes
- **world/entity/ai/behavior** (2): RunOne, TryFindLandNearLiquid
- **world/entity/ai/behavior/declarative** (1): MemoryAccessor
- **world/entity/ai/goal** (4): FloatGoal, JumpGoal, MoveToBlockGoal, WaterAvoidingRandomStrollGoal
- **world/entity/ai/memory** (1): MemoryMap
- **world/entity/ai/sensing** (1): NearestVisibleLivingEntitySensor
- **world/entity/ai/village/poi** (4): PoiRecord, PoiSection, PoiTypeIds, PoiTypes
- **world/entity/ambient** (1): AmbientCreature
- **world/entity/animal/chicken** (2): ChickenSoundVariants, ChickenVariants
- **world/entity/animal/cow** (2): CowSoundVariants, CowVariants
- **world/entity/animal/feline** (1): CatSoundVariants
- **world/entity/animal/golem** (1): CopperGolemOxidationLevels
- **world/entity/animal/nautilus** (1): ZombieNautilusVariants
- **world/entity/animal/pig** (2): PigSoundVariants, PigVariants
- **world/entity/animal/wolf** (1): WolfSoundVariants
- **world/entity/decoration/painting** (1): PaintingVariants
- **world/entity/monster/piglin** (6): RememberIfHoglinWasKilled, StartAdmiringItemIfSeen, StartHuntingHoglin, StopAdmiringIfItemTooFarAway, StopAdmiringIfTiredOfTryingToReachItem, StopHoldingItemIfNoLongerAdmiring
- **world/entity/npc** (1): ClientSideMerchant
- **world/entity/npc/villager** (1): VillagerType
- **world/entity/player** (2): PlayerEquipment, ProfilePublicKey
- **world/entity/variant** (2): SpawnConditions, VariantUtils
- **world/flag** (4): FeatureFlag, FeatureFlagRegistry, FeatureFlagSet, FeatureFlagUniverse
- **world/food** (2): FoodConstants, Foods
- **world/inventory** (30): AbstractCraftingMenu, AbstractFurnaceMenu, AnvilMenu, BlastFurnaceMenu, ChestMenu, DataSlot, DispenserMenu, FurnaceFuelSlot, FurnaceMenu, FurnaceResultSlot, GrindstoneMenu, HopperMenu, HorseInventoryMenu, ItemCombinerMenu, ItemCombinerMenuSlotDefinition, LecternMenu, LoomMenu, MenuType, MerchantContainer, NautilusInventoryMenu, PlayerEnderChestContainer, RemoteSlot, ShulkerBoxMenu, ShulkerBoxSlot, SimpleContainerData, SlotRanges, SmithingMenu, SmokerMenu, StonecutterMenu, TransientCraftingContainer
- **world/item** (16): AdventureModePredicate, AirItem, ArrayItemProvider, CreativeModeTab, CreativeModeTabs, DoubleHighBlockItem, FoodOnAStickItem, GlowInkSacItem, ItemStackLinkedSet, MobBucketItem, PlayerHeadItem, SmithingTemplateItem, SpectralArrowItem, ThrowablePotionItem, TippedArrowItem, WrittenBookItem
- **world/item/alchemy** (1): PotionIds
- **world/item/component** (6): BlockTransformers, ChargedProjectiles, Consumables, ItemAttributeModifiers, ResolvableProfile, SimpleMutableContainer
- **world/item/context** (1): UseOnContext
- **world/item/crafting** (27): BannerDuplicateRecipe, BlastingRecipe, BookCloningRecipe, BrewingRecipe, CampfireCookingRecipe, CraftingInput, DecoratedPotRecipe, FireworkRocketRecipe, FireworkStarFadeRecipe, FireworkStarRecipe, MapExtendingRecipe, NormalCraftingRecipe, RecipeBookCategories, RecipeBookCategory, RecipeCache, RecipeMap, RecipeSerializers, RepairItemRecipe, ShapedRecipe, ShapelessRecipe, ShieldDecorationRecipe, SimpleSmithingRecipe, SingleItemRecipe, SmeltingRecipe, SmithingTrimRecipe, SmokingRecipe, StonecutterRecipe
- **world/item/crafting/display** (1): SlotDisplayContext
- **world/item/enchantment** (1): Enchantments
- **world/item/equipment** (1): EquipmentAsset
- **world/item/equipment/trim** (2): TrimMaterials, TrimPatterns
- **world/item/slot** (9): CompositeSlotSource, ContentsSlotSource, CountingModifier, FilteredSlotSource, GroupSlotSource, LimitSlotSource, RangeSlotSource, TrackingSlotSelector, TransformedSlotSource
- **world/item/trading** (4): MerchantOffers, TradeRebalanceVillagerTrades, TradeSets, VillagerTrades
- **world/level** (8): ClipBlockStateContext, DataPackConfig, DryFoliageColor, EmptyStructureManager, EntityBasedExplosionDamageCalculator, FoliageColor, GrassColor, PathNavigationRegion
- **world/level/biome** (17): BiomeGenerationSettings, BiomeSource, BiomeSources, BiomeSpecialEffects, Biomes, CachedChunkBiomeResolver, CheckerboardColumnBiomeSource, Climate, FeatureSorter, FixedBiomeSource, MobSpawnSettings, MultiNoiseBiomeSource, MultiNoiseBiomeSourceParameterList, MultiNoiseBiomeSourceParameterLists, NoiseBiomeChunk, OverworldBiomeBuilder, TheEndBiomeSource
- **world/level/block** (37): AbstractChestBlock, AirBlock, AmethystClusterBlock, BaseCoralPlantBlock, ColoredFallingBlock, CryingObsidianBlock, DirectionalBlock, DropExperienceEntityBlock, FallingParticlesLeavesBlock, FireflyBushBlock, HalfTransparentBlock, HorizontalDirectionalBlock, InfestedRotatedPillarBlock, MangroveLeavesBlock, MossyCarpetBlock, PiglinWallSkullBlock, PipeBlock, PlayerHeadBlock, PlayerWallHeadBlock, RedStoneOreBlock, SandBlock, ShortDryGrassBlock, StainedGlassBlock, StainedGlassPaneBlock, TallDryGrassBlock, TintedParticleLeavesBlock, TransparentBlock, UntintedParticleLeavesBlock, WeatheringCopperBarsBlock, WeatheringCopperBulbBlock, WeatheringCopperChestBlock, WeatheringCopperFullBlock, WeatheringCopperGolemStatueBlock, WeatheringLanternBlock, WeatheringLightningRodBlock, WitherWallSkullBlock, WoolCarpetBlock
- **world/level/block/entity** (7): BannerPatternLayers, BannerPatterns, BeaconBeamOwner, BlockEntityTypeIds, ChestLidController, DecoratedPotPatterns, TheEndPortalBlockEntity
- **world/level/block/entity/trialspawner** (1): TrialSpawnerConfigs
- **world/level/block/entity/vault** (1): VaultClientData
- **world/level/block/sounds** (4): AmbientDesertBlockSoundsPlayer, AmbientIceBlockSoundsPlayer, AmbientIceCrystalBlockSoundsPlayer, BlockSoundSets
- **world/level/block/state** (3): SolidDebugger, StateDefinition, StateHolder
- **world/level/block/state/pattern** (2): BlockInWorld, BlockPatternBuilder
- **world/level/block/state/predicate** (2): BlockPredicate, BlockStatePredicate
- **world/level/block/state/properties** (5): BlockStateProperties, BooleanProperty, EnumProperty, IntegerProperty, Property
- **world/level/blockscan** (5): BlockMatcher, BlockScanUtils, BoxBlockMatcher, FilteredSectionCache, OrderedBlockMatcher
- **world/level/chunk** (18): BulkSectionAccess, CarvingMask, ChunkAccess, ChunkGenerators, ChunkSource, DataLayer, EmptyLevelChunk, GlobalPalette, HashMapPalette, ImposterProtoChunk, LevelChunkSection, LinearPalette, MissingPaletteEntryException, PalettedContainer, ProtoChunk, SingleValuePalette, Strategy, UpgradeData
- **world/level/chunk/status** (5): ChunkDependencies, ChunkPyramid, ChunkStatus, ChunkStatusTasks, ChunkStep
- **world/level/chunk/storage** (10): EntityStorage, IOWorker, RecreatingSimpleRegionStorage, RegionBitmap, RegionFile, RegionFileStorage, RegionFileVersion, SectionStorage, SerializableChunkData, SimpleRegionStorage
- **world/level/dimension** (2): BuiltinDimensionTypes, DimensionDefaults
- **world/level/entity** (8): ChunkEntities, EntityLookup, EntitySection, EntitySectionStorage, EntityTickList, LevelEntityGetterAdapter, PersistentEntitySectionManager, TransientEntitySectionManager
- **world/level/gameevent** (4): BlockPositionSource, DynamicGameEventListener, EntityPositionSource, EuclideanGameEventListenerRegistry
- **world/level/gamerules** (2): GameRule, GameRuleMap
- **world/level/levelgen** (26): Aquifer, Beardifier, ChunkTerrainBuilder, Column, DebugLevelSource, Density, FlatLevelSource, GenerationStep, GeodeCrackSettings, GeodeLayerSettings, LegacyRandomSource, MarsagliaPolarGaussian, NoiseChunk, NoiseColumn, NoiseRouterData, NoiseSpawnFinder, Noises, RandomState, RetroGen, SingleThreadedRandomSource, SurfaceExtensions, ThreadSafeLegacyRandomSource, WorldGenSettings, WorldOptions, Xoroshiro128PlusPlus, XoroshiroRandomSource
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
- **world/level/levelgen/flat** (3): FlatLayerInfo, FlatLevelGeneratorPresets, FlatLevelGeneratorSettings
- **world/level/levelgen/heightproviders** (7): BiasedToBottomHeight, ConstantHeight, HeightProvider, TrapezoidHeight, UniformHeight, VeryBiasedToBottomHeight, WeightedListHeight
- **world/level/levelgen/material** (3): MaterialRuleContext, MaterialRules, MaterialSystem
- **world/level/levelgen/placement** (3): BiomeFilter, FeaturePlacer, InSquarePlacement
- **world/level/levelgen/presets** (2): WorldPreset, WorldPresets
- **world/level/levelgen/structure** (6): PoolElementStructurePiece, ScatteredFeaturePiece, SinglePieceStructure, StructureCheck, StructurePiece, TemplateStructurePiece
- **world/level/levelgen/structure/placement** (4): AbstractSpreadingStructurePlacement, ConcentricRingsStructurePlacement, DimensionOriginStructurePlacement, RandomSpreadStructurePlacement
- **world/level/levelgen/structure/pools** (8): EmptyPoolElement, FeaturePoolElement, JigsawJunction, JigsawPlacement, ListPoolElement, SinglePoolElement, StructurePoolElement, StructureTemplatePool
- **world/level/levelgen/structure/pools/alias** (1): PoolAliasBindings
- **world/level/levelgen/structure/structures** (15): DesertPyramidPiece, DesertPyramidStructure, JigsawStructure, JungleTemplePiece, JungleTempleStructure, NetherFossilStructure, OceanMonumentPieces, OceanMonumentStructure, OceanRuinPieces, OceanRuinStructure, RuinedPortalPiece, RuinedPortalStructure, StrongholdPieces, SwampHutPiece, WoodlandMansionStructure
- **world/level/levelgen/structure/templatesystem** (19): AxisAlignedLinearPosTest, BlackstoneReplaceProcessor, BlockAgeProcessor, BlockIgnoreProcessor, CappedProcessor, GravityProcessor, JigsawReplacementProcessor, LavaSubmergedBlockProcessor, LinearPosTest, NopProcessor, PosAlwaysTrueTest, PosRuleTest, ProcessorRule, RuleProcessor, RuleTestTypes, StructurePlaceSettings, StructureProcessorList, StructureProcessorTypes, StructureTemplateManager
- **world/level/levelgen/structure/templatesystem/loader** (4): DirectoryTemplateSource, ResourceManagerTemplateSource, TemplatePathFactory, TemplateSource
- **world/level/levelgen/structure/templatesystem/rule/blockentity** (3): AppendLoot, AppendStatic, Passthrough
- **world/level/levelgen/synth** (8): GradientNoise, LegacyFbmInitializer, NoiseStack, NoiseUtils, NormalNoise, PerlinNoise, SimplexNoise, SmearedPerlinNoise
- **world/level/lighting** (12): BlockLightEngine, BlockLightSectionStorage, ChunkSkyLightSources, DataLayerStorageMap, DynamicGraphMinFixedPoint, LayerLightSectionStorage, LevelLightEngine, LeveledPriorityQueue, LightEngine, SkyLightEngine, SkyLightSectionStorage, SpatialLongSet
- **world/level/material** (1): FluidIds
- **world/level/redstone** (4): ExperimentalRedstoneUtils, ExperimentalRedstoneWireEvaluator, InstantNeighborUpdater, Orientation
- **world/level/saveddata** (3): SavedData, WanderingTraderData, WeatherData
- **world/level/saveddata/maps** (2): MapDecorationTypes, MapIndex
- **world/level/storage** (12): CommandStorage, DerivedLevelData, FileNameDateFormatter, LevelStorageException, LevelStorageSource, LevelSummary, LevelVersion, PrimaryLevelData, SavedDataStorage, TagValueInput, TagValueOutput, ValueInputContextHelper
- **world/level/storage/loot** (7): FloatRangePredicate, IntLimit, IntRangePredicate, LootParams, LootPool, ValidationContext, ValidationContextSource
- **world/level/storage/loot/entries** (14): AlternativesEntry, CompositeEntryBase, DynamicLoot, EmptyLootItem, EntryGroup, ExpandableContainerBase, LootPoolEntries, LootPoolEntryContainer, NestedLootTable, SequentialEntry, SingleEntryContainerBase, SlotLoot, TagEntry, UniformContainerBase
- **world/level/storage/loot/functions** (9): ApplyBonusCount, ApplyExplosionDecay, EnchantedCountIncreaseFunction, LimitCount, LootItemConditionalFunction, LootItemFunctions, SequenceFunction, SetItemCountFunction, SetStewEffectFunction
- **world/level/storage/loot/parameters** (2): LootContextParamSets, LootContextParams
- **world/level/storage/loot/predicates** (9): AllOfCondition, AnyOfCondition, CompositeLootItemCondition, ExplosionCondition, LootItemConditionTypes, LootItemKilledByPlayerCondition, LootPredicates, TimeCheck, WeatherCheck
- **world/level/storage/loot/providers/nbt** (2): ContextNbtProvider, NbtProviders
- **world/level/storage/loot/providers/number/floats** (2): ContextFloatProviderTypes, ContextFloatProviders
- **world/level/storage/loot/providers/number/ints** (1): ContextIntProviderTypes
- **world/level/storage/loot/providers/score** (1): ScoreboardNameProviders
- **world/level/timers** (2): TimerCallbacks, TimerQueue
- **world/level/validation** (3): ContentValidationException, DirectoryValidator, PathAllowList
- **world/phys** (2): EntityHitResult, HitResult
- **world/phys/shapes** (13): ArrayVoxelShape, BitSetDiscreteVoxelShape, CubePointRange, CubeVoxelShape, DiscreteCubeMerger, EntityCollisionContext, IdenticalMerger, IndirectMerger, NonOverlappingMerger, OffsetDoubleList, PositionCollisionContext, SliceShape, SubShape
- **world/scores** (2): PlayerScores, Score
- **world/ticks** (3): BlackholeTickAccess, ProtoChunkTicks, WorldGenTickAccess
- **world/timeline** (1): AttributeTrackSampler
- **world/waypoints** (2): TrackedWaypoint, WaypointStyleAsset
