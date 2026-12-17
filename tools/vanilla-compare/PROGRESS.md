# 바닐라 대조 진행 현황 (vanilla-compare)

생성: 2026-12-17, `node tools/vanilla-compare/compare.mjs scan <srcs> --top 100000 --none` 결과 (26.4 디컴파일 소스, 4422개 .java 파일).
다시 만들려면 같은 명령을 돌리면 됩니다. 도구는 "힌트"입니다: 숫자/사운드/파티클/메서드 이름이 Rust 쪽에 없으면 차이 후보로 잡고,
클라이언트 전용 코드나 데이터로 옮겨간 값도 잡힙니다. 숫자가 맞는데 로직이 틀린 경우는 못 잡습니다.

## 요약

| 구분 | 개수 | 뜻 |
|---|---|---|
| 대조 완료 (checked.txt) | 81 | 메서드 단위로 바닐라와 비교하고 고친 클래스. 바닐라가 바뀌면 다시 목록에 뜸 |
| 차이 후보 있음 (안 함) | 578 | Rust 대응 파일은 있는데 도구가 빠진 값/메서드를 찾은 클래스 |
| Rust 대응 없음 | 1806 | 이름으로 대응 파일을 못 찾음. 미구현이거나, 이름이 달라서 못 찾았거나, 클라이언트/데이터/코덱 전용 |
| 나머지 | 1957 | 도구 기준 차이 없음, 또는 interface/enum/record라 스캔 대상 아님 |

참고: checked.txt는 2026-12-16부터 기록. 그 전의 대조 작업(26.4 포트에서 바뀐 서버 클래스 전부, 2026-12-13/14 "every vanilla difference" 패스, 몹/블록별 포트 등)은 FORK_TODO.md "Done"과 FORK_DONE.md에 있고 여기 "완료" 수에는 안 들어갑니다. 그래서 "차이 후보 있음"에 있어도 예전에 이미 본 클래스일 수 있습니다.

## 대조 완료 (81)

AbstractBedBlock, AbstractCandleBlock, AbstractCubeMob, AbstractHorse, AbstractHurtingProjectile, AbstractNautilus, AbstractPiglin, AbstractVillager, Allay, ArmorStand, Bat, BeehiveBlock, BeehiveBlockEntity, BellBlock, BellBlockEntity, Blaze, Bogged, BoneMealItem, Breeze, BrushItem, BrushableBlock, BrushableBlockEntity, CampfireBlockEntity, CelebrateVillagersSurvivedRaid, ChiseledBookShelfBlock, ComposterBlock, Creeper, CrossbowAttack, CrossbowAttackMob, CrossbowItem, Drowned, ElderGuardian, EnderEyeItem, Enderman, Entity, Evoker, EvokerFangs, ExperienceOrb, FoodData, Fox, Ghast, Goat, Guardian, HoneyBlock, LivingEntity, MagmaCube, Mob, Ocelot, Parched, Parrot, PathfindToRaidGoal, PathfinderMob, Phantom, Piglin, Player, ProjectileWeaponItem, PumpkinBlock, Raider, RaiderPredicate, RangedCrossbowAttackGoal, Ravager, ServerPlayer, Shulker, ShulkerBoxBlockEntity, Slime, Sniffer, SpellcasterIllager, Spider, Squid, Strider, TurtleEggBlock, Vex, VillageSiege, Villager, WanderingTrader, WanderingTraderSpawner, Witch, WitherBoss, WitherSkeleton, Zombie, ZombieVillager

## 차이 후보 있음, 아직 안 함 (578)

점수 = 빠진 항목 가중치 합(높을수록 먼저 볼 만함). 괄호 뒤는 빠진 것 상위 몇 개.

### world/level/block (112)

- [ ] CampfireBlock (11): number 20, number 11, SoundEvents.GENERIC_EXTINGUISH_FIRE, entityInside, placeLiquid
- [ ] FrogspawnBlock (11): number 6, number 361, number 0.7999999970197678, entityInside, spawnTadpoles
- [ ] RedstoneWireBlock (11): number 0.2, number 0.4375, updateIndirectNeighbourShapes, affectNeighborsAfterRemoval, getSignal, spawnParticlesAlongLine
- [ ] DoorBlock (10): number 10, number 0.1, number 0.9, playerWillDestroy
- [ ] GrassBlock (10): number 3, number 0.1, number 0.125, placeBonemealEffect
- [ ] LayeredCauldronBlock (10): number 16.0, number 1047, entityInside, handleEntityOnFireInside, lowerFillLevel, handlePrecipitation
- [ ] SculkSpreader (10): number 50, number 144, save, shouldUpdate, getBlockBehaviour, canMoveToPos
- [ ] SweetBerryBushBlock (10): number 5, number 9, number 0.4, entityInside
- [ ] FenceGateBlock (9): number 10, number 0.1, number 0.9
- [ ] LiquidBlock (9): number 1501, number 11, ifMobIsColliding, tryScheduleBubbleBlockColumn, pickupBlock
- [ ] NetherPortalBlock (9): number 2000, entityInside, getPortalTransitionTime, getPortalDestination, getExitPortal, getDimensionTransitionFromExit
- [ ] NoteBlock (9): number 1.2, number 24.0, setInstrument, triggerEvent, getCustomSoundId
- [ ] CarvedPumpkinBlock (8): getWeatherStateFromPattern, getOrCreateSnowGolemBase, getOrCreateSnowGolemFull, getOrCreateIronGolemBase, getOrCreateIronGolemFull, getOrCreateCopperGolemBase
- [ ] FireBlock (8): number 20, number 60, isValidFireLocation, bootStrap
- [ ] PowderSnowBlock (8): number 11, number 2001, getCollisionShape, pickupBlock
- [ ] SculkSensorBlock (8): number 0.2, number 0.8, affectNeighborsAfterRemoval, getAnalogOutputSignal
- [ ] SpeleothemBlock (8): number 0.0625, calculateTipDirection, calculateSpeleothemThickness, findBlockVertical, createMergedTips, spawnDripParticle
- [ ] BannerBlock (6): number 180.0, number 16
- [ ] DragonEggBlock (6): number 1000, number 16777216
- [ ] ObserverBlock (6): number 18, startSignal, updateNeighborsInFront, affectNeighborsAfterRemoval
- [ ] SaplingBlock (6): number 7, number 260
- [ ] SmallDripleafBlock (6): number 18, number 0.1
- [ ] SpreadingSnowyBlock (6): number 4, number 5
- [ ] SugarCaneBlock (6): number 3, number 260
- [ ] TrapDoorBlock (6): number 0.1, number 0.9
- [ ] ComparatorBlock (5): getOutputSignal, shouldTurnOn, getInputSignal, checkTickOnNeighbor, refreshOutputState
- [ ] DecoratedPotBlock (5): number 260, getDrops, getCloneItemStack
- [ ] DiodeBlock (5): checkTickOnNeighbor, getInputSignal, getAlternateSignal, affectNeighborsAfterRemoval, updateNeighborsInFront
- [ ] LecternBlock (5): tryPlaceBook, placeBook, affectNeighborsAfterRemoval, getAnalogOutputSignal, openScreen
- [ ] TntBlock (5): number 11, onPlace, playerWillDestroy
- [ ] BaseRailBlock (4): shouldBeRemoved, affectNeighborsAfterRemoval, rotate, mirror
- [ ] BigDripleafBlock (4): number 1.2, entityInside
- [ ] DispenserBlock (4): number 0.7, getDispenseMethods
- [ ] MultifaceBlock (4): unpack, mapDirections, hasAnyFace, hasAnyVacantFace
- [ ] PotentSulfurBlock (4): ParticleTypes.SULFUR_BUBBLES, triggerEvent
- [ ] StrawBedBlock (4): number 2014, getSleepHeight
- [ ] TripWireHookBlock (4): calculateState, emitState, onRemoved, getDirectSignal
- [ ] WallBlock (4): topUpdate, sideUpdate, makeWallState, mirror
- [ ] BambooSaplingBlock (3): number 3
- [ ] BaseFireBlock (3): fireIgnite, canBePlacedAt, isPortal
- [ ] Block (3): popResourceFromFace, getShapeForEachState, ShapePairKey
- [ ] BuddingAmethystBlock (3): number 5
- [ ] ButtonBlock (3): affectNeighborsAfterRemoval, checkPressed, updateNeighbours
- [ ] CactusBlock (3): number 260
- [ ] CakeBlock (3): number 0.1
- [ ] ChestBlock (3): getBlockType, opennessCombiner, acceptDouble
- [ ] CoralBlock (3): number 40
- [ ] DetectorRailBlock (3): entityInside, getDirectSignal, getAnalogOutputSignal
- [ ] FlowerBlock (3): number 20.0
- [ ] IcicleBlock (3): ParticleTypes.FALLING_DUST
- [ ] MudBlock (3): number 0.2
- [ ] NetherWartBlock (3): number 10
- [ ] PoweredRailBlock (3): findPoweredRailSignal, isSameRailWithPower, updateState
- [ ] SeaPickleBlock (3): number 5
- [ ] SoulSandBlock (3): number 0.2
- [ ] TestBlock (3): getStateForPlacement, getServerTestBlockEntity, ownSignal
- [ ] TintedGlassBlock (3): number 15
- [ ] BarrierBlock (2): pickupBlock, canPlaceLiquid
- [ ] CauldronBlock (2): shouldHandlePrecipitation, receiveStalactiteDrip
- [ ] CommandBlock (2): getAnalogOutputSignal, executeChain
- [ ] CrafterBlock (2): getAnalogOutputSignal, setBlockEntityTriggered
- [ ] CropBlock (2): getGrowthSpeed, entityInside
- [ ] EndGatewayBlock (2): entityInside, getPortalDestination
- [ ] EndPortalBlock (2): entityInside, getPortalDestination
- [ ] FrostedIceBlock (2): fewerNeigboursThan, shouldEnvironmentIncreaseCracking
- [ ] JukeboxBlock (2): ownSignal, getAnalogOutputSignal
- [ ] LeverBlock (2): affectNeighborsAfterRemoval, updateNeighbours
- [ ] LightningRodBlock (2): onLightningStrike, affectNeighborsAfterRemoval
- [ ] MultifaceSpreader (2): getSpreadFromFaceTowardDirection, placeBlock
- [ ] PitcherCropBlock (2): getCollisionShape, entityInside
- [ ] RedstoneTorchBlock (2): notifyNeighbors, affectNeighborsAfterRemoval
- [ ] SculkBlock (2): getDecayPenalty, getRandomGrowthState
- [ ] ShulkerBoxBlock (2): getDrops, getBlockSupportShape
- [ ] VineBlock (2): copyRandomFaces, canBeReplaced
- [ ] BaseEntityBlock (1): getMenuProvider
- [ ] BlastFurnaceBlock (1): openContainer
- [ ] Blocks (1): wallVariant
- [ ] BrittleIceBlock (1): stepOn
- [ ] BubbleColumnBlock (1): updateShape
- [ ] CandleBlock (1): placeLiquid
- [ ] ChorusFlowerBlock (1): growTreeRecursive
- [ ] CopperBulbBlock (1): onPlace
- [ ] CopperGolemStatueBlock (1): getCloneItemStack
- [ ] CreakingHeartBlock (1): isSurroundedByLogs
- [ ] DaylightDetectorBlock (1): tickEntity
- [ ] DriedGhastBlock (1): placeLiquid
- [ ] EnchantingTableBlock (1): getMenuProvider
- [ ] EndPortalFrameBlock (1): getOrCreatePortalShape
- [ ] EyeblossomBlock (1): entityInside
- [ ] FarmlandBlock (1): fallOn
- [ ] FlowerPotBlock (1): opposite
- [ ] FurnaceBlock (1): openContainer
- [ ] InfestedBlock (1): getNewStateWithProperties
- [ ] IronBarsBlock (1): skipRendering
- [ ] LeavesBlock (1): getOptionalDistanceAt
- [ ] MagmaBlock (1): stepOn
- [ ] PressurePlateBlock (1): getSignalStrength
- [ ] RespawnAnchorBlock (1): findStandUpPosition
- [ ] ScaffoldingBlock (1): getCollisionShape
- [ ] SculkShriekerBlock (1): stepOn
- [ ] ShelfBlock (1): getAnalogOutputSignal
- [ ] SignBlock (1): getWoodType
- [ ] SlabBlock (1): canBeReplaced
- [ ] SlimeBlock (1): stepOn
- [ ] SmokerBlock (1): openContainer
- [ ] SpawnerBlock (1): spawnAfterBreak
- [ ] StairBlock (1): getStairsShape
- [ ] TallSeagrassBlock (1): getStateForPlacement
- [ ] TargetBlock (1): onPlace
- [ ] TorchflowerCropBlock (1): randomTick
- [ ] WeightedPressurePlateBlock (1): getSignalStrength
- [ ] WitherRoseBlock (1): entityInside

