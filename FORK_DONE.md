# Fork work log (archive)

Finished work up to 2026-11-14, moved out of FORK_TODO.md. Newer entries are in FORK_TODO.md under
"Done". Newest first.
## From the parallel 2026-11-15 session (the `dev` branch before the 2026-11-17 merge)

- 2026-11-15 support checks and piston pushability:
  - All support checks read at a position use `BlockAccessor::is_face_sturdy` /
    `is_face_sturdy_center` (`World` answers for an arrived moving piston with its moved block):
    fire, soul fire, signs, bells, vines, sculk veins and spreading, glow lichen, kelp, seagrass,
    sea pickles, twisting/weeping/cave vines, hanging roots, pale moss, spore blossoms, cactus
    flowers, leaf litter, shelf mushrooms, dripstone, scaffolding, concrete powder, nether portals,
    potent sulfur geysers, iron bars, glass panes, walls, fences, fluid faces, `can_support_center`
    (lanterns, hanging signs, ...), bone meal, item frames/paintings, golem, drowned and brain checks.
    Left on the static state: spawn floors (chunk generation has no world) and map colours.
  - `PistonBlock::is_movable` asked `has_block_block_entity`, which compared block names with block
    entity type names, so signs, hanging signs, banners, heads, spawners, bee nests, suspicious
    sand/gravel, command block variants and others counted as plain blocks and were pushed. It now
    reads the state's `block_entity_type` (vanilla `!hasBlockEntity()`); the helper is gone.
  - `tools/redstone-compare`: `slime_riders` scenario; bots out of pickup range; items killed after
    the fill. 28 scenarios match, vanilla repeatable across runs.


- 2026-11-15 redstone comparison, third batch (`tools/redstone-compare`, 27 scenarios match vanilla 26.3):
  - New scenarios: TNT duper and its control, observer pumpkin farm; per-tick entity counts (`counts`).
  - Pistons only branched from the sticky blocks found first: `calculate_push` looped over a length
    taken once, so slime/honey added while branching never pulled their own neighbours (vanilla
    re-reads `toPush.size()`). Slime structures deeper than one level lost blocks (TNT left behind).
  - `BlockFlags::MOVED` skipped shape updates; in vanilla only `UPDATE_KNOWN_SHAPE` does, so placing a
    moving block (flag 324) and the piston base (67) shape-update their neighbours. The air pass (82),
    head removal (276) and structure placement now carry `UPDATE_KNOWN_SHAPE` explicitly. A shape update
    that breaks a block breaks it like `destroyBlock` (flag 3, not moved).
  - `PistonMovingBlockEntity.tick`: a block that cannot stay where it lands is placed (340) and then
    destroyed with drops; a landing block loses `waterlogged`; `finalTick` and landing call
    `neighborChanged` on the block itself instead of updating its neighbours a second time.
  - `BlockAccessor::is_face_sturdy`: a moving piston that has arrived (progress 1) counts as its moved
    block, like `getCollisionShape`. Used by coral, carpets, rails, torches, redstone torches, buttons and
    levers (wall mounting), repeaters/comparators, pressure plates, redstone wire, doors, ladders and
    tripwire hooks, so they survive riding slime structures.


- 2026-11-15 open differences closed:
  - Hurt sound only for hits that don't kill (lethal hits play only the death sound, like `hurtServer`).
  - Containers react the moment a player opens or closes them (not a tick later), both game events
    credited to that player.
  - Blocks act on entities along the tick's movement (`checkInsideBlocks` over
    `forEachBlockIntersectedBetween`), not only in the final box; a jump over 16 blocks is a teleport.
  - Shulker boxes animate (`ShulkerBoxBlockEntity` progress), lift entities with the lid
    (`MoverType.SHULKER_BOX`), grow their collision shape and refuse to open with the lid blocked.
    `BlockCollisions` one block out: large shapes on faces, moving pistons on edges, no corners.
  - Chest boats (inventory, sneak/full-boat opening, inventory key while riding, drops, piglins).
    Boats also dropped nothing when broken; they drop their item now.
  - Not a vanilla difference: `/data` has no map access in vanilla either; Bedrock map packets are a
    Bedrock gap, not a vanilla one.