### world/level/block/entity (39)

- [ ] EnchantingTableBlockEntity (25): number 3.0, number 0.1, number 40, number 4, number 0.02, number 0.4
- [ ] TestInstanceBlockEntity (14): number 818, getTestHolder, setChanged, saveAdditional, getBeamSections, getTransformedSize
- [ ] SignBlockEntity (12): number 10, getSlotPlayerIsFacing, saveAdditional, loadAdditional, resolveLine, setText
- [ ] ConduitBlockEntity (10): number 40, number 260, number 0.0375, serverTick
- [ ] StructureBlockEntity (10): number 816, saveAdditional, loadAdditional, updateBlockState, usedBy, getEnclosingBoundingBox
- [ ] HangingSignBlockEntity (9): number 9, number 60, SoundEvents.WAXED_HANGING_SIGN_INTERACT_FAIL
- [ ] AbstractFurnaceBlockEntity (8): loadAdditional, serverTick, consumeFuel, canBurn, canPlaceItem, setRecipeUsed
- [ ] BaseContainerBlockEntity (8): SoundEvents.CHEST_LOCKED, sendChestLockedNotifications, removeItem, createMenu, applyImplicitComponents, collectImplicitComponents
- [ ] BeaconBlockEntity (8): SoundEvents.BEACON_POWER_SELECT, storeEffect, loadEffect, saveAdditional, createMenu, collectImplicitComponents
- [ ] BlockEntity (8): validateBlockState, getPosFromTag, saveWithoutMetadata, saveCustomOnly, saveMetadata, fillCrashReportCategory
- [ ] CommandBlockEntity (8): number 3, saveAdditional, onModeSwitch, scheduleTick, getMode, removeComponentsFromTag
- [ ] PotentSulfurBlockEntity (8): number 9.0, ParticleTypes.NOXIOUS_GAS_CLOUD, setLevel, canBeReachedByNoxiousGas
- [ ] SculkSensorBlockEntity (8): GameEvent.BLOCK_DESTROY, GameEvent.BLOCK_PLACE, canReceiveVibration, onReceiveVibration
- [ ] ContainerOpenersCounter (7): number 4.0, incrementOpeners, decrementOpeners, hasContainerOpen, recheckOpeners
- [ ] CrafterBlockEntity (7): smallerStackExist, loadAdditional, saveAdditional, setItem, fillStackedContents, addDisabledSlots
- [ ] JukeboxBlockEntity (7): number 0.7, notifyItemChangedInJukebox, loadAdditional, saveAdditional, setSongItemWithoutPlaying
- [ ] BarrelBlockEntity (6): isOwnContainer, saveAdditional, loadAdditional, startOpen, stopOpen, recheckOpen
- [ ] ChestBlockEntity (6): isOwnContainer, loadAdditional, saveAdditional, triggerEvent, getOpenCount, recheckOpen
- [ ] LecternBlockEntity (5): removeItem, removeItemNoUpdate, loadAdditional, saveAdditional, getPageCount
- [ ] SkullBlockEntity (5): saveAdditional, loadAdditional, applyImplicitComponents, collectImplicitComponents, removeComponentsFromTag
- [ ] CreakingHeartBlockEntity (4): number 40, saveAdditional
- [ ] EnderChestBlockEntity (4): triggerEvent, startOpen, stopOpen, recheckOpen
- [ ] SculkShriekerBlockEntity (4): number 8, preRemoveSideEffects
- [ ] SpawnerBlockEntity (4): number 260, setNextSpawnData
- [ ] TrialSpawnerBlockEntity (4): loadAdditional, setEntityId, setEntityData, markUpdated
- [ ] BrewingStandBlockEntity (3): serverTick, getPotionBits, loadAdditional
- [ ] CalibratedSculkSensorBlockEntity (3): number 16
- [ ] ChiseledBookShelfBlockEntity (3): loadAdditional, removeItem, setItem
- [ ] DecoratedPotBlockEntity (3): saveAdditional, loadAdditional, triggerEvent
- [ ] HopperBlockEntity (3): loadAdditional, saveAdditional, createFlatSlots
- [ ] RandomizableContainerBlockEntity (3): createMenu, applyImplicitComponents, collectImplicitComponents
- [ ] SignText (3): getRenderMessages, createTooltip, modifyLines
- [ ] DispenserBlockEntity (2): loadAdditional, saveAdditional
- [ ] JigsawBlockEntity (2): saveAdditional, loadAdditional
- [ ] ShelfBlockEntity (2): loadAdditional, getUpdateTag
- [ ] BannerBlockEntity (1): saveAdditional
- [ ] CopperGolemStatueBlockEntity (1): initCopperGolem
- [ ] TestBlockEntity (1): updateBlockState
- [ ] TrappedChestBlockEntity (1): signalOpenCount

### util (6)

- [ ] Mth (71): number 10430.378350470453, number 65535, number 16384.0, number 256.0, number 125613361, number 27
- [ ] Util (45): number 1000.0, number 2147483639, number 2147483647, makeExecutor, onTermination, getMaxThreads
- [ ] ExtraCodecs (22): hexColor, intervalCodec, orElsePartial, apply, idResolverCodec, orCompressed
- [ ] FileUtil (12): number 255, number 47, sanitizeName, findAvailableName, isPathPortable, decomposePath
- [ ] StringUtil (9): number 256, number 167, formatTickDuration, lineCount, filterText
- [ ] BlockUtil (7): getLargestRectangleAround, getLimit, getMaxRectangleLocation, getTopConnectedBlock, packDifferenceInPosition, checkDifferenceInBounds

### world/entity/boss/enderdragon/phases (14)

- [ ] DragonSittingFlamingPhase (26): number 8, number 6, number 0.08, number 0.6, number 0.19634955, number 0.25
- [ ] DragonStrafePlayerPhase (23): number 180, number 1017, number 8, number 6, number 12, number 7
- [ ] DragonHoldingPatternPhase (20): number 64.0, number 8, number 6, number 12, number 7, number 20.0
- [ ] DragonLandingPhase (20): number 4, number 8, number 0.08, number 0.3, number 0.19634955, ParticleTypes.DRAGON_BREATH
- [ ] DragonDeathPhase (14): number 10, number 8.0, number 4.0, ParticleTypes.EXPLOSION_EMITTER, doClientTick, doServerTick
- [ ] DragonTakeoffPhase (14): number 10.0, number 12, number 7, number 20.0, doServerTick, navigateToNextPathNode
- [ ] DragonSittingAttackingPhase (13): number 2.5, number 0.8, number 0.3, SoundEvents.ENDER_DRAGON_GROWL, doServerTick
- [ ] DragonLandingApproachPhase (5): number 20.0, doServerTick, navigateToNextPathNode
- [ ] DragonSittingScanningPhase (4): number 0.8, doServerTick
- [ ] EnderDragonPhase (2): createInstance, create
- [ ] AbstractDragonSittingPhase (1): onHurt
- [ ] DragonChargePlayerPhase (1): doServerTick
- [ ] DragonHoverPhase (1): doServerTick
- [ ] EnderDragonPhaseManager (1): getPhase

### world/item (25)