- 2026-11-15 totems of undying: `checkTotemDeathProtection` was never called (upstream too), so totems did
  nothing. Now ported (main hand first, used up, health 1, effects cleared, regeneration II, absorption II,
  fire resistance, entity event 35, `ITEM_USED`, `used_totem`, `item_interact_finish`; not for damage that
  bypasses invulnerability). The effects are the totem's `death_effects`; `DeathProtectionImpl` does not
  read the component yet, so a custom item with other effects gets the totem's. Checked with a bot.
  Attacking counted any held item as used; now only a weapon hitting a living target (`hurtEnemy`).

- 2026-11-15 TODO sweep (vanilla behaviour):
  - Containers (chests, barrels, shulker boxes, ender chests) emit `container_open`/`container_close` when
    the first viewer opens and the last closes (`ContainerOpenersCounter`), so sculk sensors hear them.
    Both events are credited to the player who opened or closed it.
  - `entity_dismount` (unless the vehicle is being destroyed) and the jukebox `block_change` game events.
  - `PiglinAi.angerNearbyPiglins`: opening chests, barrels, shulker boxes and ender chests angers idle
    piglins that see the player; breaking `guarded_by_piglins` blocks angers all within 16 blocks.
    Chest minecarts and chest boats too (opening, and breaking one as a player).
  - `ITEM_USED` stat: right-clicking a block counted the held item (even an empty hand) every time;
    now only when the item's use on the block worked (`ItemStack.useOn`) or a block was placed. Breaking
    blocks counts it only for tools in survival (`ItemStack.mineBlock`). Chiseled bookshelves count books.
    Right-click in the air no longer counts every item: like vanilla, each item counts in its own use,
    consuming counts (`Consumable.onConsume`) and right-click equipping counts (`swapWithEquipmentSlot`).

- 2026-11-15 pistons move entities like vanilla `PistonMovingBlockEntity` (`block/entities/piston.rs`):
  - `moveCollidedEntities` over the moved block's collision boxes (piston head while retracting), now
    players too, through `Entity.move(PISTON)` (`Entity::move_by_piston`: `limitPistonMovement` 0.51 per
    axis per tick, collisions, velocity kept except on the axes hit, block speed factor). Before, entities
    were teleported through walls and players were never pushed.
  - Slime blocks launch (velocity on the push axis), honey blocks carry entities sideways
    (`moveStuckEntities`), `fixEntityWithinPistonBase`, `PushReaction.IGNORE_ENTITY` types.
  - Moving blocks collide (`MovingPistonBlock.getCollisionShape` with `NOCLIP`), also from one block away
    like `BlockCollisions`, so elevators and flying machines carry entities.
  - `recordMovement`/`applyPredictedMovement`: tracked steps shift by the piston movement.
  - `tools/redstone-compare` traces tagged entities; 5 new scenarios (push, push into a wall, slime launch,
    elevator, honey) match vanilla 26.3 position for position. (`hopper_ping_pong` differed in one vanilla
    run only; an earlier vanilla run matched Pumpkin.)
  - Shulker boxes push entities too (2026-11-15).

- 2026-11-14 non-vanilla safety moved out of the server into the official `safety` plugin
  (`official-plugins/safety`, its own Cargo project built for wasm32-wasip2; README there):
  - Backups (startup, hourly, `/backup`, bug reports; keep 12 + newest of 7 days), copied a few MB
    per tick under `save-off`/`save-all`/`save-on`; pruning reads the time from the folder name and
    never touches other folders. Restore scripts moved to `official-plugins/safety/scripts/`.
  - `/bugreport`, inventory snapshots on death and bug reports (items stored as vanilla NBT through
    the new `item-stack.to-nbt`/`from-nbt` plugin API), `/restoreinv` only gives when all items fit.
  - `PlayerDeathEvent` now fires before anything drops (Bukkit order), so plugins see the inventory.
  - Unreadable chunks are vanilla again: "Failed to load chunk x,z", a chunk IO error report in
    `debug/chunk-<level>-<time>-server.txt`, regenerated; the `<dimension>/corrupted/` copy is gone.
  - The slow tick warning is off by default (vanilla only logs "Can't keep up!").
  - Kept in the server because vanilla has them: watchdog, `<uuid>.dat_old` player data, safe saves.