- [ ] Item (39): number 0.38, SoundEvents.SPEAR_WOOD_USE, SoundEvents.SPEAR_WOOD_HIT, SoundEvents.SPEAR_HIT, SoundEvents.SPEAR_WOOD_ATTACK, SoundEvents.SPEAR_ATTACK
- [ ] ItemStack (28): number 31, validateStrict, createOptionalStreamCodec, validatedStreamCodec, validateComponents, validateContainedItemSizes
- [ ] BundleItem (10): number 12, number 13, getWeightSafe, dropContent, onDestroyed, broadcastChangesOnContainerMenu
- [ ] TridentItem (7): number 180, number 1.1999999, releaseUsing
- [ ] MapItem (6): number 16384, createNewSavedData, scaleMap, lockMap
- [ ] BlockItem (5): updateBlockEntityComponents, updateBlockStateFromTag, updateCustomBlockEntityTag, shouldPrintOpWarning, setBlockEntityData
- [ ] SpawnEggItem (5): number 3, spawnMob, shouldPrintOpWarning
- [ ] DebugStickItem (4): number 18, canDestroyBlock
- [ ] FireChargeItem (4): number 0.11485000000000001, asProjectile
- [ ] HoneycombItem (4): number 11, tryApplyToSign
- [ ] WindChargeItem (4): number 0.11485000000000001, asProjectile
- [ ] FlintAndSteelItem (3): number 11
- [ ] InstrumentItem (3): number 20.0
- [ ] PotionItem (3): number 5
- [ ] BoatItem (1): getBoat
- [ ] DyeItem (1): tryApplyToSign
- [ ] HangingEntityItem (1): appendHoverText
- [ ] InkSacItem (1): tryApplyToSign
- [ ] ItemCooldowns (1): getCooldownPercent
- [ ] Items (1): registerItem
- [ ] ItemUtils (1): onContainerDestroyed
- [ ] MaceItem (1): knockbackPredicate
- [ ] NameTagItem (1): interactLivingEntity
- [ ] ScaffoldingBlockItem (1): updatePlacementContext
- [ ] ShieldItem (1): getName

### server/network (5)

- [ ] ServerGamePacketListenerImpl (92): number 1.0E-5, number 3.0E7, number 2.0E7, number 40, number 1.0000001, number 4096
- [ ] ServerLoginPacketListenerImpl (10): number 600, tick, disconnect, verifyLoginAndFinishConnectionSetup, run, getAddress
- [ ] LegacyQueryHandler (8): number 250, number 255, channelRead, readCustomPayloadPacket
- [ ] ServerCommonPacketListenerImpl (7): number 15000, onDisconnect, handleCustomPayload, handleResourcePackResponse, checkIfClosed
- [ ] ClientDebugInfo (2): setBrand, appendModInfo

### server/level (8)

- [ ] ChunkMap (45): number 2000, number 10000, isChunkOnTrackedBorder, getChunkQueueLevel, getChunkDebugData, debugFuturesAndCreateReportedException
- [ ] ServerLevel (25): number 65536, number 100000, getNextEntityId, getCurrentDifficultyAt, tickNonPassenger, saveLevelData
- [ ] WorldGenRegion (16): number 3, number 15, getFluidState, getBlockEntity, warnIfReadOutsideWriteZone, findBlocksIn
- [ ] ServerChunkCache (11): storeInCache, getChunk, getChunkNow, getChunkFuture, getChunkFutureMainThread, broadcastChangedChunks
- [ ] ServerBossEvent (8): setColor, setOverlay, setDarkenScreen, setPlayBossMusic, setCreateWorldFog, broadcast
- [ ] ChunkHolder (7): addSendDependency, addSaveDependency, blockChanged, sectionLightChanged, broadcastChanges, scheduleFullChunkPromotion
- [ ] ServerPlayerGameMode (4): changeGameModeForPlayer, debugLogging, abortDestroyBlock, destroyAndAck
- [ ] PlayerSpawnFinder (2): scheduleNext, scheduleCandidate

### world/level/levelgen (6)

- [ ] RandomSupport (58): number 30, number 4658895280553007687, number 27, number 7723592293110705685, number 31, number 7640891576956012809
- [ ] WorldgenRandom (23): number 10000, number 341873128712, number 132897987541, number 4987142, number 5947611, number 4392871
- [ ] NoiseBasedChunkGenerator (14): number 54, number 7, createFluidPicker, createNoiseChunk, chunkSamplerFields, getOrigin
- [ ] PhantomSpawner (9): number 24000, number 15, number 21
- [ ] PatrolSpawner (6): number 1200, number 5
- [ ] Heightmap (3): primeHeightmaps, update, setRawData

### server (6)

- [ ] MinecraftServer (74): number 80, number 100000, number 0.8, number 0.19999999, number 300, number 300.0
- [ ] ServerScoreboard (18): onScoreChanged, onPlayerRemoved, onPlayerScoreRemoved, setDisplayObjective, addPlayerToTeam, removePlayerFromTeam
- [ ] Main (7): number 1000, createNewWorldData, writePidFile, loadOrCreateConfig, forceUpgrade
- [ ] ServerFunctionLibrary (2): close, readLines
- [ ] ServerFunctionManager (1): executeTagFunctions
- [ ] ServerTickRateManager (1): checkShouldSprintThisTick

### world/entity/ai/behavior (21)

- [ ] TransportItemsBetweenContainers (14): updateInvalidTarget, onQueuingForTarget, onTravelToTarget, onReachedTarget, startOnReachedTargetInteraction, onTargetInteraction
- [ ] VillagerMakeLove (9): number 18, number 12, number 13
- [ ] ChargeAttack (6): number 0.25, MobEffects.SLOWNESS
- [ ] MoveToSkySeeingSpot (6): number 20, number 6
- [ ] PrepareRamNearestTarget (6): number 59, number 58
- [ ] RamTarget (6): number 59, MobEffects.SLOWNESS
- [ ] GiveGiftToHero (4): number 6001, getLootTableToThrow
- [ ] AssignProfessionFromJobSite (3): number 14
- [ ] GoToTargetLocation (3): number 3
- [ ] JumpOnBed (3): number 4
- [ ] ResetRaidStatus (3): number 20
- [ ] SetRaidStatus (3): number 20
- [ ] SocializeAtBell (3): number 100
- [ ] GateBehavior (2): getRequiredMemories, hasRequiredMemories
- [ ] AnimalPanic (1): getPanicPos
- [ ] Behavior (1): hasRequiredMemories
- [ ] BehaviorUtils (1): findSectionClosestToVillage
- [ ] LongJumpToRandomPos (1): isAcceptableLandingPosition
- [ ] MoveToTargetSink (1): isWalkTargetSpectator
- [ ] RandomStroll (1): strollFlyOrSwim
- [ ] ShufflingList (1): decode

### world/inventory (11)

- [ ] AbstractContainerMenu (32): number 58, addInventoryHotbarSlots, addInventoryExtendedSlots, addStandardInventorySlots, getType, checkContainerSize
- [ ] CrafterMenu (14): number 17, number 84, number 134, number 35, addSlots, quickMoveStack
- [ ] BeaconMenu (7): number 37, number 28, quickMoveStack
- [ ] EnchantmentMenu (5): number 38, clickMenuButton, quickMoveStack
- [ ] AbstractMountInventoryMenu (4): number 27, quickMoveStack
- [ ] CartographyTableMenu (4): SoundEvents.UI_CARTOGRAPHY_TABLE_TAKE_RESULT, quickMoveStack
- [ ] ResultSlot (3): checkTakeAchievements, copyAllInputItems, getRemainingItems
- [ ] CraftingMenu (2): slotsChanged, quickMoveStack
- [ ] Slot (2): onQuickCraft, safeInsert
- [ ] BrewingStandMenu (1): quickMoveStack
- [ ] MerchantResultSlot (1): mayPickup

### server/commands (15)

- [ ] ExecuteCommand (12): number 32768, isChunkLoaded, checkScore, checkCustomPredicate, checkIfRegions, checkUnlessRegions
- [ ] GiveCommand (10): number 0.2, number 0.7, SoundEvents.ITEM_PICKUP, giveItem
- [ ] TickCommand (9): number 0.95, number 0.99, setTickingRate, tickQuery, setFreeze
- [ ] LootCommand (8): blockDistribute, blockReplace, playerGive, entityReplace, dropInWorld, getSourceHandItem
- [ ] TimeCommand (8): suggestTimeMarker, suggestTimelines, queryTime, queryTimelineTicks, queryTimelineRepetitions, setTotalTicks
- [ ] EffectCommands (5): number 600, addEffects, removeEffects
- [ ] SpreadPlayersCommand (4): spreadPlayers, getNumberOfTeams, setPlayerPositions, createInitialPositions
- [ ] CommandResponseTracker (3): track, firstElement, elementCount
- [ ] WaypointCommand (3): number 6
- [ ] FunctionCommand (2): getArgumentTag, runGuarded
- [ ] DataPackCommand (1): createPack
- [ ] FillBiomeCommand (1): makeResolver
- [ ] LocateCommand (1): locatePoi
- [ ] ReturnCommand (1): apply
- [ ] TeamMsgCommand (1): sendMessage

### world/level/biome (2)

- [ ] Biome (47): number 17, number 8.0, number 0.05, number 40.0, number 1024, number 10
- [ ] BiomeManager (14): number 24, number 1024, number 1024.0, number 0.9, getFiddledDistance, prepareFiddleSeed

### world/entity (12)

- [ ] AreaEffectCloud (12): number 5, ParticleTypes.CODEC, refreshDimensions, updateParticle, serverTick, readAdditionalSaveData
- [ ] Display (9): number 59, createTransformation, calculateInterpolationProgress, updateCulling, createInterpolatedRenderState, updateRenderSubState
- [ ] EntityType (9): number 46, getDescription, isBlockDangerous, loadPassengersRecursive, loadEntitiesRecursive, loadStaticEntity
- [ ] Leashable (9): number 180, getHolderMovement, computeElasticInteraction, computeDampenedSpringInteraction, createQuadLeashOffsets, setLeashedTo
- [ ] EntityFluidInteraction (8): hasFluidAndLoaded, getOrCreateTrackerFor, getFluidPos, isInFluid, forEnteredFluids, getFluidsToJumpIn
- [ ] TamableAnimal (4): tryToTeleportToOwner, teleportToAroundBlockPos, maybeTeleportTo, canTeleportTo
- [ ] LightningBolt (3): number 6.0
- [ ] Interaction (2): readAdditionalSaveData, addAdditionalSaveData
- [ ] OminousItemSpawner (2): tickServer, addAdditionalSaveData
- [ ] ConversionTracker (1): doConversion
- [ ] EntitySelector (1): notRiding
- [ ] ItemBasedSteering (1): onSynced

### world/level/chunk (3)

- [ ] LevelChunk (24): number 256, number 512, setUnsavedListener, markUnsaved, getListenerRegistry, getFluidState
- [ ] ChunkGeneratorStructureState (23): number 4, number 6, number 2.5, number 8, number 112, number 1000.0
- [ ] ChunkGenerator (11): createNoiseBiomes, doCreateNoiseBiomes, createBiomes, getNearestGeneratedStructure, getStructureGeneratingAt, applyBiomeDecoration

### world/entity/ai/goal (16)

- [ ] RandomStandGoal (7): number 1000, number 10, playStandSound
- [ ] FleeSunGoal (6): number 20, number 6
- [ ] GoalSelector (5): removeAllGoals, goalContainsAnyFlags, goalCanBeReplacedForAllFlags, tickRunningGoals, setControlFlag
- [ ] RandomStrollGoal (4): number 100, canUse
- [ ] BreakDoorGoal (3): number 20
- [ ] DolphinJumpGoal (3): number 1.0E-5
- [ ] FollowFlockLeaderGoal (3): number 8.0
- [ ] LeapAtTargetGoal (3): number 1.0E-7
- [ ] LlamaFollowCaravanGoal (3): number 2.1
- [ ] RunAroundLikeCrazyGoal (3): number 6
- [ ] SitWhenOrderedToGoal (3): number 144.0
- [ ] StrollThroughVillageGoal (3): number 16
- [ ] RemoveBlockGoal (2): getPosWithBlock, isValidTarget
- [ ] BreedGoal (1): getFreePartner
- [ ] CatSitOnBlockGoal (1): isValidTarget
- [ ] MoveThroughVillageGoal (1): updateVisited

### world/level/storage/loot/providers/number/ints (1)

- [ ] ContextIntProviders (50): number 30, number 65, number 85, number 100, number 67, number 150

### world/level/block/entity/vault (1)

- [ ] VaultBlockEntity (47): number 0.02, number 5, number 0.25, number 0.75, number 0.6, number 0.1

### world/entity/projectile (7)

- [ ] EyeOfEnder (17): number 0.25, number 0.6, number 0.3, ParticleTypes.BUBBLE, ParticleTypes.PORTAL, setItem
- [ ] FishingHook (8): number 180, number 31, onHitEntity, getPlayerOwner
- [ ] FireworkRocketEntity (7): number 17, onHitEntity, onHitBlock, addAdditionalSaveData, readAdditionalSaveData
- [ ] ShulkerBullet (6): ParticleTypes.END_ROD, selectNextMoveDirection, checkDespawn, onHitEntity
- [ ] LlamaSpit (5): number 0.99, onHitEntity, onHitBlock
- [ ] ProjectileUtil (3): getHitEntitiesAlong, getEntityHitResult, getManyEntityHitResult
- [ ] Projectile (1): ownerCanBreakBlock

### core (5)

- [ ] SectionPos (26): number 15, number 42, number 44, number 22, number 1048576, number 4194303
- [ ] BlockPos (10): asLong, rotate, clampLocationWithin, randomBetweenClosed, computeNext, manhattanOrdered
- [ ] UUIDUtil (4): number 4294967295, readUUID
- [ ] Vec3i (4): distToCenterSqr, distToLowCornerSqr, distManhattan, distChessboard
- [ ] HolderSet (1): emptyNamed

### world/entity/vehicle/minecart (10)

- [ ] MinecartTNT (15): number 70, number 128.0, ParticleTypes.SMOKE, SoundEvents.TNT_PRIMED, destroy, primeFuse
- [ ] NewMinecartBehavior (10): number 20.0, number 0.997, number 0.975, getCurrentLerpStep
- [ ] MinecartFurnace (7): number 4, number 0.75, addFuel
- [ ] AbstractMinecart (3): setInitialPos, getDismountLocationForPassenger, pushOtherMinecart
- [ ] MinecartChest (3): GameEvent.CONTAINER_CLOSE
- [ ] Minecart (1): positionRider
- [ ] MinecartCommandBlock (1): activateMinecart
- [ ] MinecartHopper (1): activateMinecart
- [ ] MinecartSpawner (1): createTicker
- [ ] OldMinecartBehavior (1): getPosOffs

### world/level (7)

- [ ] NaturalSpawner (14): number 3, number 6, number 24.0, createState, spawnCategoryForChunk, isValidSpawnPostitionForType
- [ ] Level (12): number 34, number 1013904223, guardEntityTick, loadedAndEntityCanStandOnFace, getWorldBorderAdjustedRespawnData, hasEntities
- [ ] ServerExplosion (4): getSeenPercent, canTriggerBlocks, shouldAffectBlocklikeEntities, tryMerge
- [ ] StructureManager (4): forWorldGenRegion, startsForStructure, fillStartsForStructure, matching
- [ ] BaseSpawner (3): getOrCreateDisplayEntity, onEventTriggered, getOrCreateNextSpawnData
- [ ] BaseCommandBlock (2): save, sendSystemMessage
- [ ] BlockCollisions (2): getChunk, computeNext

### world/entity/animal/equine (7)

- [ ] Horse (14): number 255, number 256, number 9, number 5, applyImplicitComponent, finalizeSpawn
- [ ] AbstractChestedHorse (8): number 0.2, dropEquipment, addAdditionalSaveData, readAdditionalSaveData, mobInteract, equipChest
- [ ] SkeletonHorse (6): number 0.4, number 0.96
- [ ] Llama (5): ParticleTypes.HAPPY_VILLAGER, applyImplicitComponent, canContinueToUse
- [ ] Donkey (3): number 0.4
- [ ] Mule (3): number 0.4
- [ ] TraderLlama (2): makeNewLlama, doPlayerRide

### world/level/block/state (1)

- [ ] BlockBehaviour (36): number 0.25, number 0.2, number 15, number 15.0, number 8, number 4

### server/dedicated (2)

- [ ] DedicatedServer (32): number 4, number 1024, number 512, number 1.0E9, number 5000, number 100
- [ ] ServerWatchdog (4): number 10000, createWatchdogCrashReport

### world/item/component (5)

- [ ] BundleContents (18): number 12, number 11, computeContentWeight, getWeight, getNumberOfItemsToShow, copyWithContents
- [ ] ItemContainerContents (7): fromSlots, findLastNonEmptySlot, asSlots, createStackFromSlot, copyInto, asMutable
- [ ] Consumable (5): number 0.21875, startConsuming, canConsume
- [ ] TypedEntityData (5): decode, encode, asNbtOps, stripId, addToTooltip
- [ ] CustomData (1): update

### world/entity/animal/golem (4)

- [ ] CopperGolemAi (18): number 9, SoundEvents.COPPER_GOLEM_ITEM_GET, SoundEvents.COPPER_GOLEM_ITEM_NO_GET, SoundEvents.COPPER_GOLEM_ITEM_DROP, SoundEvents.COPPER_GOLEM_ITEM_NO_DROP, onReachedTargetInteraction
- [ ] IronGolem (9): number 2.5000003E-7, number 11, number 34
- [ ] CopperGolem (4): setWaxed, playHeadSpinSound, hasContainerOpen, thunderHit
- [ ] SnowGolem (4): number 17, setPumpkin

### world/entity/decoration (4)

- [ ] HangingEntity (16): number 90, number 0.15, number 180.0, number 90.0, number 270.0, recalculateBoundingBox
- [ ] ItemFrame (16): number 90, number 256, number 180, number 45, setDirection, createBoundingBox
- [ ] BlockAttachedEntity (2): skipAttackInteraction, ignoreExplosion
- [ ] Cushion (1): applyImplicitComponent

### world/level/levelgen/structure (3)

- [ ] Structure (22): number 12, number 3, number 4, number 5, generate, onTopOfChunkCenterWithoutBiomeCheck
- [ ] BoundingBox (8): orientBox, intersectingChunks, encapsulatingPositions, encapsulatingBoxes, encapsulate, forAllCorners
- [ ] StructureStart (2): placeInChunk, createTag

### world/effect (11)

- [ ] MobEffectUtil (8): MobEffects.HASTE, MobEffects.BREATH_OF_THE_NAUTILUS, formatDuration, getDigSpeedAmplification
- [ ] MobEffectInstance (6): number 32147, setDetailsFrom, Details, getFactor
- [ ] InfestedMobEffect (4): number 1.5, spawnSilverfish
- [ ] MobEffect (4): getOrCreateDescriptionId, setBlendDuration, removeAttributeModifiers, addAttributeModifiers
- [ ] OozingMobEffect (3): onMobRemoved, spawnSlimeOffspring, closeTo
- [ ] WeavingMobEffect (2): onMobRemoved, spawnCobwebsRandomlyAround
- [ ] HealOrHarmMobEffect (1): applyInstantaneousEffect
- [ ] PoisonMobEffect (1): shouldApplyEffectTickThisTick
- [ ] RegenerationMobEffect (1): shouldApplyEffectTickThisTick
- [ ] WindChargedMobEffect (1): onMobRemoved
- [ ] WitherMobEffect (1): shouldApplyEffectTickThisTick

### world/entity/ai/control (4)

- [ ] SmoothSwimmingMoveControl (12): number 2.5000003E-7, number 180, number 1.0E-5, number 50.0
- [ ] FlyingMoveControl (9): number 2.5000003E-7, number 180, number 1.0E-5
- [ ] MoveControl (7): number 180, number 2.5000003E-7, isWalkable
- [ ] BodyRotationControl (3): number 2.5000003E-7

### world/level/levelgen/structure/templatesystem (1)

- [ ] StructureTemplate (28): number 820, number 16, createFromWorld, fillFromWorld, addToLists, buildInfoList

### world/entity/boss/enderdragon (2)

- [ ] EnderDragon (24): number 0.2617994, number 13, number 21, number 23, SoundEvents.ENDER_DRAGON_FLAP, SoundEvents.ENDER_DRAGON_GROWL
- [ ] EndCrystal (1): onDestroyedBy

### world/entity/monster/illager (4)

- [ ] Illusioner (17): number 13, number 16, number 0.3333333333333333, ParticleTypes.CLOUD, SoundEvents.ILLUSIONER_MIRROR_MOVE, getIllusionOffsets
- [ ] Pillager (4): number 1.6, getArmPose
- [ ] Vindicator (2): customServerAiStep, getArmPose
- [ ] AbstractIllager (1): considersEntityAsAlly

### world/level/block/piston (4)

- [ ] PistonBaseBlock (13): number 67, number 0.25, number 0.15, number 324, getNeighborSignal
- [ ] PistonMovingBlockEntity (8): number 67, getProgress, finalTick, loadAdditional, saveAdditional, setLevel
- [ ] PistonHeadBlock (2): playerWillDestroy, affectNeighborsAfterRemoval
- [ ] MovingPistonBlock (1): useWithoutItem

### world/phys/shapes (3)