- 2026-11-14 safety for the friends SMP: player data was written in place (a crash mid-save wiped
  the player); now temp file + rename with `<uuid>.dat_old` like vanilla, loading falls back to it.
  README rewritten for the fork (no official links); defaults were already 1000 players / view 16.

- 2026-11-14 maps (vanilla `MapItemSavedData` / `MapItem`, `world/map.rs`):
  - Maps were never saved (lost on restart) and drew everything at once with wrong shading (brightness
    ids off by one). Now: `data/minecraft/maps/<id>.dat` + `last_id.dat` like 26.3 (the old `level.dat`
    counter is still read and kept in step), saved with the 6000-tick autosave, `/save-all` and shutdown.
  - `MapItem.update` exploration: 16 column slices per tick around the holder, height/water-depth shading,
    checker dithering, most common color per scaled pixel, state colors (log bark, bed heads, ripe wheat,
    waterlogged barrier/light), Nether ceiling noise. Unloaded chunks are loaded (or generated) on the
    spot like vanilla `Level.getChunk`, holding up the tick.
  - `HoldingPlayer` dirty rectangles and 5-tick decoration packets; maps tick anywhere in the inventory
    (only hands explore) and every carried map syncs; other carriers show up, carved pumpkins hide them.
  - Map grid centering (`createFresh`), off-map/off-limits markers, Nether spinning, banner markers
    (filled map used on a banner), item frames (marker, every 10 ticks to all players in the level).
  - Explorer maps: `map_decorations` component is real (NBT on disk and on the wire, as vanilla sends
    non-synced components), `+` target marker, biome preview from the biome source.
  - Cartography table lock/scale produce new maps when the result is taken (clicked onto the cursor or
    shift-clicked, like vanilla `onTake`/`quickMoveStack`; other ways fall back to the next inventory
    tick), and the table refuses scale 4 / locked maps like vanilla.
  - Not ported: `/data` on map files, Bedrock map packets.
  - Flaky tester runs seen in this session (each passed on rerun): `commands_and_gamemode` /setblock
    marker (uses the bot's client-side position, possibly outside loaded chunks) and one GameTest.

- 2026-11-13 fourth run (redstone comparison, second batch):
  - Block entity NBT from `/setblock ...{...}` and `/data merge block` was ignored once the block entity
    existed; it is now loaded at once and comparators are updated (`World::load_block_entity_nbt`).
  - Block entities ticked in parallel: neighbouring hoppers could duplicate items. They now tick one after
    another in insertion order like vanilla `blockEntityTickers` (per-chunk `IndexMap`).
  - Bot test `redstone_input_timing` builds inside the bot's chunk (it failed when the spawn was near a
    chunk edge).

- 2026-11-13 third run (redstone against vanilla):
  - `tools/redstone-compare`: the same contraptions on vanilla (RCON, `/tick freeze` + `/tick step`) and on
    Pumpkin (tester, `REDSTONE_COMPARE=...`), block states probed every tick and diffed.
  - Scheduled ticks ran one tick late (delay d ran on step d+1): every repeater, observer, torch and button
    was slow. Fixed in `ChunkTickScheduler`; saved `t` matches vanilla, negative `t` no longer wraps to 255.
  - Redstone wire updates its 7 positions in `java.util.HashSet` order (locational order); piston races now
    resolve like vanilla.
  - Player packets are handled before the level tick like vanilla server tasks (they ran after the block
    ticks and block events, so player-triggered redstone was a tick late). Bot test
    `redstone_input_timing` checks a lever packet moves a piston in the next tick.
  - Commands: block arguments take `block[prop=value]{nbt}`; `/setblock` and `/fill` follow
    `SetBlockCommand`/`FillCommand` (shape update keeping the given properties, block entity NBT merge,
    `updateNeighboursOnBlockSet`, destroy mode drops items).