- [ ] Shapes (13): number 1.0000001, number 256, findBits, joinUnoptimized, joinIsNotEmpty, blockOccludes
- [ ] VoxelShape (8): number 0.9999999, forAllBoxes, getFaceShape, calculateFace, isCubeLike, collideX
- [ ] MinecartCollisionContext (1): setupContext

### world/entity/animal/fish (4)

- [ ] AbstractFish (12): number 0.125, number 0.1, number 180, number 90.0
- [ ] TropicalFish (5): number 255, applyImplicitComponents, addToTooltip
- [ ] WaterAnimal (3): number 300
- [ ] Salmon (1): applyImplicitComponent

### world/entity/animal/happyghast (1)

- [ ] HappyGhast (20): number 3.9, number 0.08, number 0.03125, number 0.4375, number 0.46875, doPlayerRide

### world/entity/monster/warden (2)

- [ ] Warden (18): number 0.55, number 4500.0, number 1200, number 61, SoundEvents.WARDEN_HEARTBEAT, clientDiggingParticles
- [ ] AngerManagement (2): Sorter, compare

### world/level/material (4)

- [ ] FlowingFluid (10): number 127, number 200, number 31, BlockStatePairKey
- [ ] LavaFluid (6): number 10, number 30
- [ ] WaterFluid (3): number 5
- [ ] Fluid (1): getAABB

### world/entity/vehicle/boat (2)

- [ ] AbstractBoat (16): number 11.0, number 71, number 72, number 0.005, setInitialPos, controlBoat
- [ ] Boat (3): number 3.0

### server/players (3)

- [ ] PlayerList (15): updateEntireScoreboard, addWorldborderListener, loadPlayerData, canPlayerLogin, disconnectAllPlayersWithProfile, broadcastSystemToTeam
- [ ] StoredUserList (3): add, clear, removeExpired
- [ ] BanListEntry (1): serialize

### world/item/enchantment (3)

- [ ] Enchantment (11): number 1024, number 255, getSlotItems, getFullname, isImmuneToDamage, modifyUnfilteredValue
- [ ] EnchantmentHelper (6): runIterationOnEquipment, doPostAttackEffectsWithItemSourceOnBreak, getHighestLevel, getRandomItemWith, getEnchantmentCost, isEnchantmentCompatible
- [ ] ItemEnchantments (2): addToTooltip, getTagOrEmpty

### world/entity/animal/wolf (1)

- [ ] Wolf (18): number 56, number 1.5393804, number 0.55, ParticleTypes.SPLASH, getTexture, applyImplicitComponents

### world/phys (3)

- [ ] AABB (11): number 1.0E-7, inflate, minmax, clip, getDirection, clipPoint
- [ ] Vec3 (5): distanceToSqr, xRot, zRot, directionFromRotation, align
- [ ] BlockHitResult (2): decode, encode

### world/entity/ai/attributes (4)

- [ ] AttributeInstance (7): setBaseValue, addModifier, addOrUpdateTransientModifier, addPermanentModifiers, removeModifiers, getValue
- [ ] AttributeMap (7): onAttributeModified, addTransientAttributeModifiers, removeAttributeModifiers, assignAllValues, assignBaseValues, assignPermanentModifiers
- [ ] AttributeSupplier (3): getAttributeInstance, getModifierValue, createInstance
- [ ] Attribute (1): getStyle

### world/entity/animal/bee (1)

- [ ] Bee (17): number 0.33333334, ParticleTypes.FALLING_NECTAR, doesHiveHaveSpace, getBeehiveBlockEntity, alertOther, findPos

### commands (2)

- [ ] CommandSourceStack (12): number 180, withLevel, getEntityOrException, getPlayerOrException, shouldFilterMessageTo, sendChatMessage
- [ ] Commands (5): registerVanillaCommands, finishParsing, createValidator, validateParseResults, getParseException

### world/entity/projectile/arrow (3)

- [ ] AbstractArrow (12): number 2147483647, ParticleTypes.CRIT, hitTargetsOrDeflectSelf, resetPiercedEntities, hitBlockEnchantmentEffects, tryPickup
- [ ] Arrow (3): number 600
- [ ] ThrownTrident (2): isAcceptibleReturnOwner, hitBlockEnchantmentEffects

### world (5)

- [ ] SimpleContainer (10): removeItem, removeItemType, canAddItem, removeItemNoUpdate, fillStackedContents, moveItemToEmptySlots
- [ ] Containers (3): number 0.05
- [ ] DifficultyInstance (2): getSpecialMultiplier, calculateDifficulty
- [ ] CompoundContainer (1): setItem
- [ ] Container (1): countItem

### world/item/equipment (1)

- [ ] Equippable (16): SoundEvents.LLAMA_SWAG, SoundEvents.LLAMA_CARPET_UNEQUIP, SoundEvents.SADDLE_UNEQUIP, SoundEvents.HARNESS_EQUIP, SoundEvents.HARNESS_UNEQUIP, equipOnTarget

### server/jsonrpc (2)

- [ ] Connection (11): number 5000, exceptionCaught, channelRead0, handleBatchRequest, sendRequest, handleIncomingRequest
- [ ] ManagementServer (5): number 65536, scheduleHeartbeat, initChannel

### world/entity/animal/camel (1)

- [ ] Camel (15): number 50, number 22.2222, number 1.4285, ParticleTypes.HAPPY_VILLAGER, tickRidden, executeRidersJump

### world/entity/player (1)

- [ ] Inventory (14): getFreeSlot, addAndPickItem, pickSlot, findSlotMatchingItem, findSlotMatchingCraftingIngredient, getSuitableHotbarSlot

### world/entity/animal/rabbit (1)

- [ ] Rabbit (14): number 180, number 20, number 100, getJumpPower, playAttackSound, applyImplicitComponent

### world/level/pathfinder (6)

- [ ] Node (4): number 255, createDebugStreamCodec
- [ ] PathTypeCache (3): number 4095
- [ ] WalkNodeEvaluator (3): getPathTypeStatic, checkNeighbourBlocks, getPathTypeFromState
- [ ] BinaryHeap (2): upHeap, downHeap
- [ ] FlyNodeEvaluator (1): iteratePathfindingStartNodeCandidatePositions
- [ ] Path (1): DebugData

### world/ticks (1)

- [ ] LevelTicks (13): addContainer, removeContainer, collectTicks, sortContainersToTick, drainContainers, rescheduleLeftoverContainers

### server/rcon/thread (1)

- [ ] RconClient (13): number 10, number 4, number 3, number 1248, closeSocket

### world/entity/animal/sheep (1)

- [ ] Sheep (13): number 15, number 240, number 16, number 17, applyImplicitComponent

### commands/arguments/selector (2)

- [ ] EntitySelectorParser (11): number 359.0, getSelector, createAabb, finalizePredicates, createRotationPredicate, shouldInvertValue
- [ ] EntitySelector (2): findEntitySuggestions, getPredicate

### world/scores (3)

- [ ] Scoreboard (10): setLocked, listPlayerScores, resetAllPlayerScores, resetSinglePlayerScore, addPlayerTeam, removePlayerTeam
- [ ] PlayerTeam (2): setDisplayName, packOptions
- [ ] ScoreboardSaveData (1): setData

### world/item/crafting (4)

- [ ] RecipeManager (7): finalizeRecipeLoading, listDisplaysForRecipe, createCheck, getRecipeFor, unpackRecipeInfo, forSingleInput
- [ ] ShapedRecipePattern (4): unpack, firstNonEmpty, lastNonEmpty, matches
- [ ] DyeRecipe (1): assemble
- [ ] ImbueRecipe (1): assemble

### world/entity/animal/feline (1)

- [ ] Cat (12): number 1.33, number 11, number 180, applyImplicitComponents, applyImplicitComponent, reassessTameGoals

### world/attribute (2)

- [ ] EnvironmentAttributeSystem (11): bakeLayerSampler, addDynamicLayers, describeModifier, kindName, addConstantLayer, addConstantEntry
- [ ] WeatherAttributes (1): addBuiltinLayers

### world/entity/ai (1)

- [ ] Brain (11): accept, getMemorySlot, eraseMemory, setMemoryInternal, checkMemory, getRunningBehaviors

### world/entity/ai/village/poi (1)

- [ ] PoiManager (11): number 16, number 6, getInSquare, take, checkConsistencyWithBlocks, updateFromSection

### world/level/levelgen/structure/structures (1)

- [ ] NetherFortressStructure (10): number 64, number 48, number 70, generatePieces

### world/entity/animal (2)

- [ ] Animal (7): number 0.02, number 18, finalizeSpawnChildFromBreeding
- [ ] AgeableWaterCreature (3): number 300

### world/entity/animal/frog (3)

- [ ] Tadpole (6): number 40, ParticleTypes.HAPPY_VILLAGER
- [ ] ShootTongue (3): number 3
- [ ] Frog (1): applyImplicitComponent

### commands/arguments (5)

- [ ] MessageArgument (3): resolveSignedMessage, toComponent, parseText
- [ ] ResourceArgument (3): getResource, getSummonableEntityType, getLearnableRecipe
- [ ] ResourceOrTagArgument (2): getResourceOrTag, parse
- [ ] EntityAnchorArgument (1): parse
- [ ] ResourceOrIdArgument (1): createGrammar

### server/packs (1)

- [ ] FilePackResources (9): number 47, getNamespaces, extractNamespace, listResources, getOrCreateZipFile, close

### world/entity/animal/nautilus (1)

- [ ] Nautilus (9): number 300, number 20, getBreedOffspring, handleAirSupply, baseTick

### world/entity/animal/polarbear (1)

- [ ] PolarBear (9): number 0.98, number 8.0, finalizeSpawn, alertOther, canUse

### world/entity/animal/turtle (1)

- [ ] Turtle (9): number 1025, number 6000, number 180

### world/entity/monster/cubemob (1)

- [ ] SulfurCube (9): ParticleTypes.SULFUR_CUBE_GOO, collectEquipmentChanges, setSpawnSize, getBreedOffspring, applyImplicitComponent, stopNavigation

### world/level/block/grower (1)

- [ ] TreeGrower (9): number 818, number 260, isTwoByTwoSapling, getMinimumHeight, findTwoByTwoSaplingPos

### world/entity/ai/sensing (4)

- [ ] NearestBedSensor (6): number 20, number 48
- [ ] GolemSensor (1): checkForNearbyGolem
- [ ] MobSensor (1): checkForMobsNearby
- [ ] Sensor (1): updateTargetingConditionRanges

### world/level/block/entity/trialspawner (2)

- [ ] TrialSpawner (6): number 1.2, number 128
- [ ] TrialSpawnerState (3): spawnOminousOminousItemSpawner, calculatePositionAbove, selectEntityToSpawnItemAbove

### world/entity/item (3)

- [ ] ItemEntity (4): number 5999, restoreFrom
- [ ] PrimedTnt (3): ParticleTypes.SMOKE
- [ ] FallingBlockEntity (2): addAdditionalSaveData, readAdditionalSaveData

### world/level/storage/loot/functions (8)

- [ ] CopyCustomDataFunction (2): CopyOperation, apply
- [ ] ListOperation (1): apply
- [ ] SetAttributesFunction (1): updateModifiers
- [ ] SetBookCoverFunction (1): apply
- [ ] SetCustomModelDataFunction (1): apply
- [ ] SetFireworkExplosionFunction (1): apply
- [ ] SetLoreFunction (1): updateLore
- [ ] SetNameFunction (1): createResolver

### server/bossevents (1)

- [ ] CustomBossEvent (8): number 100, addPlayer, removePlayer, removeAllPlayers, setPlayers, onPlayerConnect

### world/entity/ai/behavior/declarative (1)

- [ ] BehaviorBuilder (8): create, getRequiredMemories, lift1, tryTrigger, map, ap2

### world/entity/projectile/hurtingprojectile (4)

- [ ] DragonFireball (3): number 0.25
- [ ] LargeFireball (2): killFromHeight, onHitEntity
- [ ] SmallFireball (2): onHitEntity, onHitBlock
- [ ] WitherSkull (1): onHitEntity

### world/timeline (1)

- [ ] Timeline (7): validateRegistry, validateInternal, getPeriodCount, registerTimeMarkers, createTrackSampler, TimeMarkerInfo

### world/entity/animal/axolotl (1)

- [ ] Axolotl (7): number 24000, tickBabyAnimations, soloAnimation, tickAdultAnimations, applyImplicitComponent

### world/entity/animal/armadillo (2)

- [ ] Armadillo (4): number 32, createBodyControl
- [ ] ArmadilloAi (3): number 64

### world/entity/monster/zombie (3)

- [ ] Husk (3): number 0.55
- [ ] RangedZombie (3): number 0.3333333333333333
- [ ] Frostbite (1): getRangedAttackIntervalMax

### world/entity/decoration/painting (1)

- [ ] Painting (6): SoundEvents.PAINTING_PLACE, applyImplicitComponent, create, readAdditionalSaveData

### world/level/saveddata/maps (1)

- [ ] MapItemSavedData (6): mapMatcher, decorationTypeForPlayerOutsideMap, getHoldingPlayer, addClientSideDecorations, applyToMap, createPatch

### server/packs/repository (2)

- [ ] PackRepository (5): displayPackList, discoverAvailable, addPack, removePack, rebuildSelected
- [ ] PackDetector (1): detectPackResources

### advancements/predicates (3)

- [ ] StatePropertiesPredicate (4): checkState, PropertyMatcher, ExactMatcher, RangedMatcher
- [ ] LocationPredicate (1): PositionPredicate
- [ ] MobEffectsPredicate (1): MobEffectInstancePredicate

### world/entity/raid (2)

- [ ] Raids (4): number 200, getId
- [ ] Raid (2): validPlayer, getBannerComponentPatch

### util/random (1)

- [ ] WeightedRandom (5): number 2147483647, getTotalWeight, getWeightedItem

### world/scores/criteria (1)

- [ ] ObjectiveCriteria (5): number 58, registerForEveryTeamColor, byName

### world/entity/animal/chicken (1)

- [ ] Chicken (5): number 0.9, applyImplicitComponent, positionRider

### world/entity/animal/pig (1)

- [ ] Pig (5): number 0.225, getControllingPassenger, applyImplicitComponent

### world/entity/projectile/throwableitemprojectile (1)

- [ ] ThrownEnderpearl (5): deregisterFromCurrentOwner, registerToCurrentOwner, isAllowedToTeleportOwner, onInsideBlock, onRemoval

### util/crypto (2)

- [ ] SessionKeyExchange (4): createKeyPair, pickA, pickB, rekeyIfNeeded
- [ ] StreamCryptoUtils (1): getCipher

### world/entity/monster/creaking (2)

- [ ] Creaking (4): number 1024.0, getPathType
- [ ] CreakingAi (1): isAttackTargetStillValid

### world/level/gameevent/vibrations (2)

- [ ] VibrationSystem (3): trySelectAndScheduleVibration, tryReloadVibrationParticle, areAdjacentChunksTicking
- [ ] VibrationSelector (2): shouldReplaceVibration, chosenCandidate

### world/entity/ai/goal/target (2)

- [ ] HurtByTargetGoal (3): canUse, start, alertOthers
- [ ] NearestAttackableTargetGoal (2): canUse, findTarget

### core/component (1)

- [ ] BlockTransformer (4): number 11, BlockTransformData

### world/entity/animal/panda (1)

- [ ] Panda (4): number 11, alertOther

### world/entity/monster/skeleton (1)

- [ ] AbstractSkeleton (4): number 0.3333333333333333, onEquipItem

### advancements (2)

- [ ] AdvancementProgress (3): getPercent, getProgressText, compareTo
- [ ] Advancement (1): decorateName

### core/particles (2)

- [ ] SpellParticleOption (3): number 255.0
- [ ] ParticleTypes (1): register

### world/entity/monster (2)

- [ ] PatrollingMonster (3): number 1000
- [ ] Silverfish (1): notifyHurt

### world/item/trading (2)

- [ ] MerchantOffer (3): satisfiedBy, writeToStream, createFromStream
- [ ] VillagerTrade (1): validate

### world/level/gameevent (2)

- [ ] GameEvent (3): number 16
- [ ] GameEventDispatcher (1): handleGameEventMessagesInQueue

### world/entity/animal/cow (2)

- [ ] MushroomCow (3): thunderHit, applyImplicitComponent, getOffspringVariant
- [ ] Cow (1): applyImplicitComponent

### world/level/storage/loot (4)

- [ ] BuiltInLootTables (1): register
- [ ] LootContext (1): getByName
- [ ] LootContextArg (1): anyOf
- [ ] LootTable (1): getRandomItemsRaw

### world/waypoints (1)

- [ ] Waypoint (3): number 13619152

### server/commands/data (1)

- [ ] BlockDataAccessor (3): number 3

### server/packs/resources (1)

- [ ] MultiPackResourceManager (3): getPackFilterSection, listResources, listResourceStacks

### world/level/border (1)

- [ ] WorldBorder (3): setSafeZone, setWarningBlocks, updateBox

### world/entity/animal/dolphin (1)

- [ ] Dolphin (3): number 38

### world/entity/animal/squid (1)

- [ ] GlowSquid (3): number 0.6

### world/entity/monster/piglin (1)

- [ ] PiglinAi (3): holdInOffhand, removeOneItemFromItemEntity, getSoundForActivity

### world/entity/monster/spider (1)

- [ ] CaveSpider (3): number 12.0

### world/entity/ai/behavior/warden (1)

- [ ] SonicBoom (3): number 62

### advancements/predicates/entity (2)

- [ ] PlayerPredicate (2): AdvancementDonePredicate, AdvancementCriterionsPredicate
- [ ] EntityPredicate (1): combine

### world/entity/ai/navigation (2)

- [ ] PathNavigation (2): resetTimeout, advancePath
- [ ] WaterBoundPathNavigation (1): createPathFinder

### world/level/storage/loot/predicates (2)

- [ ] LootItemCondition (2): validateConstantConditions, ConstantConditionEvaluationContext
- [ ] EntityHasScoreCondition (1): hasScore

### server/waypoints (1)

- [ ] ServerWaypointManager (2): addPlayer, remakeConnections

### world/clock (1)

- [ ] ServerClockManager (2): getInstance, moveToTimeMarker

### world/entity/vehicle (1)

- [ ] DismountHelper (2): offsetsForDirection, findCeilingFrom

### world/entity/ai/gossip (1)

- [ ] GossipContainer (2): getGossipEntries, makeSureValueIsntTooLowOrTooHigh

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

### world/entity/monster/hoglin (1)

- [ ] HoglinAi (1): getSoundForActivity

### world/level/block/state/pattern (1)

- [ ] BlockPattern (1): translateAndRotate

### world/level/block/state/properties (1)

- [ ] RotationSegment (1): convertToDirection

## Rust 대응 없음 (1806)

미구현만 있는 게 아닙니다: 다른 이름으로 구현된 것, 클라이언트 전용, 코덱/데이터 클래스가 섞여 있습니다.