- 2026-11-13 second run (upstream merge of 6 commits, kept the fork's NBT text style booleans):
  - `Item.inventoryTick`: player main inventory (`Inventory.tick`) and entity equipment
    (`EntityEquipment.tick`, players and mobs). Only the compass needed it: tracked lodestone compasses
    lose their target when the lodestone POI is gone (`LodestoneTracker.tick`). Maps keep Pumpkin's
    own hand-only `tick_maps` (vanilla ticks carried maps anywhere in the inventory; not ported yet).
  - Explosions: `EXPLOSION_KNOCKBACK_RESISTANCE` (Blast Protection) was ignored; Java players now get
    their knockback through the explode packet (`hitPlayers`, added to client motion) instead of a set
    velocity packet, Bedrock players keep the velocity packet; redirectable projectiles (fireballs,
    wind charges) are handed to the explosion's attacker.
  - Removed dead `drag_handler.rs`; the "ender dragon" TODO in `extend_entities_where` was not a bug
    (vanilla selectors skip dragon parts too).
  - Checks: clippy clean, 860/861 unit tests (flaky `creeper_starts_fleeing_a_spawned_ocelot_within_vanilla_retry_window`,
    passes 2 of 3 alone; random flee target, unrelated), bot check of compass reset and explode
    packet knockback.

- 2026-11-13 run (upstream merge of 28 commits plus the item 12 TODO list):
  - Upstream merge: took upstream's phantoms, turtles, zombie family, cat spawner, village siege, spear use and
    explosion particles/sound; dropped the fork's duplicate impulse fall-damage code; kept fork-only piglin
    brain, structure references and Option biome overrides. Telemetry stays disabled.
  - Containers: decorated pots are hopper containers with loot tables; brewing stand `canPlaceItem`.
  - Pistons: `isPushable` bounds/border/top-bottom checks, `blockState`/int `facing` NBT, instant retract while
    the level handles its tick (`World::is_handling_tick`, `lastTicked`).
  - Block events run after the chunk ticks until the queue is empty, deduplicated (vanilla `runBlockEvents`).
  - Dispensers: bone meal (crops and `growWaterPlant`), chests onto chested horses, brushes onto armadillos,
    bucketed mobs. Bone meal grows seagrass/corals for players too.
  - Inventory: vanilla quick-craft drag, Curse of Binding.
  - Shears wear on every non-fire block; stray/bogged/parched tipped arrows; parched immune to weakness.
  - Primed TNT `block_state` NBT and the used-portal damage calculator.
  - Spawners keep SpawnData/SpawnPotentials (custom rules, equipment, extra entity NBT); trial spawners load
    the entity NBT instead of baby/slime special cases and make mobs persistent.
  - Bees and wolves sync `DATA_ANGER_END_TIME`; armor stands burn, drop equipment and keep their name.
  - Player damage scales with difficulty (`scalesWithDifficulty`); it was always Normal before.
  - Explosion packets carry the vanilla debris particle pool.
  - Client block state remapping covers Bedrock runtime ids; the table moved to `pumpkin_data::block_remap`.
  - Checks: clippy clean, 861 pumpkin-core unit tests, all 206 GameTests and bot tests pass.

- Hoppers ported from vanilla `HopperBlockEntity`: `WorldlyContainer` faces (furnaces, brewing stands, shulker
  boxes, composters), `canPlaceItem`/`canTakeItem` (furnace result/fuel, jukebox, chiseled bookshelf, crafter),
  double chests, container minecarts, loot unpacking, lecterns/beacons are not containers, `entityInside`,
  hopper-to-hopper cooldown by ticked game time. Fixed: transfers every 9 ticks instead of 8, side hoppers
  facing down after a reload, items pushed into the furnace result slot, XP orbs from hopper-emptied
  furnaces (vanilla keeps the XP for the player), the full-block-above check. Hopper minecarts, droppers and
  crafters use the same code. GameTests: furnace faces, furnace result, composters, double chests.

- Default world format is vanilla Anvil with zlib (`[world.chunk] type = "anvil"`); `type = "pump"` stays
  available. Measured on a 1,398-chunk world: zlib .mca 9.8 MB, LZ4 .mca 13.9 MB, fresh .pump 21.6 MB (28.7 MB
  with fragmentation), .linear 16.7 MB; read+parse 414 / 373 / 344 / 618 ms. Pumpkin's Anvil writer is as
  crash-safe as .pump (new sectors, then header, then free), and zlib carries an Adler-32 checksum.

- Entity movement sync follows 26.3 `ServerEntity.sendChanges`: players go through the tracker every 2 ticks
  for Java watchers (Bedrock watchers still get each move), head rotation only on sync ticks, living entities
  record bounce steps (`SteppedInterpolationTracker`, `syncPosition`) and send stepped deltas/paths
  (`pumpkin_protocol::java::movement`, kept out of `client/play` so the plugin API does not change),
  `requiresPrecisePosition` (TNT, falling blocks, still happy ghasts) and item `isFullPrecisionEncodingRequired`.
  `applyPredictedMovement` is ported for piston pushes (see the piston entry under "Done recently").
  Check with a real client: other players' movement smoothness.

- Explosions follow vanilla `Level.explode`: a source entity, `DamageSources.explosion(source, indirect)`
  (`player_explosion` / "blown up by" with kill credit when there is an attacker), explicit damage sources
  (`bad_respawn_point` for beds and respawn anchors, end crystals credit whoever broke them) and `fire` (beds,
  respawn anchors, ghast fireballs with mob griefing). Primed TNT keeps its `owner` (NBT `owner`): the player
  with flint and steel / fire charge, a burning projectile's owner, the attacker of the explosion that chained
  it. Creepers leave a lingering cloud of their effects. The baby zombie XP TODO was stale (already 2.5x).

- Village custom spawners (`world/village_spawners.rs`): `PatrolSpawner`, `CatSpawner` (villages with 5+ occupied
  homes, swamp huts) and `VillageSiege` (one night in ten, rolled at 18000). All custom spawners now tick only
  with `doMobSpawning` like vanilla (phantoms used to ignore it).
- Patrols: `PatrollingMonster.finalizeSpawn` was never called (no natural 6% leaders, no banners); ported, with
  the banner's guaranteed drop (also for raid leaders). `LongDistancePatrolGoal` ported: 10-block steps with
  the 90-radian `yRot` offset, companions follow the leader's step, lone patrollers stop, 200-tick cooldown
  after a failed path (uses game time, not day time). Patrol leaders pick their target before being moved,
  so they head for a point near 0, 0 like vanilla.

- Structure spawn overrides (vanilla `NaturalSpawner.mobsAt` / `ChunkGenerator.getMobsAt`): fortresses (blazes,
  wither skeletons ...), monuments (guardians), outposts (pillagers), swamp huts (witches, cats), and no natural
  spawns in ancient cities and trial chambers. Pumpkin keeps no structure starts on full chunks, so the starts
  referencing a chunk are rebuilt from the seed (`VanillaGenerator::structure_references_at`, shared with
  proto-chunk references) and cached per chunk in `World::structure_spawns`. Structure spawn counts were also
  generated from the old `minCount`/`maxCount` keys (all 1); they now read 26.3 `count`.
  A cache miss is computed on the rayon pool (a start can take ~0.5 s in debug builds) and reads as "no
  structure" until ready, so the first spawn attempts in a freshly loaded chunk may use the biome list. Storing
  vanilla `structures.References` in chunk NBT would remove this.

- Warden path finder steps by XZ distance (`Warden$1$1.distance` = `Node.distanceToXZ`); the length limit and
  heuristic stay 3D like vanilla (`Navigator::warden`).
- Environment attributes by position: vanilla's only positional layer is the biome, and the gameplay attributes
  biomes set are `snow_golem_melts`, `increased_fire_burnout`, `can_pillager_patrol_spawn` (already read),
  `natural_mob_spawns` and `creature_world_gen_spawn_probability`. Found while checking:
  - spawn entries lost their `weight` in codegen, so every mob of a biome was picked uniformly (donkeys as common
    as sheep); weights are generated and picked like `WeightedList.getRandom`, natural and chunk-gen spawning.
  - `creature_world_gen_spawn_probability` (snowy plains/ice spikes 0.07, badlands 0.03/0.04) was ignored
    (always 0.1).

- Happy ghast: cloud-height and snow healing ported; shearing the harness already worked through the shared
  `attempt_to_shear_equipment` (checked with a bot).

- Ghast `canReach` for non-careful ghasts is exact (swept box vs collision shapes, `collidedAlongVector`),
  walking the blocks with vanilla `BlockGetter.forEachBlockIntersectedBetween`
  (`pumpkin_util::math::block_traversal`, including `getFurthestCorner`'s mixed-up axes; 2026-11-15).
  Entity inside-block checks use the same walk (2026-11-15).

- From the user's first play test (2026-11-10):
  - effects_changed advancements fired on any effect (A Furious Cocktail, How Did We Get Here?, Healing Power of
    Friendship); conditions are now generated and checked.
  - Barrels, dispensers and droppers ignored LootTable (empty structure barrels, empty jungle temple traps); fixed.
  - Villagers, wandering traders, wardens, shulkers, snow/copper golems despawned when players left; vanilla
    removeWhenFarAway overrides ported (also raid/patrol rules, ocelot, nautilus).
  - Vanilla default MOTD and no built-in server icon (server-icon.png like vanilla).

- Sculk catalysts: BY_DISTANCE delivery (nearest catalyst gets the experience) and immediate bloom.

- Spear durability checked: vanilla only damages the weapon in `Player.stabAttack` (`itemAttackInteraction` ->
  `postHurtEnemy`); `LivingEntity.stabAttack` (mobs) and `Mob.doHurtTarget` never do. Pumpkin matches, nothing to fix.

- Ravager `updateControlFlags`: raider riders keep the ravager's goals on (vanilla), other mob controllers turn
  MOVE/LOOK/JUMP/TARGET off.

- Door breaking: zombies (all kinds) never broke doors because their navigation could not path through closed
  wooden doors; fixed, and zombified piglins now break doors too (bot run: broke a door in ~280 ticks on Hard).
- Flaky tester runs seen: `pumpkin:item_entities_stack_up_to_combined_count` (anvil chipped on landing, random)
  and the bot trapdoor right-click check. Unrelated to recent changes; worth making deterministic.

- Villagers audited against 26.3 bytecode: prices (demand, reputation, Hero of the Village), restocks, trade XP,
  breeding (food, beds, offspring type) and farmer work all match. Bot runs: two villagers with beds and bread had a
  baby in 342 ticks; an unemployed villager took a composter, harvested, replanted and baked bread.
- Experience orbs now merge like vanilla (`count`, id groups of 40, `tryMergeToExisting`), save Value/Age/Count,
  sync their value to clients, and float in water and pop out of lava.
- Item entities keep signed `Age`/`PickupDelay` (infinite -32768 / 32767), support `Owner`, and `/give` overflow
  drops are owned by the receiver.

- Upstream merge (2026-11-10): kept the fork's brain piglin; Weak entity references adopted.
- Crop growth audited against 26.3 bytecode:
  - crops, beetroot, stems, sugar cane, cactus, sweet berries, nether wart, cocoa, torchflower, pitcher match
  - fixed: farmland and dirt paths now push entities up when they turn into dirt, and emit `block_change`
  - fixed: cocoa used a biased 1-in-5 roll
- The build needs `piston-meta.mojang.com` and `piston-data.mojang.com`. The cloud environment "PumpkinMC" allows them.

- Shield blocking:
  - data-driven `blocks_attacks`
  - partial blocks and wear
  - disabling by axes, with the shield cooldown
  - attacker reactions
- Mobs:
  - ravager: attack, stun, roar, breaking leaves
  - guardian and elder guardian: laser, swim control, spikes
  - silverfish: waking others, merging into stone (infested blocks now spawn real silverfish)
  - turtle: home, travel, egg laying, scute
  - strider: walking on lava, shivering, jockeys
- Zombie family `finalizeSpawn`:
  - babies, chicken jockeys, door breakers
  - leader bonus, Halloween heads
  - reinforcements
- Biome gameplay attributes, snow golem trail and melting, shared water sensitivity.
- Monster spawn light now applies the night sky darkening. Before this fix, surface monsters barely spawned at night.
- Chunk-generation animal spawns read the generation cache. Before this fix, no animals spawned with new chunks.
- Sleeping follows vanilla `SleepStatus`:
  - thunderstorm skips
  - a percentage above 100 never skips the night
  - the "x/y sleeping" action bar
- Safety:
  - tick watchdog with a report in `crash-reports/`
  - `scripts/run-server.sh` / `.bat` restart loops

## Plan agreed with the user (2026-11-10)

Keep the Pumpkin name. In order:
1. BotMark measurements and profiling (done). Two fixes so far (packet-sent handler check, local mob caps).
   Player movement now goes through the tracker every 2 ticks (done 2026-11-11; BotMark not re-run). Profile: `perf` from linux-tools-6.8.0-149, build with frame pointers and LTO off
   (fat LTO with debuginfo runs out of memory on 15 GB).
2. Scheduled block ticks run in order (done).
3. Trusted plugins and server folder access (done: `trusted = true` per plugin override).
4. Server APIs for custom block plugins (the plugin itself, CraftEngine-style, is the user's own later project).
   - Done: client block state remapping (`pumpkin_protocol::block_remap`; WASM `server.set-client-block-state`),
     covering Java chunks, block updates, break/brush particles, block particles, falling blocks and block metadata.
   - Done: frozen block states (`pumpkin::block::frozen_states`; WASM `server.freeze-block-state`).
   - Done: chunk resend (`World::resend_chunks_to_players`; WASM `world.resend-chunks`).
   - Already there: resource pack send, display entities, block break/place/interact/damage events, attribute
     modifiers (block break speed), send-block-damage, break-block, data components (item_model).
   - Done 2026-11-13: Bedrock runtime ids follow the remap (chunks, block updates, particles, falling blocks).
     Explosion packets only carry simple particles, entity metadata block states were already remapped.
5. PatchBukkit (Pumpkin-MC/PatchBukkit) is on hold. It runs a headless Paper in a JVM and syncs it with
   Pumpkin; fine for utility plugins later, not for custom block plugins. It must be built against this
   fork's crates and needs Java 25 plus PaperMC/Maven hosts.

BotMark (`Pumpkin-MC/BotMark`, built against this fork's protocol crates with a `[patch]` and `cargo update`):
4 vCPU Xeon 2.1 GHz, 15 GB, bots on the same machine, all bots near spawn, view distance 10.
| bots | P50 before | P50 after | P99 after | TPS after |
| 50 | ~11 ms | ~8.5 ms | 13-21 ms | 20 |
| 100 | ~20 ms | ~13.5 ms | 20-52 ms | 20 |
| 200 | ~60 ms | ~27 ms | ~51 ms | 20 |
("after" numbers are from the profiling build: LTO off, frame pointers on.)

## Upstream merge (2026-11-15)

upstream `c331e9a` (projectiles, explosion credit) and `ee7d116` (trident) are merged: projectiles are
upstream's (plus the fork's arrow effects), explosions stay the fork's (`explode_with`, fire, player
knockback, debris) with upstream's `with_source`/`with_indirect_source`/`run_explosion` on top.