- **advancements** (3): AdvancementNode, AdvancementTree, TreeNodePosition
- **advancements/predicates** (7): BlockPredicate, CollectionContentsPredicate, CollectionCountsPredicate, DataComponentMatchers, FluidPredicate, FoodPredicate, LightPredicate
- **advancements/predicates/entity** (3): EntityEquipmentPredicate, EntityFlagsPredicate, EntitySubPredicates
- **advancements/triggers** (12): ChangeDimensionTrigger, ConstructBeaconTrigger, ConsumeItemTrigger, EffectsChangedTrigger, FilledBucketTrigger, ImpossibleTrigger, PlayerTrigger, RecipeUnlockedTrigger, ShotCrossbowTrigger, SpearMobsTrigger, StartRidingTrigger, UsedTotemTrigger
- **commands** (11): ArgumentUtils, ArgumentVisitor, BrigadierExceptions, CacheableFunction, CommandBox, CommandPermissionLevels, ParseBox, ParserUtils, PlaceholderRegistries, ServerPlayerSuggestionContext, SuggestionBox
- **commands/arguments** (44): AngleArgument, BooleanArgument, BrigadierWrapperArgument, CompoundTagArgument, ContextFloatProviderArgument, ContextIntProviderArgument, DialogArgument, DimensionArgument, DoubleArgument, EntityArgument, FeatureArgument, FloatArgument, GameModeArgument, GameProfileArgument, HeightmapTypeArgument, HexColorArgument, IdentifierArgument, IntegerArgument, LongArgument, LootModifierArgument, LootPredicateArgument, LootTableArgument, NbtPathArgument, NbtTagArgument, ObjectiveCriteriaArgument, OperationArgument, ParticleArgument, RangeArgument, ResourceSelectorArgument, ScoreHolderArgument, SerializableArgumentTypes, SlotArgument, SlotsArgument, StringArgument, StringRepresentableArgument, SwingAnimationArgument, TeamArgument, TeamColorArgument, TemplateMirrorArgument, TemplateRotationArgument, TimeArgument, UuidArgument, ValidatableResourceOrIdArgument, ValidationWrapper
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
- **core/particles** (12): BlockParticleOption, ColorParticleOption, DustColorTransitionOptions, DustParticleOptions, ItemParticleOption, ParticleLimit, ParticleType, PowerParticleOption, ScalableParticleOptionsBase, ShriekParticleOption, SimpleParticleType, VibrationParticleOption
- **core/registries** (5): BootstrapRegistry, BuiltInRegistries, BuiltinRegistryBuilder, ConcurrentHolderGetter, PatchedRegistry
- **core/registries/codec** (4): HolderSetCodec, RegistryCodecs, RegistryFileCodec, RegistryFixedCodec
- **data/worldgen** (25): AbandonedCampStructurePools, AncientCityStructurePieces, AncientCityStructurePools, BastionBridgePools, BastionHoglinStablePools, BastionHousingUnitsPools, BastionPieces, BastionSharedPools, BastionTreasureRoomPools, BiomeDefaultFeatures, DesertVillagePools, DimensionTypes, NoiseData, PillagerOutpostPools, PlainVillagePools, Pools, ProcessorLists, SavannaVillagePools, SnowyVillagePools, Structures, TaigaVillagePools, TerrainProvider, TrailRuinsStructurePools, TrialChambersStructurePools, VillagePools
- **data/worldgen/biome** (4): BiomeData, EndBiomes, NetherBiomes, OverworldBiomes
- **data/worldgen/features** (10): AquaticFeatures, CaveFeatures, EndFeatures, FeatureUtils, MiscOverworldFeatures, NetherFeatures, OreFeatures, PileFeatures, TreeFeatures, VegetationFeatures
- **data/worldgen/material** (5): EndMaterialRules, NetherMaterialRules, OverworldMaterialRules, VanillaMaterialConditions, VanillaMaterialRules
- **data/worldgen/placement** (10): AquaticPlacements, CavePlacements, EndPlacements, MiscOverworldPlacements, NetherPlacements, OrePlacements, PlacementUtils, TreePlacements, VegetationPlacements, VillagePlacements
- **server** (12): Bootstrap, ChainedJsonException, DebugLoggedPrintStream, Eula, LoggedPrintStream, PlayerAdvancements, ReloadableServerRegistries, ReloadableServerResources, RunningOnDifferentThreadException, SuppressedExceptionCollector, TickTask, WorldLoader
- **server/advancements** (1): AdvancementVisibilityEvaluator
- **server/bossevents** (1): CustomBossEvents
- **server/chase** (2): ChaseClient, ChaseServer
- **server/commands** (79): AdvancementCommands, AttributeCommand, BanIpCommands, BanListCommands, BanPlayerCommands, BossBarCommands, ChaseCommand, ClearInventoryCommands, CloneCommands, ComputeCommand, DamageCommand, DeOpCommands, DebugCommand, DebugConfigCommand, DebugMobSpawningCommand, DebugPathCommand, DefaultGameModeCommands, DialogCommand, DifficultyCommand, EmoteCommands, EnchantCommand, EnvironmentAttributeCommand, ExperienceCommand, FetchProfileCommand, FillCommand, ForceLoadCommand, GameModeCommand, GameRuleCommand, HelpCommand, JfrCommand, KickCommand, KillCommand, ListPlayersCommand, OpCommand, PardonCommand, PardonIpCommand, ParticleCommand, PerfCommand, PlaceCommand, PlaySoundCommand, PostEffectCommand, PublishCommand, RaidCommand, RandomCommand, RecipeCommand, ReloadCommand, RideCommand, RotateCommand, SaveAllCommand, SaveOffCommand, SaveOnCommand, SayCommand, ScheduleCommand, ScoreboardCommand, SeedCommand, ServerPackCommand, SetBlockCommand, SetPlayerIdleTimeoutCommand, SetSpawnCommand, SetWorldSpawnCommand, SpawnArmorTrimsCommand, SpectateCommand, StopCommand, StopSoundCommand, StopwatchCommand, SummonCommand, SwingCommand, TagCommand, TeamCommand, TeleportCommand, TellRawCommand, TitleCommand, TransferCommand, TriggerCommand, UnpublishCommand, WardenSpawnTrackerCommand, WeatherCommand, WhitelistCommand, WorldBorderCommand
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
- **server/players** (12): CachedUserNameToIdResolver, IpBanList, IpBanListEntry, OldUsersConverter, ProfileResolver, ServerOpList, ServerOpListEntry, StoredUserEntry, UserBanList, UserBanListEntry, UserWhiteList, UserWhiteListEntry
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
- **world/effect** (4): BadOmenMobEffect, InstantaneousMobEffect, MobEffectIds, MobEffects
- **world/entity** (14): AbstractInterpolationHandler, AnimationState, Avatar, ElytraAnimationState, EntityAttachments, EntityEvent, EntityTypeIds, InsideBlockEffectApplier, InterpolationHandler, LinearInterpolationHandler, SpawnPlacements, SteppedInterpolationHandler, SulfurCubeArchetypes, WalkAnimationState
- **world/entity/ai/attributes** (1): DefaultAttributes
- **world/entity/ai/behavior** (6): LongJumpToPreferredBlock, LongJumpUtil, RunOne, TriggerGate, TryFindLandNearLiquid, VillagerGoalPackages
- **world/entity/ai/behavior/declarative** (1): MemoryAccessor
- **world/entity/ai/control** (1): StandardLookControl
- **world/entity/ai/goal** (9): EatBlockGoal, FloatGoal, JumpGoal, LandOnOwnersShoulderGoal, LookAtPlayerGoal, MoveToBlockGoal, SwellGoal, WaterAvoidingRandomStrollGoal, WrappedGoal
- **world/entity/ai/goal/target** (1): ResetUniversalAngerTargetGoal
- **world/entity/ai/memory** (1): MemoryMap
- **world/entity/ai/sensing** (1): NearestVisibleLivingEntitySensor
- **world/entity/ai/village/poi** (4): PoiRecord, PoiSection, PoiTypeIds, PoiTypes
- **world/entity/ambient** (1): AmbientCreature
- **world/entity/animal/allay** (1): AllayAi
- **world/entity/animal/camel** (2): CamelAi, CamelHusk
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
- **world/entity/decoration** (2): GlowItemFrame, LeashFenceKnotEntity
- **world/entity/decoration/painting** (1): PaintingVariants
- **world/entity/monster/piglin** (6): RememberIfHoglinWasKilled, StartAdmiringItemIfSeen, StartHuntingHoglin, StopAdmiringIfItemTooFarAway, StopAdmiringIfTiredOfTryingToReachItem, StopHoldingItemIfNoLongerAdmiring
- **world/entity/npc** (1): ClientSideMerchant
- **world/entity/npc/villager** (1): VillagerType
- **world/entity/player** (4): PlayerEquipment, ProfilePublicKey, StackedContents, StackedItemContents
- **world/entity/projectile** (1): ThrowableProjectile
- **world/entity/projectile/arrow** (1): SpectralArrow
- **world/entity/projectile/hurtingprojectile/windcharge** (2): AbstractWindCharge, BreezeWindCharge
- **world/entity/projectile/throwableitemprojectile** (5): ThrowableItemProjectile, ThrownEgg, ThrownExperienceBottle, ThrownLingeringPotion, ThrownSplashPotion
- **world/entity/variant** (2): SpawnConditions, VariantUtils
- **world/entity/vehicle/boat** (4): AbstractChestBoat, ChestBoat, ChestRaft, Raft
- **world/entity/vehicle/minecart** (1): AbstractMinecartContainer
- **world/flag** (4): FeatureFlag, FeatureFlagRegistry, FeatureFlagSet, FeatureFlagUniverse
- **world/food** (2): FoodConstants, Foods
- **world/inventory** (33): AbstractCraftingMenu, AbstractFurnaceMenu, AnvilMenu, BlastFurnaceMenu, ChestMenu, DataSlot, DispenserMenu, FurnaceFuelSlot, FurnaceMenu, FurnaceResultSlot, GrindstoneMenu, HopperMenu, HorseInventoryMenu, InventoryMenu, ItemCombinerMenu, ItemCombinerMenuSlotDefinition, LecternMenu, LoomMenu, MenuType, MerchantContainer, MerchantMenu, NautilusInventoryMenu, PlayerEnderChestContainer, RecipeBookMenu, RemoteSlot, ShulkerBoxMenu, ShulkerBoxSlot, SimpleContainerData, SlotRanges, SmithingMenu, SmokerMenu, StonecutterMenu, TransientCraftingContainer
- **world/item** (19): AdventureModePredicate, AirItem, ArrayItemProvider, CreativeModeTab, CreativeModeTabs, DoubleHighBlockItem, EnderpearlItem, FoodOnAStickItem, GlowInkSacItem, ItemStackLinkedSet, JukeboxSongPlayer, MobBucketItem, PlayerHeadItem, ServerItemCooldowns, SmithingTemplateItem, SpectralArrowItem, ThrowablePotionItem, TippedArrowItem, WrittenBookItem
- **world/item/alchemy** (1): PotionIds
- **world/item/component** (6): BlockTransformers, ChargedProjectiles, Consumables, ItemAttributeModifiers, ResolvableProfile, SimpleMutableContainer
- **world/item/context** (1): UseOnContext
- **world/item/crafting** (32): AbstractCookingRecipe, BannerDuplicateRecipe, BlastingRecipe, BookCloningRecipe, BrewingRecipe, CampfireCookingRecipe, CraftingInput, CustomRecipe, DecoratedPotRecipe, FireworkRocketRecipe, FireworkStarFadeRecipe, FireworkStarRecipe, Ingredient, MapExtendingRecipe, NormalCraftingRecipe, PlacementInfo, RecipeBookCategories, RecipeBookCategory, RecipeCache, RecipeMap, RecipeSerializers, RepairItemRecipe, ShapedRecipe, ShapelessRecipe, ShieldDecorationRecipe, SimpleSmithingRecipe, SingleItemRecipe, SmeltingRecipe, SmithingTrimRecipe, SmokingRecipe, StonecutterRecipe, TransmuteRecipe
- **world/item/crafting/display** (4): RecipeDisplays, SlotDisplay, SlotDisplayContext, SlotDisplays
- **world/item/enchantment** (1): Enchantments
- **world/item/equipment** (1): EquipmentAsset
- **world/item/equipment/trim** (2): TrimMaterials, TrimPatterns
- **world/item/slot** (9): CompositeSlotSource, ContentsSlotSource, CountingModifier, FilteredSlotSource, GroupSlotSource, LimitSlotSource, RangeSlotSource, TrackingSlotSelector, TransformedSlotSource
- **world/item/trading** (4): MerchantOffers, TradeRebalanceVillagerTrades, TradeSets, VillagerTrades
- **world/level** (9): ClipBlockStateContext, DataPackConfig, DryFoliageColor, EmptyStructureManager, EntityBasedExplosionDamageCalculator, FoliageColor, GrassColor, PathNavigationRegion, TicketStorage
- **world/level/biome** (17): BiomeGenerationSettings, BiomeSource, BiomeSources, BiomeSpecialEffects, Biomes, CachedChunkBiomeResolver, CheckerboardColumnBiomeSource, Climate, FeatureSorter, FixedBiomeSource, MobSpawnSettings, MultiNoiseBiomeSource, MultiNoiseBiomeSourceParameterList, MultiNoiseBiomeSourceParameterLists, NoiseBiomeChunk, OverworldBiomeBuilder, TheEndBiomeSource
- **world/level/block** (84): AbstractBannerBlock, AbstractCauldronBlock, AbstractChestBlock, AbstractFurnaceBlock, AbstractSkullBlock, AirBlock, AmethystClusterBlock, BambooStalkBlock, BaseCoralFanBlock, BaseCoralPlantBlock, BaseCoralPlantTypeBlock, BaseCoralWallFanBlock, BasePressurePlateBlock, BaseTorchBlock, CaveVinesPlantBlock, CeilingHangingSignBlock, ColoredFallingBlock, CoralWallFanBlock, CrossCollisionBlock, CryingObsidianBlock, DirectionalBlock, DoublePlantBlock, DropExperienceEntityBlock, FaceAttachedHorizontalDirectionalBlock, FallingParticlesLeavesBlock, FireflyBushBlock, FlowerBedBlock, GrowingPlantBlock, GrowingPlantBodyBlock, GrowingPlantHeadBlock, HalfTransparentBlock, HangingMossBlock, HeavyCoreBlock, HorizontalDirectionalBlock, InfestedRotatedPillarBlock, KelpPlantBlock, LavaCauldronBlock, MangroveLeavesBlock, MossyCarpetBlock, MultifaceSpreadeableBlock, MushroomBlock, NetherFungusBlock, NetherRootsBlock, NetherVines, PiglinWallSkullBlock, PipeBlock, PlayerHeadBlock, PlayerWallHeadBlock, PointedDripstoneBlock, PoweredBlock, RedStoneOreBlock, RedstoneWallTorchBlock, RodBlock, RotatedPillarBlock, SandBlock, ShortDryGrassBlock, StainedGlassBlock, StainedGlassPaneBlock, StandingSignBlock, SulfurSpikeBlock, TallDryGrassBlock, TallFlowerBlock, TallGrassBlock, TintedParticleLeavesBlock, TransparentBlock, TripWireBlock, TwistingVinesPlantBlock, UntintedParticleLeavesBlock, VegetationBlock, WallBannerBlock, WallSignBlock, WallTorchBlock, WaterloggedTransparentBlock, WeatheringCopperBarsBlock, WeatheringCopperBulbBlock, WeatheringCopperChestBlock, WeatheringCopperFullBlock, WeatheringCopperGolemStatueBlock, WeatheringLanternBlock, WeatheringLightningRodBlock, WebBlock, WeepingVinesPlantBlock, WitherWallSkullBlock, WoolCarpetBlock
- **world/level/block/entity** (10): BannerPatternLayers, BannerPatterns, BeaconBeamOwner, BlockEntityType, BlockEntityTypeIds, BlockEntityTypes, ChestLidController, DecoratedPotPatterns, TheEndGatewayBlockEntity, TheEndPortalBlockEntity
- **world/level/block/entity/trialspawner** (1): TrialSpawnerConfigs
- **world/level/block/entity/vault** (1): VaultClientData
- **world/level/block/piston** (1): PistonStructureResolver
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
- **world/level/dimension/end** (1): EnderDragonFight
- **world/level/entity** (8): ChunkEntities, EntityLookup, EntitySection, EntitySectionStorage, EntityTickList, LevelEntityGetterAdapter, PersistentEntitySectionManager, TransientEntitySectionManager
- **world/level/gameevent** (4): BlockPositionSource, DynamicGameEventListener, EntityPositionSource, EuclideanGameEventListenerRegistry
- **world/level/gamerules** (2): GameRule, GameRuleMap
- **world/level/levelgen** (26): Aquifer, Beardifier, ChunkTerrainBuilder, Column, DebugLevelSource, Density, FlatLevelSource, GenerationStep, GeodeCrackSettings, GeodeLayerSettings, LegacyRandomSource, MarsagliaPolarGaussian, NoiseChunk, NoiseColumn, NoiseRouterData, NoiseSpawnFinder, Noises, RandomState, RetroGen, SingleThreadedRandomSource, SurfaceExtensions, ThreadSafeLegacyRandomSource, WorldGenSettings, WorldOptions, Xoroshiro128PlusPlus, XoroshiroRandomSource
- **world/level/levelgen/blending** (2): Blender, BlendingData
- **world/level/levelgen/blockpredicates** (15): AllOfPredicate, AnyOfPredicate, CombiningPredicate, HasSturdyFacePredicate, InsideWorldBoundsPredicate, MatchingBiomesPredicate, MatchingBlockTagPredicate, MatchingBlocksPredicate, MatchingFluidsPredicate, NotPredicate, ReplaceablePredicate, SolidPredicate, StateTestingPredicate, TrueBlockPredicate, WouldSurvivePredicate
- **world/level/levelgen/densityfunction** (6): DensityBuffer, DensityBufferPool, DensityFunctionCompiler, DensityFunctions, SamplerContext, ScopedDensityBuffer
- **world/level/levelgen/densityfunction/op** (1): SplineFunction
- **world/level/levelgen/densityfunction/op/upscale** (1): Upscaler
- **world/level/levelgen/feature** (11): AbstractOreFeature, EndSpikeFeature, FallenTreeFeature, FeatureCountTracker, LargeSpeleothemFeature, OreFeature, ScatteredOreFeature, SpeleothemUtils, TreeFeature, VegetationPatchFeature, WaterloggedVegetationPatchFeature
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
- **world/level/levelgen/structure/pieces** (1): StructurePiecesBuilder
- **world/level/levelgen/structure/placement** (4): AbstractSpreadingStructurePlacement, ConcentricRingsStructurePlacement, DimensionOriginStructurePlacement, RandomSpreadStructurePlacement
- **world/level/levelgen/structure/pools** (9): EmptyPoolElement, FeaturePoolElement, JigsawJunction, JigsawPlacement, LegacySinglePoolElement, ListPoolElement, SinglePoolElement, StructurePoolElement, StructureTemplatePool
- **world/level/levelgen/structure/pools/alias** (1): PoolAliasBindings
- **world/level/levelgen/structure/structures** (30): BuriedTreasurePieces, BuriedTreasureStructure, DesertPyramidPiece, DesertPyramidStructure, EndCityPieces, EndCityStructure, IglooPieces, IglooStructure, JigsawStructure, JungleTemplePiece, JungleTempleStructure, MineshaftPieces, MineshaftStructure, NetherFortressPieces, NetherFossilPieces, NetherFossilStructure, OceanMonumentPieces, OceanMonumentStructure, OceanRuinPieces, OceanRuinStructure, RuinedPortalPiece, RuinedPortalStructure, ShipwreckPieces, ShipwreckStructure, StrongholdPieces, StrongholdStructure, SwampHutPiece, SwampHutStructure, WoodlandMansionPieces, WoodlandMansionStructure
- **world/level/levelgen/structure/templatesystem** (20): AxisAlignedLinearPosTest, BlackstoneReplaceProcessor, BlockAgeProcessor, BlockIgnoreProcessor, BlockRotProcessor, CappedProcessor, GravityProcessor, JigsawReplacementProcessor, LavaSubmergedBlockProcessor, LinearPosTest, NopProcessor, PosAlwaysTrueTest, PosRuleTest, ProcessorRule, RuleProcessor, RuleTestTypes, StructurePlaceSettings, StructureProcessorList, StructureProcessorTypes, StructureTemplateManager
- **world/level/levelgen/structure/templatesystem/loader** (4): DirectoryTemplateSource, ResourceManagerTemplateSource, TemplatePathFactory, TemplateSource
- **world/level/levelgen/structure/templatesystem/rule/blockentity** (3): AppendLoot, AppendStatic, Passthrough
- **world/level/levelgen/synth** (8): GradientNoise, LegacyFbmInitializer, NoiseStack, NoiseUtils, NormalNoise, PerlinNoise, SimplexNoise, SmearedPerlinNoise
- **world/level/lighting** (12): BlockLightEngine, BlockLightSectionStorage, ChunkSkyLightSources, DataLayerStorageMap, DynamicGraphMinFixedPoint, LayerLightSectionStorage, LevelLightEngine, LeveledPriorityQueue, LightEngine, SkyLightEngine, SkyLightSectionStorage, SpatialLongSet
- **world/level/material** (1): FluidIds
- **world/level/portal** (2): PortalForcer, PortalShape
- **world/level/redstone** (7): CollectingNeighborUpdater, DefaultRedstoneWireEvaluator, ExperimentalRedstoneUtils, ExperimentalRedstoneWireEvaluator, InstantNeighborUpdater, Orientation, RedstoneWireEvaluator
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
- **world/phys** (3): EntityHitResult, HitResult, Vec2
- **world/phys/shapes** (14): ArrayVoxelShape, BitSetDiscreteVoxelShape, CubePointRange, CubeVoxelShape, DiscreteCubeMerger, DiscreteVoxelShape, EntityCollisionContext, IdenticalMerger, IndirectMerger, NonOverlappingMerger, OffsetDoubleList, PositionCollisionContext, SliceShape, SubShape
- **world/scores** (2): PlayerScores, Score
- **world/ticks** (4): BlackholeTickAccess, LevelChunkTicks, ProtoChunkTicks, WorldGenTickAccess
- **world/timeline** (1): AttributeTrackSampler
- **world/waypoints** (2): TrackedWaypoint, WaypointStyleAsset
