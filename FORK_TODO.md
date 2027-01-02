# Fork progress and handoff

Read this at the start of a session. When the user says "계속 진행" (continue), pick the top open
item below, port it from vanilla, verify it, commit and push, then update this file.

Layout: how the work is done, open items (in the user's order), known differences from vanilla,
upstream merges, background (plan, BotMark, redstone comparisons), then the recent log of finished
work (newest first; older entries in `FORK_DONE.md`).

## How the work is done

- Talk to the user in Korean. Code, identifiers and commit messages stay English.
- Upstream sync is not required per task (user, 2026-11-21): only what a task needs, or one batched merge later (see CLAUDE.md). Commit per feature and push.
  - Work and push on `dev` (CLAUDE.md); `main` is updated by the user.
- Port from vanilla 26.4, not from memory (decompiled sources: see "26.4 port" below; the 26.3 jar for comparisons):
  - The server jar is at `https://piston-data.mojang.com/v1/objects/33680f5f2ac32864d6d7cf5e56a705fdb3e05f4c/server.jar`;
    the game classes are in `META-INF/versions/26.3/server-26.3.jar` inside it.
  - Read a class with `javap -p -c -constants -cp <dir> <class>`.
- Compare whole areas directly, method by method (user, 2026-12-17: never redo a comparison); the tool below only picks the order. Mark finished classes with `done` and regenerate `tools/vanilla-compare/PROGRESS.md`.
- Tool (user, 2026-12-16: save time and tokens):
  - `node tools/vanilla-compare/compare.mjs scan <srcs> world/entity/monster --top 20` ranks the vanilla classes
    whose numbers, sounds, particles or methods are missing in the Rust counterpart. It is a hint, not proof:
    client-only code and data-driven values show up too, and wrong logic with the right numbers does not.
  - `... absent <srcs>` lists sounds, particles and level events that occur nowhere in the fork; `... gaps <srcs> <Class>` lists the gaps per method.
  - `... show <srcs> <Class> <method>,<method>` prints only those methods, vanilla and Rust.
  - `... done <srcs> <Class>` records a compared class in `checked.txt`; scan skips it until vanilla changes it. Hashes are of the `srcs4` output.
  - `tools/vanilla-compare/PROGRESS.md` lists what is compared and what is left (regenerate it from `scan --top 100000 --none`).
  - `<srcs>` is the decompiled source folder (see "26.4 port").
- Tools since 2026-12-28 (`tools/vanilla-compare/README.md`): `live/live.mjs` traces what a real vanilla server runs and orders the
  unmatched classes (`LIVE.md`); `tools/pumpkin-parity` calls vanilla functions and tables with many inputs and compares bit for bit
  (run it after changing math, random, block or item data; only the known differences in the README may be left). The unpacked server is `D:/dev/cache/vanilla/26.4`.
- Never use `mul_add` (clippy.toml forbids it): Java rounds twice. Codegen: regenerate single outputs only, with `RUST_MIN_STACK=268435456`;
  a full run overwrites hand-changed WIT and plugin files.
  - Order: crashes, hangs, data loss and differences seen in normal play first; rare ones are collected and done in batches.
- Build and check:
  - Set `CARGO_INCREMENTAL=0` and `CARGO_TARGET_DIR=<shared target>`.
  - Run `cargo fmt -p pumpkin-core`, then `cargo clippy -p pumpkin-core --tests` (pedantic; must be clean).
  - Run `cargo test -p pumpkin-core --lib` (about 900 tests, about 5 minutes).
  - Memory: the session has about 15 GB. Two `pumpkin-data` builds at once (lib and lib test) get
    killed, even with `-j 2` for `cargo test`. Build it alone first
    (`cargo test -j 1 -p pumpkin-data --no-run`), then `cargo test -j 2 --workspace`.
- `cargo check -p pumpkin` does not build `pumpkin-wasm-host-v0_2`; check plugin host changes
  with `cargo clippy -j 2 --workspace --all-targets`.
- Work in batches (user, 2026-11-16): port several items with only `cargo check` and the tests
  that touch them in between, then run the full checks once at the end: clippy for the workspace,
  `cargo test --workspace`, `pumpkin-tester` (run it 2-3 times), the redstone comparison. Run the
  long checks in the background and keep coding meanwhile.
- Bot tests (real server behaviour):
  - Put a scratch file in `tools/pumpkin-tester/src/bot_tests/` and call it from `mod.rs` right after `login_and_movement`.
  - Guard the call with `if std::env::var("SCRATCH").is_ok() { ...; print summary; std::process::exit(0) }`.
  - Run with `SCRATCH=1 cargo run -q -p pumpkin-tester`.
  - The tester drives ticks itself: advance the world with `server.tick()`, not with sleeps.
  - Build arenas about 20 blocks above the player in the player's chunk. Entities on the -x side sometimes do not tick there.
  - Do not hold an entity's `passengers` lock while removing entities, because that deadlocks.
  - When done, delete the scratch file and `git checkout` `mod.rs`.
- Redstone against vanilla: `tools/redstone-compare` (README there). Needs Java 25
  (`apt-get install openjdk-25-jre-headless`) and a vanilla server kept running with RCON; its
  stdin must stay open or it stops right after start. The user allowed running it in the
  background (2026-11-16); a background command stops after at most 1 hour, so start it again for
  each comparison. Keep `vanilla_trace.txt` for all scenarios: the Pumpkin side traces every
  scenario, so a partial vanilla file makes `cmp` fail at the end.
- Codegen (`cargo run -p pumpkin-codegen`) rewrites unrelated generated files nondeterministically (Bedrock NBT order, structure templates). Keep only the intended hunks.

## Priority (user, 2026-11-14)

Scope (user, 2026-11-22): take Paper's API, events and plugin-facing features; keep vanilla game
behaviour. Paper's gameplay/bug fixes (dupes, exploits, changed mechanics) are not ported, at most
as opt-in options.

Behave exactly like vanilla first; optimize only afterwards, without changing behaviour. When a port
has to differ, note it under "Known differences" instead of leaving it.

## Open items

User's order (2026-11-29, later): vanilla behaviour first, Paper API gaps paused. Earlier order: Paper API gaps (item 2, "Paper API coverage" below), then the
batched upstream merge (when the user asks for it; CLAUDE.md), then the code TODOs (item 3), and
the real-client checks (item 1) last. The Monolab request doc is being reviewed by the user.
(2026-11-16 order, done: fix test results, tidy this file.)

1. Real-client checks (the user does these; the headless tester cannot):
   - Spawn rates (the tester bot only gets about 9 chunks loaded, so mob caps there are tiny);
     slimes now also spawn on swamp surfaces at night, more near full moon.
   - Villager trade screen refresh on level up (Pumpkin levels up one tick after the trade,
     vanilla inside it).
   - Explosion debris particles (`blockParticles` pool in the explode packet) and other players'
     movement.
   - Bedrock players with a client block state remap (custom blocks).
   - Bedrock maps: turn on `bedrock.map_packets` and hold a filled map on a Bedrock client
     (the packet layout comes from the protocol docs, untested; off by default).
   - New on 2026-11-16, worth a look in game: the bell swings for everyone and makes villagers run
     home; using an occupied bed wakes the villager in it; mining with your head under water is
     5x slower and Aqua Affinity removes that; dripstone falling out of water leaves the water;
     items on cooldown (ender pearl, chorus fruit) do nothing on blocks; lying down in a bed gets
     you off a horse or boat.
2. Plugin API (user, 2026-11-17): the user wants to write their own versions of CraftEngine
   (custom items/blocks), LuckPerms (permissions), Skript/Denizen (scripting), BetterModel/
   ModelEngine (entity models from display entities and resource packs) and MythicMobs (custom
   mobs and skills), so most of the Paper API and the Adventure API should exist for WASM plugins.
   Also wanted: heavy optimization and Purpur-style options, off by default (vanilla stays the
   default behaviour).
   What v0.2 already has (1235 functions, 278 events): permission nodes per player plus a
   permission-check event (LuckPerms can answer checks), commands with permissions and
   suggestions, client block state remapping, frozen states, chunk resend, item data components
   (`item_model`), resource packs, display entities (67 functions), boss bars, titles, sounds,
   particles, books, scoreboards and teams, GUIs and dialogs, mob AI goals (built-in and custom),
   navigation, attributes and modifiers, effects, equipment, raycasts, recipes (shaped,
   shapeless, cooking), incoming and outgoing packet events, raw packets, data folder, scheduler.
   Gaps found so far:
   - [done 2026-11-17] `hide-player` was stored but never enforced; now any entity can be
     hidden per player (`hide-entity`/`show-entity`/`can-see-entity`), enforced by the tracker.
   - [done 2026-11-17] Hidden players also leave the viewer's tab list and come back before
     their entity on `show-player` (Paper `hidePlayer`/`showPlayer`).
   - [done 2026-11-17] `launch-projectile` was a stub returning nothing; players and every
     living entity can now launch arrows, tridents, snowballs, eggs, pearls, splash potions,
     fireballs and wind charges (`entity/projectile/launch.rs`), optionally with a velocity.
   - [done 2026-11-28, f32993387] v0.2 additions: living `has-line-of-sight`, active item/hand/
     remaining ticks, `is-hand-raised`, arrows/bee stingers in body, `get-killer`; world
     `apply-bone-meal`, `spawn-falling-block`; [done 2026-11-28] world `get-temperature` (vanilla
     `Biome.getTemperature` with the height adjustment) and `get-humidity` (biome downfall).
     [done 2026-11-28, fb3bc4548] Mirrored to v0.1.
   - [done 2026-11-17] The Rust SDK (`pumpkin-plugin-api`) builds against WIT v0.1, so the
     v0.2-only additions above were unreachable from Rust; hide/show/can-see-entity and
     `living-entity.launch-projectile` are now in v0.1 too.
   - [done 2026-11-17] 52 of the 280 declared events were never fired. 46 now fire (command
     preprocess, async chat, entity remove, target-living, hanging place/break, hide/show
     entity, name entity, armor stand manipulate, combust by block/entity, creeper power, pig
     zap, slime split, sheep dye/regrow, exp bottle, bat sleep, strider temperature, dragon
     phase, spell cast, warden anger, villager career/trade/restock/reputation, bell resonate,
     arrow count, area effect cloud, lectern book, map init, dispense armor/loot, shear entity,
     pre-login, portals, entity block form, block fade, exp cooldown, sculk bloom, receive game
     event, fluid level). [done 2026-11-18] The last five fire too (multi place, target block,
     inventory block start, vault display item, `/dialog` show/clear).
   - [done 2026-11-19] CraftEngine client-side items: `ClientItemViewEvent` (WIT v0.1 and v0.2,
     Rust SDK) fires for every item stack written into a packet for one Java player and may
     replace what that client sees. Hooked in `ItemStackSerializer` writes, with the viewer set
     by `JavaClient::serialize_packet`; shared broadcasts are built per player while a handler
     exists. Not covered yet: item templates (recipe displays, dialog items) and trade costs.
     Clients send hashed stacks of what they see, so a rewritten stack resyncs that slot after a
     click (as on Paper). Also fixed: plugin changes to `VaultDisplayItemEvent.item` were dropped.
   - [done 2026-11-19] `server.reserve-entity-ids` for packet-only entities (BetterModel/
     ModelEngine style models built from raw packets); score and atlas sprite text components
     (`text-component.score`, `atlas-sprite`), resolved by the server like vanilla where it
     resolves (see Done).
   - To check next, with a small test plugin per target: per-player display entity transforms at
     high rates (BetterModel, not measured). [checked 2026-11-27] offline permissions/meta
     (addon-smoke load checks), death drops replaced by a plugin (MythicMobs; tester).
   - [done 2026-11-27 b2d78f22c] death, spawn and creature-spawn events carry the `entity`; death
     also has damage-type, direct-entity-id and causing-entity-id (breaking WIT v0.2 change).
     The spawn event's `entity-type` is still the numeric type id string.
2b. Custom block server base (user, 2026-11-21): server core + WIT v0.2 only, the plugin itself is
   the user's. All 8 steps done 2026-11-21 (see Done and "Custom block registry design").
   Left / to check:
   - Real client: server-driven mining feel (crack stage, the client-only `block_break_speed`
     lock, resync of a client-predicted break), custom sounds, pick block, the block argument
     with custom ids (the client underlines ids it does not know but sends the command),
     custom block entities shown as a vanilla type. Bedrock players dig custom states with the
     existing server-side Bedrock break path; not checked with a client.
   - [done 2026-11-27] `pumpkin-tester` loads `official-plugins/addon-smoke` (local, gitignored;
     build it for wasm32-wasip2 first, else the test is skipped) and `bot:custom_block_plugin`
     checks the block through the WASM host: registration, client state, hardness, on-use and
     drops callbacks, the nested event order and plugin death drops.
   - [done 2026-11-27] `chunk-populate-event` fires (with chunk load/unload/save and entities
     load/unload, all six were never fired).
   - Breaking WIT change: v0.2 guests must now export `handle-block-callback` and
     `handle-block-entity-callback` (recompile against the new WIT).
   - Placeholders are unbreakable and shown as bedrock; worlds loaded before plugins finish
     loading wait at most 120 s for them (ticker), then placeholders would be created for
     custom blocks loaded early.
   - Client item views and `client-item-view-event` both have the creative round-trip caveat
     (creative clients send back the stack they see).

2c. Monolab studio requests (user, 2026-11-22; full list from the addon author). The current,
   fuller list is `C:\Users\User\Documents\Project\Monolab\docs\pumpkin-fork-requests.md`
   (sections 0, A1-16, B15-26, C1-20, D); re-read it when continuing. New there: A15 command list
   read (Paper `getKnownCommands`: name, aliases, usage, plugin, argument shape), A16 Linux
   x64/arm64 and macOS builds, D: check the app's MSMP settings/game rules against the fork. The user's order:
   section 1, then from section 2 attacker info, death drops on the ground and pick block; the
   rest can wait. [done] marks what is in; details in Done.
   1. Broken now:
      - Async events vs ticks: blocking events (place, break, click, chat) must finish before the
        game goes on, Paper-style; no host call should slip to the next tick (block changes after
        placing, double sounds, model stutter). [done 2026-11-22] scheduler tasks run inside the
        tick and are awaited (they were spawned and ran beside the tick); a block a place handler
        writes at the target is kept. Still to check with the addon: whether anything else
        interleaves (a host call that fires events re-enters the guest while the first handler
        awaits; that is Paper's nested-event order but on an async guest). [checked 2026-11-27]
        a guest's `spawn-entity` call runs the same guest's `EntitySpawnEvent` handler before it
        returns (tester `bot:custom_block_plugin`).
      - [done] Commands with permission "" required a `<plugin>:` node; now open to everyone.
      - [done] Plugin recipes vanished after `/reload` / datapack reload.
      - [done] `attribute_modifiers` added by plugins stacked on the base item's defaults.
      - [done] Weapon attack speed/cooldown: the attack read only the `minecraft:base_attack_speed`
        modifier; the main hand's modifiers were never applied on join, pickup or plugin edits;
        `update_weapon_attributes` wiped other ATTACK_SPEED/DAMAGE modifiers.
      - [done] `teleport-world` into the same world showed the respawn screen and misplaced the
        player.
      - [done] Adding a scoreboard objective twice disconnected the client (now an update; a
        player's first custom scoreboard removes the world one from the client first).
      - [done 8d90674f3] Chat sometimes did not go through: ordered chat per client (secure chat
        order), cancel + resend of `PlayerChatEvent`. Real-client check still open.
      - [done] `trial_spawner` block entity: the 26.3 client said "Registry does not exist".
      - [done 8d90674f3] Seat dismount: a cancelled `EntityDismountEvent` remounts, a handler's
        teleport wins. Real-client check still open.
      - Underground `cave_air` at (1,20,1) and (264,-20,8) in the addon's `plugin(u32)` worlds
        (same spots in two worlds with the server seed; not reproduced here, 2026-11-23). Only
        vanilla generation writes cave_air (carvers, monster_room, lake, sculk, mineshaft,
        stronghold) and a plugin generator without kept parts runs none of them; a dungeon is the
        likeliest. Rechecked 2026-11-27: a pure `plugin(u32)` world runs no vanilla stage (the
        host's `WasmChunkGenerator` only runs carvers/features/structures when `VanillaParts` keeps
        them; the addon sends `Plugin(id)` when all three are off). Needs the server's config and world folder (look for mossy cobblestone or a
        spawner next to the spots).
   2. Paper-identical behaviour:
      - [done 2026-11-22] Damage cause: attacker, direct entity (arrow), weapon item, damage
        type, like `EntityDamageByEntityEvent`; hits on interaction entities (furniture/model
        hitboxes) now fire it too (they fired nothing, likely why hitActions never ran).
      - [done 2026-11-22] Death drops: the drop list already drops on the ground (only for
        handlers registered as blocking; non-blocking handlers cannot change events), and
        equipment now goes through the list too; `world.drop-item(pos, stack)` already existed.
        Open question: Paper lets every handler change an event; here only blocking ones can.
      - [checked 2026-11-22] Potion effects on non-player living entities: work server-side in a
        tester run (cow: speed amp 1 → movement speed 0.2→0.28, poison 10→5 hp, glowing set).
        Need a repro from the studio if it still fails for them.
      - [checked 2026-11-22] Player `launch-projectile`: snowball/arrow/pearl spawn and fly in a
        tester run (fixed 2026-11-17). Need a repro if it still fails.
      - [done 2026-11-22] Remove single AI goals: `mob.get-ai-goals` / `mob.remove-ai-goal(key)`.
      - [done 2026-11-22] One click = one interact event per hand, with `hand` in the event.
      - [done 2026-11-22] Recipe shapes: plugin shaped recipes are trimmed like vanilla.
      - [done] Creative pick block: `player-pick-block-event` already let plugins choose the item
        for any state (frozen, custom); added `player-pick-entity-event` (Paper
        `PlayerPickEntityEvent`) for entities without a spawn egg (furniture hitboxes).
      - [done, checked 2026-12-07] Break time for borrowed states: `server.set-block-state-hardness`
        with server-driven digging (`is_server_driven_dig`).
      - [done, checked 2026-12-07] Worlds: `pumpkin_generator.json` reopens a plugin world with
        its generator, `[world.generators]`, `/execute in` through `Server::world_by_key`.
      - [done, checked 2026-12-07] Commands: aliases, player suggestions, `unregister-command`,
        removal on unload, `player.update-commands`.
      - [done, checked 2026-12-07] PDC: entity, chunk (saved), world and block-entity custom data.
   3. [checked 2026-12-07: everything below has a WIT v0.2 call or event; re-check only on a
      studio report] Missing API: typed item components (food leftover, consumable, equippable, tool,
      use_cooldown, custom_model_data, tooltip_style, damage_resistant) instead of raw
      `set-component` bytes; custom block registry client check (see 2b); cancel a place and set
      another state within the tick; display entity interpolation sent every tick, tracker
      performance with many displays, per-player display variants; mob target/threat events,
      entities in radius, knockback control; dialog plain message `width` (fixed 200) and
      `shadow_color` int; chest GUI click kinds (shift, number keys, drag), close event, anvil
      text input; Adventure-level text (hover, click, translate, font, atlas sprite), tab list
      header/footer, team prefixes, sidebar `number_format`; NPCs with skins (mannequin or fake
      player), hidden name tags; play resource pack sounds by name; advancements added/removed
      by plugins without datapacks, quieter revoke logs; serve a plugin-provided resource pack
      zip from the server (or a socket permission), pack status events; file permissions
      outside the data folder (`fs.write.world`) the user can grant.
   4. Server management for the Monolab app: stable log format (time, level, body; the app
      parses Pumpkin lines), fixed "Done" and version lines; stdin commands with completion,
      option to turn off colour codes; clean `stop` (save, exit code, Ctrl+C); vanilla file
      formats (server.properties, ops/whitelist/banned-*.json, usercache.json); TPS/MSPT, entity
      and chunk counts per world, ping, memory through the plugin API; Velocity modern
      forwarding, plugin message channels; vanilla RCON/Query; builds for Windows, Linux
      x64/arm64 (arm64 has none now) and macOS with fixed download URLs and versions.
   5. Plugin development: rare, versioned WIT breaks (addons rebuild per server version now);
      host failures returned as `result` instead of silently ignored (recipe registration,
      permission nodes, unknown block names); hot reload of a wasm; plugin name and failing call
      in panic logs; a small test plugin reproducing the addon (items, blocks, models,
      commands) in the tester (see 2b).
   6. Nice to have: display/item tracking and parallel chunk generation (behaviour unchanged),
      Purpur-style options off by default, Bedrock packs for custom items/blocks and dialogs/GUIs,
      offline player permissions/meta storage, cancel state and priority on every event
      (EventPriority, ignoreCancelled).
      - Bedrock packs (custom items/blocks as Bedrock resource + behaviour packs, dialogs/GUIs as
        Bedrock forms): on hold (user, 2026-11-28) until Bedrock players are actually planned.
        Bedrock clients see the remapped vanilla states/items meanwhile.

3. Code TODOs (2026-11-17): 82 at the start, 17 left, none of them game behaviour (2026-11-29: the
   game-behaviour TODOs found elsewhere since were fixed in 18ad943c8; what is left below):
   - Bedrock (time freeze, `climate_variant`, an unknown chat field, resource pack response after
     spawn, one player action): 5
   - refactoring (chunk send lifecycle, proxy trait, structured logging, duplicate teleport code,
     atomic XP struct, data-driven tables, recipe argument, unified baby state, `kill` fallback,
     effect `blend` on load, multiversion day time): 11
   - plugin API: cookies (goes with item 2).
3b. Left over from the `dev` branch's list: all done 2026-11-18 (spawn search, fall-reset ray,
   `DEFAULT_BLOCK_USE`; cooking recipes and mob equipment enchanting were already there).
4. Redstone/container comparisons: none open. The wiki's two-way engine A (observer sprites show
   the output side, so `obs-d` is an observer facing up) is `slime_engine_up_west` in the suite:
   in vanilla it pushes once and stops from that start, and Pumpkin does the same. A machine that
   keeps flying needs a known-good build (a video or a world download) to copy.

Tests: after big changes run `pumpkin-tester` a few times; a hang shows as a run that never prints
its result. Known environment failure: none (`world_info_save` skips its permission check as root).

Paper API coverage (2026-11-28, paper-api 26.3.build.263, non-event types, name match against
WIT v0.2): 4,732 server-side methods; 987 match a WIT function by name, 402 more probably match
under another name (21-29%); about 1,540 more are reachable only through generic access (entity
get/merge-nbt, block states, block entity NBT, item component NBT). Core types (Entity,
LivingEntity, Player, World, Server, Block, ItemStack, Inventory, ...) 32-39% direct. Events:
every real Paper event except aliases/deprecated/unsupported ones. Biggest direct gaps: Bukkit
scheduler model, Player tab list/title/experience/cookies/sign and block change packets, World
time/weather/PVP/spawn limits/game rules/locate, LivingEntity line of sight/active item/arrows/AI
flags, Block data and physics helpers, ItemStack PDC/flags/data component helpers.

Client test 2026-11-28 (commit c204c4036): fixed teleport chunk view, spectator exit, village
path gravity, double hurt sounds, waterlogged-leaf flow, trapdoor facing, bucket sounds/event,
crit on non-living, sleep while riding, villager level-up tick, boat physics + double drop, Windows
tick timing. Open: bucket water sometimes placed at another spot / out of reach (cause not found,
needs repro), chat cancel test, seats, custom block feel. (Boat push, /place gravity and the
extra motion packets were done 2026-11-28, 9c8d66c13.)

Recipe book (2026-11-28, d8f170e34, 21b84f9fc, e4a741714, 2a97ec908) still open:
  - [done 2026-11-28, a6e2a55fb] Datapack advancements are in the tree (see Done).
  - Not checked with a real client: new-recipe toasts, highlights, the 26.3 demo slot displays
    (dyed armor, tipped arrows, armor trims), stonecutter/smithing entries in the search tab,
    place recipe for dye/imbue and while `limited_crafting` is on.

## mfr worldgen port (2026-12-05; triage of refs/forks/mfr, 148 world commits, each PORT claim spot-checked in 26.3 bytecode)

Skipped: generation secret/seed keying (679266c4c, a7f55d3ea), plugin API (56a46d072, 81651c21e,
4022ab303, 8d150a907, af834532b, ae0708259, a81450fce), census/bench/tests (34e4cd7bf, 8153ca061,
b44ea17a0, 13bb02eac), deterministic feature order models (714a51fc6, 57908f4e9: vanilla's order is
thread timing), 76379ffc9 (contradicts StructureCheck), bd8516c98 (mfr entity batch).
Already had: 8bd9a5b68, 4a3b8095d, a89090f4c, d73e6c927, 2ef86aa3c, d645b6a14, 0694b0c44, 4c3886c1e,
15895739f (mostly), fa79bc142, 7e89eff7a, 26184f72d, bfe665f8a, 6a3bba2c1, 2a4a05ad0, c31b1cd2f,
481df7f0a, 36c22ce69.

Batches (in order):
- A. [done 2026-12-05] small independent fixes: stronghold cave_air/infested (d2abd0c6f), template y after gravity
  (830dc3dda), tag filter contains (e3b129077), jigsaw (21c340c6e, b0808309c, ba4a9fba6, 3477eb151),
  fortress stairs/bridge seed (ffda9f132, d94440f58), ocean ruin probabilities (2c85dd88a), buried
  treasure chest (9260d1614), mansion start height (53a4d8476), jungle temple wiring (6714c9903),
  mesa mineshaft centre and blocking tag (2d2475dcb, c6a3197e0), block age processor (fa875f89d),
  template entity block_pos (e5b7d51b3), ruined portal/nether fossil (fee8892fd, 853d93d26),
  palette by position (d416d2153), shipwreck chest seed; features: coral claw (5dcf54ff4), fungi
  (671ed9448), iceberg (991f8a13d), seagrass leaves (371f4aa91), huge mushrooms (ba890cfc7), random
  block match (26dfc17aa), scattered ore round (320619169), magma (1ec351b9d), beehive bees
  (19fe13bfa), spring tick (6d4e344e8), BlockState.liquid() (c9adc69af), aquifer f64 (ce515535c);
  world: locate biome source (e0b2c8c41), spawn dimension (dc38b0acf), 3D noise threshold (3fe3e858e).
- B. [B1 done 2026-12-05 daf8c48b9: volume_match, randomly_selected, cuboid, template feature,
  sequence + random_chance, rotated/random providers, forest rock, ice spike, root system, sculk_patch
  config; B2 done 2026-12-05: lakes + shouldFreeze 6f494074e, coral tree/claw, shelf mushroom, poplar
  logs, pale moss, dripstone/speleothems, geode, sculk 86ba63307] all done.
- C. [done 2026-12-06, last 87d04d136] template placement stack and the structures on it, tree edge leaf
  ticks (477eae659 -> 981e31a93), terrain status resume (6c5fe846b -> 87d04d136). Ported without
  mfr's feature seed keying (fossils use the level seed). Left for D: the woodland mansion parts of
  06a3f6487 and eced4ce6b (mansion still places on the lone chunk), 022971417's region_heights and
  afterPlace, 1afd5e10e structure mob finalize (add_structure_entity ignores the finalize flag).
- D. [done 2026-12-06, last 9cd7fb982; 022971417 was already in] region/order: 8cbb19a3c, 14784b175, 022971417, cbc9b9d00, 99bca361a, 14b1113f3, a2053cc72,
  ff8b688b4, 7d6ace802, mansion (cd8a7c062, 981fe5b2d, 27ba75f9c), end crystals in spikes
  (351098290), structure mob finalize (1afd5e10e), seeded generation spawns (4ed958e54), biome zoom
  (5ff13ebf4), proto save of starts/entities (aa1e31f2e, b04de5045), collision-full template order
  (781f65b74), tree edge double plants (b6076eefe).
- E. [done 2026-12-06: 1785f64db fitted to our tracker without the ticking ring; /forceload now syncs forced chunks to the FULL-2 forced ticket in update_active_chunks, plugin tickets too] chunk ticking: tick only with the 3x3 loaded (1785f64db), /forceload ticket (f19e2f654: our
  forceload adds no ticket at all).
- F. [done 2026-12-06] ender dragon phases and parts (a817fc76c): taken over the fork's dragon with the
  fork's Paper events moved onto the new phases (change phase now also takes a plugin's new phase,
  flame, shoot fireball), the fork's HurtingProjectile dragon fireball kept, projectiles hit the parts
  through the fork's `entities_in`. The whole mfr triage is done.
- Monolab request done 2026-12-06 (973ae730f, reply msg_afc5cd9549bb): generation worker pool (plugin-with-generation-workers world, Plugin::register_generators), chunk-buffer set-biomes / set-all-biomes.

## Known differences from vanilla

Pruned 2026-12-14: the cross-dimension teleport, function queue, loot, `onPlace`, most
advancement, mob mace, player `damageCooldown` and lightning entries were already fixed (see Done:
2026-12-12 command queue, 2026-12-13/14 "every vanilla difference" pass).

- RNG sources: loot rolls from vanilla random sequences (2026-11-27). Explosion block order, TNT
  and item velocities etc. still use thread generators where vanilla uses `level.random` /
  entity `random`; those are unseeded `RandomSource.create()` in vanilla too, so only the
  generator differs (same odds, neither is seed-reproducible).
- Bedrock maps: implemented but off by default until checked with a client (item 1).
- Structure starts: stored in the chunk `structures` tag like vanilla since 2026-11-27; chunks
  Pumpkin saved before that still regenerate their starts from the seed.
- Functions: tasks queued at the running frame's own depth before a source's command could end
  up after the commands started from inside it (no vanilla command does that).
- Structure references: kept in the start chunk's tag like vanilla when the chunk is loaded;
  for a chunk that is not loaded the count waits in `pumpkin_structure_references.dat` until it
  loads (vanilla loads the chunk).
- Advancements (not rechecked 2026-12-14): player_interacted_with_entity may pass the stack used
  where vanilla passes air when the interaction did not use the item.
- Data pack worldgen leftovers: see the 2026-12-14 F-G entry in Done (postponed by the user).

## Upstream

- 2026-12-13: cherry-picked upstream `0674049bb..6f6321a82` (151 commits looked at, about 70 taken;
  the last synced upstream commit is now `6f6321a82`). Backup of `dev` before the sync:
  `backup/pre-upstream-sync-2026-12-12` (local branch).
  - Taken: datapack selection and feature flags #4697 (`set_game_rule` now returns `bool`, the
    fork's `WorldGameRuleChangeEvent` kept), locate's weighted structure sets #4461, blaze height
    offset AI #4816, Bedrock 1.26.70 #4873 (protocol 2259, Java stays 26.4; `pumpkin-data`
    regenerated from the new Bedrock assets only), chunk IO on rayon #4827 (`chunk_io_threads`),
    AWS-LC rustls provider #4892, villager trade codec defaults #4836, player equipment on death
    #3395 (armor and offhand now drop with the inventory, without mob drop chances), experience
    overflow #4851, sulfur cube optional sounds #4911, `Monster.updateNoActionTime` #4880, BOM
    tolerant JSON loading #4747, many small fixes. Food sounds after #4770 stay the fork's (no
    second burp). Structure paths now reject dot-only components.
  - Skipped (the fork has its own version): strider, polar bear, goat, fox, skeleton, stray,
    nautilus, minecart, happy ghast, illusioner, pillager, vindicator, evoker/vex, ravager, witch,
    patrol spawner/raids, cushion, bell, ocelot parts, natural spawn alignment #4839, fall
    distance #4823, fire spread radius, `/me` logging, day-time persistence #4913, the upstream 26.4
    port #4872 and its version bump to 0.3.0, the lighting engine #3238, block entity flush
    #4857, melee route reuse #4876, entity dimension transfer #4881, WIT v0.2 API extensions
    #4750/#4847, the native-wit runtime #4748, deleting Wasm v0.1 #4877 and WASI p2 #4899 (the
    fork's plugins still use them), CI, CODEOWNERS, docs, Matrix links and agent skills.
  - Follow-ups to compare with vanilla (from the skipped commits), still open: navigation route reuse;
    multiworld seed API; sky cut height.
    Upstream's 26.4 port #4872 compared 2026-12-16 (`c1bd48023..ccc8ad546`): the gaps found are
    ported (post-attack enchantments of projectiles/fangs/dragon, stalagmite fall damage type,
    per-effect particles, fall location, ridden knockback, dragon climb rate, wither immunities,
    amethyst chime, straw bed breaking, egg sounds, time argument, `centerCorrect`). Checked:
    `cargo check`, command/protocol lib tests, full run before the push 2026-12-16 (clippy
    clean, workspace tests 2213 pass, pumpkin-tester 2/2); not tried with a client. Not compared: Bedrock `data_driven_blocks`. Done 2026-12-13, see "Done".
  - Checks: `cargo clippy --workspace --all-targets` clean; `pumpkin-util`/`pumpkin-protocol` lib
    tests pass; `pumpkin-core` lib 1067/1067; `pumpkin-tester` 3/3 (210 GameTests + bots).
  - WIT v0.2 changed with Bedrock 1.26.70 (one more container-name enum case, `v-1-26-70`):
    v0.2 plugins must be rebuilt to load (addon-smoke was rebuilt; Lantern and Shade need it too).
- 2026-11-28: cherry-picked upstream `d0c0a5d..0674049bb` (37 commits; the fork's history has no
  common ancestor with upstream since the 2026-11-26 reset, so `git merge` is not usable: pick
  commits with `git cherry-pick -x` from the last synced upstream commit, now `0674049bb`).
  Skipped: `event` as a WIT resource #4609 and the v0.2 guest SDK #4606 (the fork's v0.2 events,
  priorities and Monolab addon depend on the variant), the gametest/tester rewrite #4480 (removes
  `pumpkin-tester` bot tests and builtin game tests, re-adds AGENTS.md), the docker workflow, and
  the copper golem #4663, armadillo #4661 and blocked shulker box #4626 ports (the fork's own are
  kept). Sniffer #4652: the fork's sniffer kept, upstream's pathfinder helpers taken. Taken with
  fork fixes on top: effect sources and `effects_changed` conditions, enchantment post-attack
  effects (#4635; `EntityDamageItemEvent` now in `damage_equipped_item`), property slots and the
  data-driven fluid system #4512 (custom-block guard moved to `Block::with_properties_of`, fork
  datapack load order kept), leads #4647 (plugin cancel on snap kept), preserved chunk tags #3707
  (`structures` stays the fork's field), PlayerTransferEvent #4504 (one more v0.2 event: WASM
  guests must be rebuilt), Wasmtime 51, zlib-rs/zrip, `/perf`, teleport id and duplicate XP
  packet fixes. Axolotls now use `Bucketable` (they had their own pickup that gave no axolotl
  bucket). Checks: workspace clippy clean, 974 core lib tests, tester 2/2.
- 2026-11-19: 7 commits up to `d0c0a5d` (panda parity #4482, axolotl #4502, sweep particle at
  the attacker, heightmap coordinate order, tick sprint report, leash tester). Kept the fork's
  axolotl and brain behaviours (a fuller port of the same PR, with plugin event exclusions);
  upstream's lingering potion rehydration calls the fork's `rehydrate_axolotls_around`; took
  upstream's panda (it already has the fork's recessive-gene variant and ambient sounds).
- 2026-11-18 (second): 4 commits up to `e3a05ed` (snow golem parity, `Shearable` trait, wither
  despawn, respawn drop pickup). Took upstream's `Shearable` (fires the same plugin events),
  snow golem, generic biome boolean attributes and hand-consistent entity interaction; kept the
  fork's copper golem pattern on upstream's golem pattern code, the copper golem's empty-hand
  item return, armor stand interact-at, and spawn weights (biome data regenerated). The first
  2026-11-18 merge had lost its upstream parent (a stash dropped `MERGE_HEAD`); `ad5dd0c` records
  it with `-s ours`. Don't stash during a merge.
- 2026-11-18: 6 commits up to `24adcef` (bees and hives, item stacking on contact and pre-merged
  explosion drops, hopper/container rewrite #4054, terrain and protocol perf). The fork keeps its
  hopper, hopper minecart and dropper (vanilla-structured, checked with redstone-compare) with
  upstream's callers adapted; upstream's chest halves and loot unpacking (`LootGenerateEvent`,
  origin at the half's center) now serve barrels, dispensers, droppers and pots too; upstream's
  falling block rewrite carries the fork's anvil/stalactite damage and landing sounds; upstream's
  explosion drop merging and team check sit under the fork's fire, knockback packet and
  projectile ownership.
- 2026-11-16 (second): 3 commits up to `2285efe` (vanilla workstation menus: smithing, stonecutter, loom,
  grindstone, enchanting ...; faster entity tracker; typos bump). Kept the fork's cartography table
  menu (map lock/scale through the fork's post-processing) and the fork's map/compass inventory
  ticking; upstream's shared chunk encoder now records `remap_generation` like the other path.
- 2026-11-16: 3 commits up to `79c88fd` (26.3 item data components, container metadata,
  equippable/binding curse/drag limits, crafter remainders). Upstream's `BlocksAttacks`,
  `DeathProtection` and `DamageReduction` types, codegen and codecs replaced the fork's; the fork
  keeps the shield/totem flow in `living.rs`, loot tables on barrels/dispensers/droppers, the
  shulker lid, maps (upstream's `resolve_map_post_processing` calls `map_post_process`), copper
  golem statue pick item, drag spreading and `map_decorations` as data.
- 2026-11-15: 19 commits up to `4dd7d73`. Upstream's block commands, weather ticks, worldly
  container API, composter, cauldron, dripstone, crafter, dispenser, bone meal, buckets, chest
  boats; the fork keeps hoppers/droppers, block spawner SpawnData, brewing slot rules, falling
  stalactites, piglin anger from chest boats, bogged arrows. README stays the fork's.
- Earlier: projectiles are upstream's (plus the fork's arrow effects); explosions stay the fork's
  with upstream's source helpers on top.
- Overlap to watch: upstream has its own phantoms, turtles, zombie family, cat spawner, village
  siege and spear goal (the fork took theirs). The fork still has its own brain-based piglin,
  armadillo, axolotl, goat, happy ghast, sniffer and strider.

## Background

### Plan agreed with the user (2026-11-10)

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

### Custom block registry design (2026-11-21)

Survey (call sites outside `generated/`): `BlockState::from_id` 235, `Block::from_state_id` 176,
`.to_state()` 184, `.to_block()` 78, `Block::from_name` 37, `block.properties(..)` 49,
`format!("minecraft:{}", block.name)` 40. Everything goes through five generated lookups
(`BlockState::from_id`, `Block::from_id`, `BlockId::from_state_id`, `to_be_network_id`,
`Block::from_name`/`from_registry_key`), which index static tables without a bounds check
(`BlockStateId`/`BlockId` are only constructible below the count). The only other tables indexed
by state or block id are `COLLISION_SHAPES` (through `BlockState`), the random-tick bitset
(bounds checked), `block_remap::TABLE`, `frozen_states`, `BlockRegistry::block_indices`,
`entity/mob` spawn tables and the WASM block listings (all sized by `COUNT`).
Paths that serialise a state by name: Anvil palette (`chunk/format/mod.rs`, read through
`BlockStateResolver::resolve_simple`), `BlockStateCodec` (falling blocks, structures,
block-state NBT), the pump format (raw ids!), commands (`BlockArgumentConsumer`), debug output.
Network: every Java/Bedrock write already goes through `block_remap::client_state` /
`bedrock_runtime_id`. Lighting, collision, mining and pathfinding only read `BlockState` fields
(`luminance`, `opacity`, shapes, `hardness`, flags), so a custom state that fills those fields in
works there unchanged.

Layout:
- Ids: vanilla states `0..STATE_COUNT`, custom states appended right after, up to `u16::MAX`
  (about 35k free). Blocks the same (`BLOCK_COUNT..`). `BlockStateId::new`/`BlockId::new` accept
  registered custom ids; `new_vanilla` (const) is for generated constants.
- `pumpkin_data::custom_block`: fixed-capacity static arrays of `AtomicPtr` (zeroed, in .bss) for
  `BlockState`, per-state extras (block id, client state, property values, overrides) and `Block`.
  A registration leaks its `Block`, its contiguous `[BlockState]` and extras, stores the pointers,
  then publishes the new count with `Release`. Readers check `id < vanilla` first (the only cost
  when nothing is registered: one predictable branch), otherwise one `Acquire` load. No lock.
- Registration is open while plugins load (`on-load`) and is closed by `custom_block::freeze()`
  before the worlds load; later plugin calls get an error. The only post-freeze additions are
  internal placeholders (below), appended the same lock-free way under a writer mutex.
- Names: custom blocks keep the full `namespace:path` in `Block::name` (vanilla names have no
  namespace); the `minecraft` namespace is refused. `Block::from_name` falls back to a frozen
  name map. `Block::registry_name()` gives `minecraft:stone` / `ns:path`.
- Properties: arbitrary string properties (`name -> values`), states are the cartesian product in
  vanilla order (last property varies fastest). `Block::properties()` stays `None` for custom
  blocks (vanilla behaviours see a property-less block); `custom_block::state_properties(id)` and
  `custom_block::with_property(id, key, value)` serve them. `state_name_and_properties` /
  `resolve_state(name, props)` are the shared by-name codec for vanilla and custom states.
- Per-state attributes: hardness, luminance, opacity, collision/outline shapes (appended to a
  dynamic shape table after `COLLISION_SHAPES`), piston behaviour, vanilla sound group, note
  block instrument, flags (solid, full cube, occludes, replaceable, tool required, random ticks,
  redstone conductor) derived from the shape unless overridden. Per-block with per-state
  overrides: blast resistance, map colour, loot table id, custom string sound group. Tags: a list
  of tag names per block; `Taggable` checks them for custom blocks (so `mineable/pickaxe`,
  `needs_iron_tool`, `climbable` ... work through the existing tag checks).
- Client: every custom state names a vanilla state (`client-state`, required). `block_remap`
  returns it for custom ids even while no plugin remap exists; Bedrock uses the runtime id of
  that vanilla state.
- Behaviour: `BlockRegistry::get_pumpkin_block` returns one shared `CustomBlockBehaviour` for
  custom ids; it calls the plugin only for the callbacks the block registered (bit mask).
- Save: Anvil palette by name and properties. Unknown names on load (plugin removed) become
  placeholder states: one placeholder block per distinct `Name`+`Properties`, registered on the
  fly, that saves back exactly what was read. Placeholders are unbreakable full cubes shown as
  bedrock. When the plugin is back, the name resolves to the real block again.
- Pump format stores raw ids, so it gets a per-chunk table of custom ids by name.

### BotMark

`Pumpkin-MC/BotMark`, built against this fork's protocol crates with a `[patch]` and `cargo update`.
4 vCPU Xeon 2.1 GHz, 15 GB, bots on the same machine, all bots near spawn, view distance 10.
| bots | P50 before | P50 after | P99 after | TPS after |
| 50 | ~11 ms | ~8.5 ms | 13-21 ms | 20 |
| 100 | ~20 ms | ~13.5 ms | 20-52 ms | 20 |
| 200 | ~60 ms | ~27 ms | ~51 ms | 20 |
("after" numbers are from the profiling build: LTO off, frame pointers on.)

### Redstone comparisons so far

All 55 scenarios match vanilla 26.3 tick for tick (2026-11-17, again 2026-11-18 after two upstream merges; the last four came from the `dev` branch: `tnt_dupe`, `tnt_dupe_control`, `observer_pumpkin_farm`, `slime_riders`). The first 24: repeaters, pistons and races
(wire `HashSet` order), observers, QC, torches, slime, comparators (chest NBT, compare/subtract),
hopper ping-pong, dropper into chest, powered rails, TNT ignition, pistons moving entities (push,
wall, slime launch, elevator, honey). `hopper_ping_pong` differed in one vanilla run only.
Third batch (entity counts): coral-fan TNT dupe and its no-fan control, push limit 12/13,
slime/honey split, observer cane farm. The first scenario after a fresh vanilla start can lag by a
few ticks (`repeater_line` did once); rerun before chasing it.
Fourth batch (containers behind hoppers, upstream's code since the 2026-11-16 merge): composter
(pumpkin pie levels, ready after 20 ticks, drained), brewing stand (fuel, bottles, ingredient from
two sides), furnace (input from the top, fuel from the side), crafter (slot spreading), chiseled
bookshelf, jukebox, decorated pot; then a full two-item smelt drained from below, brewing to the
end (440 ticks) and a crafter crafting sticks on two pulses (`item` count).
Fifth batch (2026-11-17): jukebox drained by a hopper, hopper minecart on a detector rail pulling
a chest, chest boat on a hopper, sticky pistons with 0/1/2-tick pulses (block spitting), an
observer clock driving a sticky piston, four slime engine readings. The area clear now also
empties 10 blocks above it: launched entities reach the natural terrain there, which differs
between the two worlds (`slime_launch` diverged once the vanilla world was regenerated).

## 2026-11-30 parallel audit backlog (from read-only agents; re-verify against bytecode before fixing)

Player area, done in 3001afd05: dig level events, stage cap, mined stat gate, game-master blocks, onHitBlock, resync/abort, drop stat/thrower/Q-drop, shield knockback and disable, damage gamerules.
Player area, done in da16b3920: fishing pull (no vertical term for entities, canInteractWithLevel), fishing_rod_hooked trigger (entity hook, whole loot list, rod and entity predicates), one XP orb per caught item, Luck of the Sea.
Player area, done on 2026-12-03 (see Done): spear stabAttack. Checked, nothing to port: the rod FINISH event is there; vanilla does not release a hook on a dimension change (the cached owner stays, `shouldStopFishing` only tests alive/spectator, the rod and 32 blocks).

Goals, done on 2026-12-02 (see Done): skeleton arrow power, EatBlockGoal tick rate, bred_animals contexts, RandomStroll controlling passenger, OwnerHurtByTarget no_wolf_retaliation, bow either hand, strafing lookAt, ticksUsingItem, door 2001 air, DefendVillage potentialTarget, Tempt pRot, FollowOwner alive check.
Goals, done on 2026-12-03 (6c5e13171): door game event source entity, bow interval only at reassessWeaponGoal (spawn/load/equipment change).
Goals, done on 2026-12-07 (see Done): SwingState and the BreakDoor `!isSwinging` check.

Brain, done on 2026-12-02 (see Done): InsideBrownianWalk, SetWalkTargetAwayFrom.pos, trading sink wasHurtRecently, scan-order POI queries, no alive filter in PoiCompetitorScan/YieldJobSite, LivingEntity.isAlive in EntityTracker/AnimalMakeLove, bell game event source, PlayTag walk target.
Brain: `GlobalPos` keys by level and POI sections scan in vanilla's per-type hash set order since 2026-12-07 (types by id; vanilla's type order is identity hashed).

Physics, done on 2026-12-03 (see Done): concrete powder onLand neighbours, fall distance order + HIT_GROUND, mending (repair_with_xp, recursion, rounding), stuck XP orbs collide, restituteMovementAfterCollisions + bounceOn + BOUNCE, fluid current minimum push, stepOn at getOnPosLegacy for all entities, item merge target, thrown_item_picked_up owner, falling block fallDistance, brushable onBrokenAfterFall, resting item block effects, strider swims in water.
Physics, done on 2026-12-03 (second entry in Done): non-player fall flying, falling block fall distance. `getAirDrag` checked: `is_flutterer` is `omnidirectional_air_mover` for mobs and false otherwise, like vanilla.
Physics, done on 2026-12-07 (see Done): every entity keeps a fall distance.

Blocks, done on 2026-12-02 (see Done): fluids (canHoldAnyFluid tag, beforeDestroyingBlock, legacy isSolid, source spreads to sides, 3-source spread, canBeReplacedWith, waterlogging on source formation, lava getSpreadDelay and fizz), bamboo age, fire tick, ice melt, snow melt, sweet berry BLOCK_CHANGE.

World, done in 735976709: weather cycle (inverted flag), advance_weather gamerule, canHaveWeather, Peaceful checkDespawn, raid omen level 0 + amplifier+1 + RAID_OMEN trigger, isValidEmptySpawnBlock, custom-named mobs despawn, isRaining/isThundering levels, sleep weather reset, rain packets to all players, raids gamerule and POI centre.
World, done in 94fa997b8..8ac38c970 (2026-12-02): raid port (village/chunk checks, LOSS, centre move, spawn pos validation, ravager riders, finalizeSpawn + applyRaidBuffs, raider ids, deaths and heroes, Raider.aiStep join/rejoin, dropped raiders, one horn, raids.dat save/load); natural spawn and spawner checkSpawnRules/checkSpawnObstruction (isUnobstructed); isRedstoneConductor; inhabited time/thunder only in spawning chunks; snow pushEntitiesUp; cauldron biome at topPos.
World, done on 2026-12-03 (see Done): mob-specific checkSpawnObstruction/getWalkTargetValue overrides, first raid id 2.
World: the raid bar keeps an unloaded raider's last health (done 2026-12-07).

## 2026-11-30 other-fork backlog (from triage of Kabocha, PumpkinPie, Jack-o-Lantern, mfrischbutter, PEX, jk, kyttu, bharat, adi; re-verify against bytecode)

Done in 15bbf89fc. Forks are fetched as `refs/forks/<name>` (kabocha, pie, jol, mfr, pex, jk, bharat, adi, kyttu, cloud, papokin); re-fetch on a new machine.
Rejected after bytecode check: kabocha f24bf47ec (spawn cluster 6 attempts: the local is unused).

Small, confirmed: all done on 2026-12-02 (see Done). Already matched vanilla, nothing to port:
CProjectilePower (pie 02820937f), sequential tick drain (mfr 36bb26036), spawnpoint feedback args
(kabocha f9b336c5c).
Large:
- [done 2026-12-03] loot functions (pie e977fd104.., jol ed8ecfee0): JSON-backed, checked against 26.3 bytecode
- [done 2026-12-03] execute store / macros / if function / return (jol 16f9b2056, 8a82d033b; kabocha 9e253a8fd): ported from 26.3 bytecode instead
- [done 2026-12-03 5310e5297] scoreboard objectives list/modify/setdisplay, players list/display; LevelTicks with i32 delays (jol 6ac69fab7)
- mfr worldgen series (templates/jigsaw/structures, dripstone 2aba6bc49, chunk scheduler 714a51fc6/57908f4e9, neighbour-ready ticking)
- [done 2026-12-03] RailState port (jol 6d7095ea8); creaking heart tick (kabocha 296b6cccd..): both ported from 26.3 bytecode
- [done efccc1031] offline UUID MD5, like vanilla `createOfflinePlayerUUID` (rejected 2026-12-12, then chosen by the user on 2026-12-16). Player data an offline-mode server saved under the old SHA-256 UUIDs is not migrated.

## Done

- 2027-01-02 (scheduled cloud run) LEFTOVERS block items:
  - `/gamerule block_drops false` did not stop block drops: only infested blocks, spawners and hives checked it. Loot, ore XP, explosions, fluids, rails, bonemeal flowers, berries, hoes and armor stands do now (`World::pop_resource`, vanilla `Block.popResource`/`popExperience`). `World::drop_stack` stays ungated for dispensers, brewing stands and mobs.
  - A dirt path placed under a solid block places dirt; only a player's placement summons the Wither (not `/setblock`); a sponge breaks a block that cannot survive drained; seagrass goes into a bubble column; cocoa and mangrove leaves bonemeal send no neighbour update; a furnace keeps its progress on an input without a recipe; a missing jigsaw `name`/`target` is `minecraft:empty`.
  - Classes to record as compared: PathBlock, SpongeBlock, CaveVines. The others were read only in the method that differed.
  - One new test (`block_drops`). The two wither pattern GameTests expected `setblock` to summon; they place the last skull with a dispenser now. Local `pumpkin-tester` passes (212 GameTests). Not tried in a client.
  - Open, bot harness (pre-existing, no code changed): `SIGN_UPDATE inside the edit buffer was rejected` is frequent, not rare. Unchanged `dev` pinned to two cores failed it 5 of 12 runs (measured by another cloud session), this branch 8 of 19. Worth a fix of its own. Other single failures under two cores: `Cancelled snow formation must leave all four positions unchanged`, `missing bot for the client item view test`.
  - Open: one CI run (`e81f027f`) hung for 30 minutes after `redstone_input_timing` and before the GameTests; 19 local runs on two cores did not hang. Cause unknown; if it happens again, take thread stacks (`gdb -p <pid> -batch -ex 'thread apply all bt'`).
- 2027-01-01 (scheduled cloud run) block classes compared by three agents:
  - Fixed: pale moss carpet sides on leaves, pumpkins and other full shapes (`MultifaceBlock.canAttachTo`); a conduit in falling water is waterlogged; ladder placement when the clicked block is replaced; jigsaw blocks in mirrored structures faced the wrong way; only a creative player takes a barrier's water (`BarrierBlock.pickupBlock`); warped nylium bonemeal uses the `nylium_bonemeal` feature, crimson no longer needs nylium under each plant; mangrove roots are not pathfindable (mobs spawn on them); trial spawners eject consumables and keys (`TrialSpawnerConfig.Builder.lootTablesToEject`, missing from the generated data).
  - Review fix: a rider restored onto a vehicle before it was spawned for them gets its effects when it is paired.
  - Classes to record as compared (`compare.mjs done` on the user's machine): FallingBlock, ColoredFallingBlock, SandBlock, ConcretePowderBlock, SnowLayerBlock, SnowyBlock, WetSpongeBlock, CocoaBlock, StemBlock, AttachedStemBlock, AzaleaBlock, CaveVinesBlock, TwistingVinesBlock, WeepingVinesBlock, KelpBlock, LilyPadBlock, HangingRootsBlock, SporeBlossomBlock, DryVegetationBlock, TallDryGrassBlock, ShortDryGrassBlock, NetherSproutsBlock, LeafLitterBlock, CactusFlowerBlock, BushBlock, FireflyBushBlock, MyceliumBlock, HugeMushroomBlock, MangroveLeavesBlock, SnifferEggBlock, AmethystBlock, AmethystClusterBlock, NyliumBlock, MangroveRootsBlock, FenceBlock, LanternBlock, ChainBlock, CarpetBlock, WoolCarpetBlock, MossyCarpetBlock, TorchBlock, LadderBlock, ConduitBlock, GlazedTerracottaBlock, HayBlock, AbstractCrystalClusterBlock, StainedGlassPaneBlock, HalfTransparentBlock, CryingObsidianBlock, AbstractChestBlock, TrappedChestBlock, EnderChestBlock, CopperChestBlock, BarrelBlock, LightBlock, AnvilBlock, PlayerHeadBlock, PlayerWallHeadBlock, HangingSignBlock, PlainSignBlock, ChangeOverTimeBlock, WeatheringCopper (and the chain, grate, slab, stair, trapdoor variants), BrewingStandBlock, GrindstoneBlock, VaultBlock, BeaconBlock, RedstoneLampBlock, TrialSpawnerBlock, JigsawBlock, CartographyTableBlock, SmithingTableBlock, CraftingTableBlock, FurnaceBlockEntity, SmokerBlockEntity, BlastFurnaceBlockEntity, DropperBlockEntity, DaylightDetectorBlockEntity, ComparatorBlockEntity, Hopper, LidBlockEntity, TheEndPortalBlockEntity, PlayerDetector, BarrierBlock. Shapes and client-only effects were not compared.
- 2027-01-01 (scheduled cloud run) two LEFTOVERS items:
  - Creaking paths stop 32 blocks from its heart (`Creaking.HomeNodeEvaluator`, `WalkNodeEvaluator::home_limit`).
  - Effect packets go only to the entity itself and its player riders; riders get the vehicle's effects on mounting and lose them on dismounting (`ServerPlayer.onEffectAdded`/`startRiding`/`removeVehicle`, `LivingEntity.sendEffectToPassengers`). Java only; Bedrock packets as before. A removal is sent only when there was an effect.
  - Not tried in a client. Check in game: status icons and darkness fade-in, riding a horse with an effect, a creaking chased away from its heart.
- 2027-01-01 `RemoveStatusEffectsConsumeEffect`: the `remove_effects` consume effect takes a `#tag` of effects. Tags inside tags count there and in `/effect` (`DatapackManager::get_tagged_effects`). First pull request of the cloud flow.
- 2027-01-01 full checks of everything since 6bedf2b89, then pushed: format and clippy clean (lint fixes only), workspace tests pass, tester 2x, redstone equal, parity only the known `nextGaussian` last bit. Work notes are tracked in git from now on; cloud session and review rules are in AGENTS.md. Not tried in a client.
- 2026-12-29 `Player`, `ServerPlayer`, `ServerPlayerGameMode` and the scoreboard criteria compared a second time, method by method (local commit 9c587ac7f, not pushed; the user stays with Claude Code, no handover to Codex). `cargo check` of core and both wasm hosts is clean, 224 touched lib tests pass. Still not run since 6bedf2b89: clippy, workspace tests, tester 2-3x, redstone, parity. Not tried in a client.
  - Fixed: scoreboard criteria (health, food, air, xp, level, deathCount, kill, team kill, every statistic) were not kept up to date; air and drowning; total experience was not stored; kill credit and statistics; sleeping, camera, spectators using items, attack rules, mining particles; creative mode put a burning player out.
  - New live tests with real players: `entity/player/vanilla_tests.rs` (a small fixture that can be reused).
  - Check in game: a sidebar with `health` and `xp`, drowning and bubble columns, dying and respawning with and without keepInventory, beds, switching game modes.
  - Next: `world/entity/ai`, then `world/level/block`, `server/level`, `world/phys`.
- 2026-12-29 items, inventory, menus and recipes compared completely (`world/item`, `world/inventory`, `world/entity/npc`; local commits bb62ccaad, 8b8811fac, a00852133, 6d8fd8358 and the one after it; not pushed). Only `cargo check -p pumpkin-core --tests` and the touched lib tests were run (157 core, 43 data). Not run since 6bedf2b89: clippy, workspace tests, tester 2-3x, redstone, parity. Not tried in a client.
  - Found on the way: the `pvp` game rule and a team's `friendlyFire false` did not stop melee, potion and other player damage (only arrows, wolves, explosions). Now in `Player::can_harm_player`, checked in `Player::damage_with_context`. `ServerPlayer` and `Player` were already marked as compared then, so older marks are not proof: worth a second look at both.
  - Spears hit the ender dragon (its parts); eating from the off hand no longer eats an equal stack of the main hand; a use stops when another item takes its place; the Paper consume event runs when the item is consumed, not on every right click; items that do not fit are dropped without counting as thrown; offers in `/summon` data use vanilla's defaults (maxUses 4, xp 1, priceMultiplier 0); `allow_duplicates` of trade sets.
  - Data: all files of the jar's `data/minecraft` equal ours (`tools/vanilla-compare/data-diff.mjs`; unpacked jar data in `D:/dev/cache/vanilla/26.4/data-jar`). `assets/items.json` equals vanilla's item report, and `crates/pumpkin-data/tests/vanilla_components.rs` checks that all 1686 items' default components are written like it.
  - Check in game: PvP with teams and `/gamerule pvp false`, eating with both hands, shields, buckets, scaffolding, villager trades, recipe book.
  - Next: `world/entity/ai`, then `world/level/block`, `server/level`, `world/phys`; before a push the full checks above.
- 2026-12-28 `LIVE.md` section 1, first pass (local commit, not pushed; workspace `cargo check` clean, lib tests of core/world/protocol pass; clippy, full tests, tester, redstone and parity comparisons not run; not tried in game). 130 more classes in `checked.txt`, 630 left in section 1.
  - Projectiles, block effects while moving (`entity/inside_effects.rs`), conversions, spawn rules, saved ticks; growing plants, panes, skulls, neighbor updates, nether portal search/creation/exit (`world/portal/nether.rs`).
  - Structure pieces (fortress, mineshaft, jigsaw, monument, shipwreck, ...): newly generated chunks can differ from ones generated before.
  - Commands (forceload, gamerule, worldborder, bans, op, whitelist, clear, spawnpoint, bossbar, dialog, fetchprofile), JSON list dates, advancements save format, recipe tags and displays. Old files are still read.
  - Player `respawn` is saved with `yaw`/`pitch` (was `angle`, which vanilla cannot read; still read). World border damage and buffer are f64.
  - After it, from `tools/vanilla-compare/LEFTOVERS.md` (local commits, only `cargo check --workspace --tests`): saved custom boss bars; consume/riding/spear triggers; item name and custom data on
    lingering clouds, arrows and tridents; Halloween pumpkins; raider and panda goal order; drops of a planted huge fungus; shape update limit 512 and `max_chained_neighbor_updates` (config);
    portal entry measured without a complete frame, movement turned by the portal; data pack transmute/dye/imbue recipes keep components, `show_notification` for every recipe, optional smithing parts.
  - Then (local commits, `cargo check -p <crate> --tests` and the touched tests only): `090d04528` inline dialogs validated, sound and post effect suggestions; `b6e92d82f` structure bounds read from saved chunks, data pack spawn overrides;
    `cb45ba04f` mob variants picked from the registries' spawn conditions (`entity/variant_spawn.rs`); `e66abf1ae` jigsaw data pack options (two-sided limits, start heightmap, inline processors), jigsaw block shares `/place jigsaw`;
    `3b2c9d384` block and entity `components`/`predicates` in loot and advancement conditions.
    `456563286` locate_offset from the data; then features in jigsaw lists placed in list order (one `place_element` for generation and `/place jigsaw`).
  - Section 1, joining (pumpkin-tester passed once after it): configuration phase in vanilla's order (registries, code of conduct, resource pack, join) with keep-alives, so a slow resource pack no longer drops the player after 30 s; `enable_code_of_conduct` + `codeofconduct/<lang>.txt`;
    pack id/JSON prompt; more `server.properties` keys; "Incompatible client" text; refused transfers get their reason.
  - Loot: `survives_explosion`/`explosion_decay` always draw a random, `limit_count` with min > max. Mark classes with `compare.mjs done <srcs> <Class>` (class name only, no path).
  - Join: a player without saved data starts in the world spawn's dimension, and the join packet names that dimension (only `cargo check`ed). Then 7904566f4: respawn, End exit and console use the world spawn's dimension, a data file without `Pos` starts at the world spawn, `joined.renamed` message. Left: a world spawn inside the End itself (End exit with target == current world returns early).
  - Loot is compared completely: 5c1dc2d1d (all number providers in `world/loot/numbers.rs`, shared with `/compute`, which now takes a plain number as an id like vanilla) and 299f9dc62 (`slots` entry, item/table lists, `test` ranges, clocks, fluid/light/smoke location checks). Unit tests for loot, /compute, predicates and advancements pass (93); the workspace compiled before 299f9dc62. Not run since 6bedf2b89: clippy, workspace tests, tester 2-3x, redstone, parity (tester passed once after 88e0b370a). Not tried in a client. Gaps: LEFTOVERS.md.
  - Triage (2026-12-28, `tools/vanilla-compare/triage.txt`, used by `live.mjs report`): 1531 classes / 65k code lines still need a comparison by hand (978 / 51k of them run in play); done 848 / 80k, so about 55% by lines. Sorted by path and name only, not by reading: a class that turns out to show in play goes on a `keep` line. Not counted at all: `nbt`, `network` (packets, chat components), `stats`, `tags`, `locale` are not in `srcs4`. World generation (503 classes) is to be compared by generated chunks against vanilla; that tool does not exist yet.
  - Next: items with inventory and recipes (`world/item`, `world/inventory`), then `world/entity/ai`, `world/level/block`, `server/level`.
  - Next: the rest of LEFTOVERS.md, then the rest of section 1 (server/level, server/network, inventory, recipes, phys/shapes).
  - Check in game: nether portal travel both ways, lava/water/fire/powder snow contact, splash potions and pearls, `/bossbar`, `/worldborder`.
- 2026-12-28 tools `live` and `pumpkin-parity` built, and what they found fixed: pistons moved anvils, grindstones and lodestones; Xoroshiro
  `nextInt(bound)` redrew at the wrong threshold; rays hit the water of waterlogged blocks as if it were the block; outlines of grass and tall plants were offset;
  look vectors without the sine table; `Vec3.normalize`, FMA and `atan2` last bits; fire, chorus and anvil rotation; `particleStatus` of client information.
  Pushed 2026-12-28; the redstone comparison was not rerun. Checks: workspace clippy clean, workspace tests pass, pumpkin-tester 1/1.
  Item component hashes and saved forms made equal to vanilla the same day (pushed 2026-12-28): all 25,152 defaults and about 170 samples
  (`tools/pumpkin-parity/components.txt`) match; books keep `filtered`, `can_break`/`can_place_on` read `nbt` as SNBT (`pumpkin-nbt` `snbt.rs`, reader installed in `Server::new`).
  Redstone comparison rerun after the hash commit: 2340 lines equal. Checks at the end: workspace clippy clean, workspace tests 2238 pass, pumpkin-tester 1/1. Not tried in game.
  Known: potion `hidden_effect` is not kept; the `components`/`predicates` of block predicates are neither matched nor sent.
- 2026-12-24 natural spawning, entity tracking, pistons, fluids, structure blocks, animals and mobs compared with 26.4, and what was found on the way fixed (b27bf7340, a02e48f87, 765444267, 1b9c5f1c9; pushed 2026-12-28). Workspace clippy clean, workspace tests pass (core 1085), tester 3/3, all redstone scenarios match the recorded vanilla 26.4 trace. Not tried in game.
  - Check in game: pistons, slime/honey and shulker boxes now push players on the server too (piston/slime elevators), ordinary mobs drowning, structure mobs (finalizeSpawn), happy ghast riding and scale, creaking freeze, grown babies leaving boats, copper golem turning into a statue on a lead.
  - Partly compared, not marked done: BlockBehaviour, Block, BlockEntity, TestInstanceBlockEntity. Small known leftovers: `tools/vanilla-compare/LEFTOVERS.md`.
  - `checked.txt` hashes were moved to the `srcs4` sources (IntelliJ decompiler); the Vineflower output they came from is gone.
- 2026-12-23 every difference recorded in `tools/vanilla-compare/LEFTOVERS.md` fixed (pushed 2026-12-23; workspace clippy clean, workspace tests 2234 pass, pumpkin-tester 3/3 at the end; not tried in game):
  - Entities: illager/evoker/allay allies, vindicator doors, frame map markers, chest minecarts and boats, ender pearls saved with their thrower, use_remainder on fed items, attributes and sounds by distance, datapack painting sizes.
  - Inventory and blocks: quick craft state, brewing quick move, item components a block entity does not use are kept, structure/test/jigsaw blocks handle entities, open shulker box support shape.
  - Packets: recipe book placement ported from ServerPlaceRecipe (ghost recipe included), menu button checks, changed_dimension for every dimension change, idle kick exemption during the credits, chat session without service keys. Both plugin hosts compile again.
  - Left: `natural_spawner` and `spawn_finder` see an open shulker box as closed.
  - Watch: the tester's `SIGN_UPDATE inside the edit buffer was rejected` failed once in 14 full runs and never in 120 repeats of the case; cause not found (a late packet is suspected). It now waits longer and prints the editor and chunk state if it fails again.
  - To check on a live server: recipe book clicks (single, shift, missing ingredients, furnace), a shulker box or chest with custom components after a restart, structure blocks with entities, ender pearls over a relog, returning from the end credits.
- 2026-12-17 ender dragon area compared method by method (dragon, 11 phases, parts, path, flight history, end crystal, dragon fireball, EnderDragonFight, DragonRespawnStage, podium, spikes, gateways; local commit, not pushed; cargo check clean, 13 dragon/fight tests pass; clippy, full tests and tester not run; not tried in game):
  - The fight is saved (`ender_dragon_fight.dat`) and loaded, and the dragon is saved with the world; gateways are a seeded shuffle of the 20 and run out like vanilla.
  - Boss bar: no darkened sky, shows again after a respawn, health only sent on change, dead players left out.
  - Respawn: the time-0 beams and roars happen, the pillars are rebuilt from obsidian with the right cages, invulnerable crystals beaming at (0,128,0), and the fight keeps ticking in the same tick. New dragon at the origin with a random yaw, SUMMONED_ENTITY triggered, no extra exit portal.
  - scan_state keeps the dragon the way vanilla does; egg and exit portal found at the podium's heightmap; podium uses flags 3, breaks with drops, no y=65 override. Arena ticket while players are near.
  - Crystals: entity invulnerability saved, `beam_target`/`ShowBottom` saved, `/kill` tells the fight and dragon. Dragon: table trig, vanilla path heap ties, knockback skips the just-hurt, wall breaking leaves fluids, charging timer, egg-corner player lookup. Fireball cloud also hits dying entities.
- 2026-12-17 brushing, small blocks and mobs compared (local commit, not pushed; cargo check clean, 13 touched tests pass; clippy, full tests and tester not run; not tried in game):
  - Brushing rewritten: a stroke every 10 ticks while held, 10 strokes to finish, the block covers itself up when left, loot rolled on the first stroke and shown peeking out, dropped at the brushed face. Blocks without a loot table (placed by players) now give nothing (they gave desert pyramid / trail ruins loot). `hits` is no longer saved.
  - Turtle eggs: breaking a stack costs one egg, spawn protection, sound volume/pitch, hatching without the `spawn_mobs` check. Pumpkin seeds fly out of the carved side. Campfire food drops like `Containers.dropItemStack` with a block change event. Composter: bone meal height, player as event source, item used stat. Shulker box sound volume/pitch.
  - Block sounds that played at the block corner play at its centre (cauldron, cake, dried ghast, frogspawn, respawn anchor, beehive, bell, trial spawner, lodestone, honeycomb, mud, potent sulfur). Candles, sea pickles, turtle eggs and chests check sneaking, not the pose.
  - Wither: broken blocks drop. Evoker fangs: attack sound no longer played twice. Armor stands only push rideable minecarts; armor stands, frames, paintings and leash knots cannot be hit in spawn protection or outside the border (`World::may_interact`). Elder guardian: infinite mining fatigue counts; guardian attack start syncs motion.
  - Already the same: Blaze, Phantom, Ravager, Squid, Bat, Honey, chiseled bookshelf, candles. Allay: only the methods the tool listed were looked at.
  - Not checked: composter `chance` against the 26.4 `layers` providers. Campfire food without a recipe stays (vanilla drops it).
  - To check on a live server: brushing suspicious sand in a desert pyramid and one placed by hand, breaking 4 turtle eggs, a wither breaking blocks, armor stands next to mobs.
- 2026-12-16 sniffer, enderman, ocelot, fox, shulker, goat compared (pushed 2026-12-16; workspace clippy clean, workspace tests 2215 pass, pumpkin-tester 2/2; not tried in game):
  - Shulker: the open shell is solid and pushes entities, closed shell is +20 armor (attribute modifier, was an own formula), holds on only to complete collision faces with room to open, 5 teleport tries (was 20) with border, bedrock and NoAI checks, shots up to 5.5 s apart (was 3 s), looks at its target around its attach face, silent while closed, saved as `Peek` (was `PeekAmount`, so vanilla worlds lost it), block grid snapping in `Entity::set_pos`, attach face down while riding, teleports away from a shulker box lid.
  - Fox: spawns with an item in its mouth (1 in 5), always drops it, trusts the player using a spawn egg on it, louder screech, swims from 0.25 deep, still head asleep.
  - Sniffer: avoids water unless burning or in it, mates only while idle, scenting or happy, forward push on jump, head turn 50 degrees, second eating sound.
  - Goat: kids take a parent's scream, dropped horns can be picked up at once. Enderman: only the block event position. Ocelot: already the same.
  - Left: a shulker does not cancel knockback between ticks (its motion is zeroed every tick); `Shulker.push` no-op not ported.
  - To check on a live server: opening shulkers lifting a player, shulkers in boats, end city shulkers after a restart, shulker duplication, foxes carrying items.
- 2026-12-16 differences found by the tool (pushed 2026-12-16; workspace clippy clean, workspace tests 2215 pass, pumpkin-tester 2/2; not tried in game):
  - Magma cubes are `SlimeEntity` now (the wrapper forwarded neither save nor load, so their size was lost on reload). Own jump height, jump delay, lava jump, armor per size, damage +2.
  - Slimes and magma cubes: hurt iron golems on contact, no damage without AI or against team mates, turn 10 degrees a tick toward the target, spawn size follows regional difficulty, split when the body disappears (name, team etc. kept, vanilla spacing), random direction twice as often.
  - Creepers: lit by fire charges too, sculk hears the fuse, flint and steel uses Unbreaking.
  - Nautilus and zombie nautilus: riding dash (sound, game event, cooldown) was not connected; doubled bubbles removed.
  - Piglins and brutes turn into zombified piglins through `convert_to` (nausea, drop chances, the rest of the copied data).
  - Respawn anchor sound on respawn, ender eye throw heard by sculk.
  - To check on a live server: all of the above, above all magma cubes after a world reload and the nautilus dash.
  - `compare.mjs absent`: every sound, particle and level event of server code now exists in the fork; what it still lists is client-only or data.
- 2026-12-16 23c38435c mob crossbows and raider goals (pushed 2026-12-16; workspace clippy clean, workspace tests 2215 pass, pumpkin-tester 2/2; not tried in game):
  - Crossbow mobs use the item: Quick Charge, Multishot, held arrows and fireworks, durability, sounds and pitches, arrows that cannot be picked up. Skeletons shoot the arrows they hold.
  - Raiders: homes as walk targets, celebration only after a loss, `HoldGroundAttackGoal`, recruiting through `joinRaid`, persistence during a raid, `hasActiveRaid` / `hasRaid`.
  - Compared and already like vanilla: the spin attack weapon, parrot imitation, sulfur cube and strider sounds, strider temperature event, `BellResonateEvent`.
  - Fixed after that comparison: ghast fireballs and wither skulls explode at the height limit (`killFromHeight`), they vanished.
  - Known gap: `EntityLoadCrossbowEvent` still fires for players only (its entity is a `Player`).
  - To check on a live server: pillagers with Quick Charge and Multishot, a pillager with a firework in its off hand, piglins with crossbows, a patrol that spots a player, raiders in a village and after a lost raid.
- 2026-12-16 upstream-skip follow-ups 1-4, against 26.4 (pushed 2026-12-16; workspace clippy clean, workspace tests 2212 pass, pumpkin-tester 2/2; not tried in game):
  - 1aa452e89 vex: the flapping cadence already matched; spawn enchantments were missing, and blocks still affect vexes and shulker bullets despite `noPhysics`.
  - 8c9c32667 raiders: `/item` and `/loot` slots 300-304 already existed. Fixed around them: pillager inventory merging, goals, weapon and raid enchantments, no inventory drop on death; the ominous banner (patterns, tooltip, name, rarity); the banner goal (it chased and deleted any item entity, also outside raids).
  - ae84a82a5 riding: `tickPassenger` order (riders tick right after their vehicle, also in a frozen game for what carries a player), `handleMoveVehicle` checks and the floating vehicle kick, riding statistics per ride tick (minecarts count now), lava ride trigger, skeleton body yaw on its mount.
  - Also in ae84a82a5: boarding a boat could hang the world tick. The `started_riding` trigger ran with the passenger list locked and its passenger predicate (`ride_a_boat_with_a_goat`) locked it again.
  - To check on a live server: boat, horse and happy ghast riding without rubber-banding (also with lag, up slabs, out of water and during `/tick freeze`), a second passenger, minecart distance statistic, spider and chicken jockeys, a raid captain's banner being picked up by another raider.
- 2026-12-14 runtime datapack worldgen, stages F-G and the rest (pushed 2026-12-15 with 8532b4e02 clippy fixes: workspace clippy clean, workspace tests pass, pumpkin-tester 2/2; cargo check -p pumpkin --tests and wasm host, pumpkin-world lib 383 tests, pumpkin-core datapack 64 / locate 4, pumpkin-config 27 pass; no clippy, no workspace tests, no tester, not tried in game):
  - cc1de1d05 F: structures and structure sets from data packs (`datapack/structure.rs`, `pumpkin_data::structure_registry`, `StructureKeys::Dynamic`); structures dispatch on their type; ruined portal setups from data; concentric-ring sets with other ring parameters get their own positions.
  - 5a9295ba0 G: world presets (`level-type`, `generator-settings`; a data pack preset by id), data pack level stems override the saved generator for any generator type (`WorldDimensions.bake`), dimension type fields (height/min_y/logical_height checks, coordinate_scale, ambient light, monster spawn light).
  - 87e664195 each generator keeps its own data pack biome source feature order (it was global, keyed by any shared biome: a test biome source reordered the overworld's trees).
  - 7e8ca62cd straight trunk placer `trunk_width` (`TrunkType::StraightWide`).
  - 63952be7a jigsaw pool element `corner_constraint` (`structure/corner_constraint.rs`; the structure context carries the generator's `GlobalRandomConfig`).
  - 558707c09 `domain_warp` density function (new `DomainWarp` component, volumes sampled point by point).
  - 96b8b0f93 noise settings/dimension `min_y` below -128 (`i8` -> `i16` in the generated shape, height providers, features, carvers; `dimension.min_y as i8` truncated custom dimension types).
  - b3711de07 ring searches (strongholds, data pack ring sets) use the generator's biome source and router; any dimension whose biomes hold strongholds gets the ring job.
  - 68c41b0e6 biome feature XZ domain check (`Biome.validateRegistry`, [-16, 31]); failing data pack biomes log vanilla's error and keep the vanilla biome (or plains).
  - Postponed (user, 2026-12-14): the rest of the data pack work below waits until the user brings it back.
  - Left: data pack level stems with new ids do not create worlds (vanilla makes a ServerLevel per stem; needs level keys other than `minecraft:<name>`, `dimensions/<ns>/<path>` storage and dimension type lookup by type id instead of the dimension id); loot condition constant-value warnings (`LootItemCondition.validateConstantConditions`, log only); structure height samplers outside the generator (`/place`, jigsaw block); asymmetric `max_distance_from_center`/`dimension_padding` are rejected; the WIT biome conversion knows vanilla biomes only.
  - To check on a live server: a data pack with a new structure/structure set, a `level-type=minecraft:flat` + `generator-settings` world, a dimension type with min_y -256, a data pack biome with a custom trunk/corner constraint/domain warp.
- 2026-12-14 runtime datapack worldgen, stages B-E (local, not pushed; cargo check, datapack tests pass: vanilla JSON compiles to the generated material rules, features, biomes and carvers; no clippy, no tester, not tried in game):
  - b8331f7ac B: material rules from noise_settings.surface_rule.
  - 4dabd75dc D: configured/placed features and block state providers (`datapack/feature.rs`, a runtime port of the codegen readers). `PLACED_FEATURES`/`CONFIGURED_FEATURES` look in data pack overrides first; data-pack-only features are `Feature::Dynamic`/`PlacedFeatureWrapper::Dynamic`; `/place feature` finds new ones.
  - 2be154405 C/E: biomes and carvers (`datapack/biome.rs`). Changed vanilla biomes keep their ids; new ones follow sorted by id (the client registry's order), Bedrock id of plains. `pumpkin_data::biome_registry` holds the installed list; `Biome::from_id/from_name/all` read it. `PlacedFeature::Dynamic(u16)` = index among data-pack-only placed features. Inline multi-noise lists build a tree like `Climate.RTree` (19 children); checkerboard sources; parameter list presets through the registry; data pack biome sources get their own feature order (`feature_order::register_biome_source`).
  - Still static: (done since, see the F-G entry above).
  - To check on a live server: a data pack changing a biome's features or spawns, a new biome in an inline multi_noise dimension (F3 name, /locate biome), a checkerboard dimension, a changed carver.
- 2026-12-14 runtime datapack worldgen, stage A (local, not pushed; cargo check, pumpkin-world lib tests 367+3 pass, noise parity tests pass; no clippy, no tester, not tried in game): f85ad1031 upscale modes (nearest_neighbor, interpolate_cosine/cubic, b_spline_cubic: PolymorphicUpscaler/NearestNeighborSampler port, range via UpscaleFunction.range; linear keeps its fast path), 0bde087f5 runtime compiler (`pumpkin_world::generation::datapack`: vanilla density_function/noise/noise_settings JSON bundled by pumpkin-data build.rs, compiled like the codegen; test: vanilla JSON == generated routers and settings; noise params carry 26.4 base_amplitude/normalize, NormalNoise follows vanilla create/createForLegacyNetherBiome; codegen `shift` = noise x4), 2277035cd wiring (datapack manager installs packs' worldgen before worlds load; generator prefers compiled settings; inline generator.settings compile; caves/floating_islands get their own routers; world sea level from the noise generator).
  - Still static / approximations: material rules (surface rules; 26.4 ore veins live there, so ore_veins_enabled follows aquifers like the codegen), default block (STONE), min_y must fit i8 (>= -128), domain_warp rejected, stronghold fallback router (OVERWORLD statics), structure height samplers outside the generator.
  - Next stages: B material rules from noise_settings.material_rule; then biomes (features, carvers, climate, client registry), configured/placed features (trunk_width), carvers, structures/structure sets/template pools/processor lists (corner_constraint), dimensions/world presets, constant-condition warnings, biome XZ-domain checks.
  - To check on a live server: a data pack overriding `minecraft:overworld` noise settings or a density function; a world with a `minecraft:caves` / `minecraft:floating_islands` dimension.

- 2026-12-13/14 "every vanilla difference" pass, pushed d16038c12..e8f37a0cd (e8f37a0cd: the vehicle copy joins the destination after its riding players arrive, then they are seated): 5934c934d cushion placement (CushionItem.useOn), f4e2a4234 portals canTeleport + teleportSpectators, e060872a8 loot filtered holders + copy_components entity/tool sources, 02b6db9d4 setBlockState stops when removal effects replaced the block, ba7a71abb advancements (durability new damage, catalyst direct entity, fishing entity predicate), affec7ed9 dragon <0.01 hits, 9f5174540 /place per-block shape updates in write order, 728dc6315 old-save biome upscale with generated neighbour noise biomes, 680342f7f clippy. Workspace clippy and tests pass; tester not run.
  Tester: run 1 failed once on the timing-based allay offhand test, runs 2 and 3 passed.
  Left: corner_constraint, trunk_width, constant-condition warnings and biome XZ-domain checks all need runtime datapack worldgen (noise routers compile from data since 2026-12-14; datapack biomes/features/structures are not loaded yet), unused by vanilla data. The pre-26.4 fire sound is moot (LOWEST_SUPPORTED_MC_VERSION is 26.4). Old-save upscale uses the biome source for neighbours (differs only when a neighbour was /fillbiome'd).

- 2026-12-13 d16038c12 (local; clippy for pumpkin-core and the related tests, not the full
  suite, not pushed): the last small differences from FORK_STATUS 2.3. Mobs holding a mace smash
  like vanilla `Mob.doHurtTarget` (mace_smash damage type, fall bonus with Density,
  `MaceItem.hurtEnemy`; no `postHurtEnemy`, so no durability loss or fall reset). Players count
  down `hurt_cooldown` in `Player::tick` (vanilla `ServerPlayer.tick`), other entities in the
  living tick. Lightning strikes everything in its box on every tick it lives (`thunderHit`: one
  more fire tick, 8 s of fire only when that lit it). `player_interacted_with_entity` gets an
  empty stack after wolf sit, leash transfer and unleash (`Player.interaction_without_item`).
  - To check on a live server: a mace-holding mob falling onto a player, standing in lightning
    (damage per tick limited by invulnerability), advancements on wolf sit/leash.

- 2026-12-13 (pushed efc44a08a: workspace clippy clean, workspace tests pass (core 1064),
  tester 2x pass after rebuilding addon-smoke; not tried in game): the four remaining vanilla
  differences from FORK_STATUS 2.3.
  - 42f66f2b2 combat: Lunge (`post_piercing_attack` enchantment effects, codegen + datapack loader),
    run after a player attack, a spear jab and every mob melee hit. Mob melee is a full
    `Mob.doHurtTarget` (weapon damage type, enchantment damage and knockback, post-attack effects
    such as Thorns, last hurt mob). `PlaySoundEffect` like vanilla (sound list by level, volume
    and pitch providers; Channeling thunder never played because of the `minecraft:` prefix).
    `ApplyEntityImpulse` uses vanilla's look quaternion. 26.4's three timers are split:
    `Entity.invulnerable_time` (saved, counted in the entity tick, part of `is_invulnerable`),
    `hurt_cooldown` (not saved) and `hurt_time` (`HurtTime`, read by `was_hurt_recently`).
  - 6dd24bd4c advancements: trigger conditions are tested on live entities, stacks and blocks
    through the loot engine (`entity_predicate_matches`, `block_state_matches`,
    `predicate::damage_matches`, `matches_location_context`): full `DamagePredicate`, location
    conditions with block state and tool, channeled/strike lightning lists, target_hit signal and
    projectile, ender eye distance, cured zombie villager, trade, enchanted item (button cost),
    brewed potion, recipe ingredients, crafter (only when it drops, players by box), enter/slide
    block state, bee nest state, fall_after_explosion cause entity, interact/pickup/shear entity
    and stack. Found: villagers never triggered `villager_trade`; the glow ink sign and the wolf
    shears fired fake triggers; the mace overkill special case. `From<AdvancementCondition>` is
    gone; the two tests that used it parse the JSON.
  - 23667f3fd structure references: a loaded chunk's start tag holds the count; the dat file only
    keeps counts for chunks that are not loaded and hands them over when the chunk loads.
  - 4ed674069 onPlace: blocks whose vanilla `onPlace` acts on every state change opt in
    (`on_place_on_state_change`); liquids schedule their tick on each state change. Explicit
    stand-ins removed (repeater tick/delay, torch toggles, sniffer egg, shelf power, sulfur).
  - cc7a8ba09 block effects: `Entity.move` and piston pushes record each movement; block effects
    walk each one axis by axis (vanilla step order, 16 steps per movement), then the rest to the
    current position.
  - To check on a live server: Lunge, mob Thorns, the advancements above (Bullseye, Sniper Duel,
    Arbalistic, Very Very Frightening, Surge Protector, Zombie Doctor, What a Deal, Overkill),
    repeaters/comparators/torches/shelves, frosted ice melt speed, exploration maps.

- 2026-12-13: plugin limits loosened (user asked; WIT v0.2 additions, old plugin builds still
  load). 0d343f5ce: `trusted_plugins = [...]` and `trust_all` in `[plugins]`. 96e0acd91:
  `process` interface (`sys.process`, in the trusted set): spawn programs, stdin/stdout/stderr
  pipes, `read-stdout-exact` for raw frames, kill on handle drop. ba7bae8bf: `workers` interface
  (`run`, `run-all`, `max-workers`) on a task pool of fresh plugin instances (like the generation
  pool), each call on Tokio's blocking pool; plugins handle `handle-worker-task`
  (SDK `Plugin::handle_worker_task`). b8e9175e2: `map-screen` resource (RGB frame to map colors
  with none/ordered/Floyd-Steinberg dithering on rayon, per-map changed-rectangle patches, full
  resend to players out of sync or whose queue overflowed) and `player.send-packet` now
  serializes `c-map-item-data`. Checked: workspace clippy, tests of the changed crates, tester 4 runs
  (2 failed in the allay bot test: offhand transfer, then "missing bot"; the last 2 passed, so
  flaky), pushed. Not tried with a real plugin yet (Cinema plugin repo uses them). Only the last of the four commits builds on its own (the WIT world
  wiring landed there).

- 2026-12-13: doubled sounds (horse death sound twice, cow mooing after death) closed: the user
  heard them only with their client mods, not on a vanilla client. The scratch census files in
  `.git/upstream-sync/` are no longer needed. Dead mobs turning their head (user report): AI,
  goals and look control stop at death like vanilla `LivingEntity.aiStep` (`isImmobile`); only
  `BodyRotationControl.clientTick` keeps running, as in vanilla `Mob.tickHeadTurn`, so the body
  turns to the head while the corpse falls. No change.

- 2026-12-13: follow-ups from the upstream sync, checked against 26.4. Pushed 48f16a217
  (workspace clippy clean, workspace tests 2190 pass, tester 2x pass; not tested in game). 6734de5ed: autosave writes live block entities into chunk data
  (`World::autosave_live_data`), and the stored copy is the full saved NBT (`Items`, `LootTable`,
  `LootTableSeed` were lost before), so structure chests keep their loot tables; the swamp hut
  witch and cat were already vanilla. bf44e34d6: breeding cooldown kept in `Age`, animals' 120-tick
  ambient sound interval (golems, happy ghast overrides), fox panic through `EscapeDangerGoal::when`.
  620d2307d: non-player entities (and their passenger stacks) move into the other world on portals
  and `/tp` like `Entity.teleportCrossDimension`; `canUsePortal` (dragon, wither, heart-bound
  creaking, fishing bobber). 7769d810d: polar bear panic tags and target goal order. 88ac46901:
  strider dismount location, no mounting with eyes in lava, spawn rule from `pos.above()`.
  a009f4d05: bell placement falls back to floor or ceiling from a side face. c69d494b4: ARGB float
  colors wrap per channel. 0e82e0966: `useShapeForLightOcclusion` blocks occlude light by face
  shape (16x16 masks from outline shapes, collision shapes for lectern and sculk shrieker);
  `hasDifferentLightProperties` and `getLightDampeningInto` follow vanilla. Already vanilla, no
  change: frostbite interval, bell resonance, cushion particles and fire, goat eat sound, strider
  ridden speed (client side).

- 2026-12-13: Lantern requests (WIT v0.2). `player-item-damage-event-data` and
  `player-item-break-event-data` carry `item` (copy of the stack before the damage) and
  `slot: option<string>` (the caller's slot, else the equipped stack equal to it;
  `Player::equipment_slot_holding`). `recipe-manager.find-cooking-result(borrow<item-stack>,
  cooking-type) -> option<cooking-result>` wraps `pumpkin_inventory::cooking::find_cooking_recipe`.
  Only cargo check so far. Shade's send-packet deadlock and bundle delimiter were already fixed
  in 4f80a1823.

- 2026-12-12: Shade plugin API requests (WIT v0.2). Typed `c-set-entity-data` clientbound
  packet (variant case appended after `unknown` to keep the ABI; `entity-data-entry` covers
  shared flags, custom name, display transform/interpolation/billboard/brightness/etc., block
  state, item as NBT, text display fields) serialized in `wasm-host-v0_2/src/entity_data_packet.rs`
  through `Metadata::write` and enqueued like other plugin packets. `context.register-packet-filter`
  / `clear-packet-filter`: per-handler packet id list on `WasmPlugin.packet_filters` (ArcSwap),
  checked in `WasmPluginEventHandler::wants` before the store is touched, for all six packet
  events. SDK `register_packet_event_handler`. Checked: cargo check only (not tested in game).

- 2026-12-08: game events the server emits in vanilla that were never emitted (diffed every
  `GameEvent` reference in server code). 42b6147f7: eat/drink (`Consumable.onConsume`,
  `Mob.ate` from the grass goal), entity_damage in `actuallyHurt`, entity_mount, lightning_strike.
  cc96b8b1f: witch drink, armadillo roll, sniffer digging, creaking actions, ender dragon
  entity_die, vehicle entity_damage, shulker container open/close. Player death already goes
  through `LivingEntity::on_death`; entity shearing already goes through `shearable.rs`.
  d459decaa: `World::break_block` now sends block_destroy (it never did: no
  warden heard block breaking), plus block_change for big dripleaf, cave vines, turtle egg,
  eyeblossom, dried ghast, sign; turtle egg block_destroy; spawner entity_place; firework explode.
  41070e865: item frame (drop/place/rotate, attacker as source), fox berries, trial
  spawner and evoker entity_place, potent sulfur block_activate, statue pose with player source.
  Already fine: projectile shoot/land, enderman place, shulker box viewers, copper golem shear.
  a5b1cab2f: sculk sensor stepOn (`force_schedule_vibration`), frost walker event source,
  dried ghast hatch uses removeBlock (no block_destroy). Brushable was already fine (only
  `onBrokenAfterFall`, in falling.rs). GameEvent diff finished.
- 2026-12-08: level events. All 71 vanilla ids are sent somewhere; per-site check found two gaps.
  63a916e8f: block break used 2014 (particles only) where vanilla sends 2001 (particles + sound):
  `World::break_block`, grass eating, door breaking, wither skull, carved pumpkin. 3a0692b91:
  water splash/lingering potions douse fire, candles, candle cakes and campfires
  (`ThrownSplashPotion.onHitBlock`), with sound and block_change.
- 2026-12-08 coverage audit (26.3 runtime registry dump + javap vs repo, loose name search).
  Present: all 1286 blocks, 1658 items, 161 entities, every serverbound play packet, all always-on
  commands (missing only dev/IDE-only ones and publish/unpublish), sounds, game events, level
  events, entity events, sendParticles ids except RESET_MOB_GROWTH (AgeableMob) and SNOWFLAKE
  (powder snow), goals/behaviors, special crafting recipes, worldgen types used by vanilla data.
  Missing, used by vanilla data: `enchantment_active_check` condition (soul_speed.json),
  `copy_properties` block state provider (block_transformer/axe.json), `number_dispatcher`
  int provider (compostable), `levels_squared` (efficiency.json), `turtle_egg_hatch_chance`
  environment attribute (timeline/day.json). Missing, only for datapacks/commands: 18 loot functions
  (set_lore, set_attributes, set_custom_data, set_item, set_contents, copy_name, set_fireworks, ...),
  entity_scores/float_value_check/int_value_check/environment_attribute_check conditions,
  enchantment components crossbow_charging_sounds, post_piercing_attack,
  smash_damage_per_fallen_block, equipment_drops; entity sub-predicates movement_affected_by,
  periodic_tick, entity_tags; voluntary_exile trigger; game rules max_command_forks,
  max_command_sequence_length, allow_entering_nether_using_portals, elytra_movement_check,
  player_movement_check; matching_biomes, limit_slots, checkerboard, dimension_origin, exponential.
- 2026-12-08: sounds the server plays in vanilla that were never played (diffed every
  `SoundEvents` reference in server code): beacon ambient/activate/deactivate/power select (with
  the whole beacon rework: beam scan to the sky, 80 game tick pulse, registry effect ids so Speed
  works and Haste/Jump Boost/Strength no longer kick, menu id + 1 encoding, `CONSTRUCT_BEACON`
  on activation only), bundle insert/insert fail/remove one, magma cube jump/squish and its own
  hurt/death sounds, slime attack, creaking attack, polar bear warning (with
  `PolarBearMeleeAttackGoal`: standing up, no swing), screaming goat hurt, ghastling hurt/death
  and happy ghast volume 4, open shulker hurt, player death. Finished later the same day
  (abf59fccb, 0b27a48a0, 9faac5e65): wolf armor (`Wolf.actuallyHurt` absorbs the whole hit
  through a new `Mob::mob_actually_hurt` hook, crack sound + scute particles on a
  `Crackiness.WOLF_ARMOR` level change, armor damage hurt sound via
  `CustomSound::hurt_sound_for`, equip and 1/8 repair while sitting in `mobInteract`),
  strider eat, fox teleport, cushion get up (and sit only after riding starts). Chorus fruit
  now sends level event 2017; `ConsumeEffect::TeleportRandomly` gained its missing
  `directional_particles` bool (network codec wrote only the diameter). Guardian flop is client
  side (`playLocalSound`). The rest are client side (animateTick, music, ambient loops).
  Cushion port done (b39541423): survival check every 100 ticks, lava/fire, break permissions,
  dropItem rules, lightning, `CushionItem.useOn` placement rules. Not ported:
  `recalculateContextForSpecialCollisionShapes` (`cushion_uses_collision_shape` blocks: the
  click is re-traced against the collision shape), the 20 tick invulnerability of the item a
  lightning strike drops, `entity_data` from the cushion item.

- 2026-12-08: level events vanilla sends that were never sent (diffed every `levelEvent` site):
  splash/lingering potion break sounds (1053/1054, at the potion's block position, instant by
  the base potion, no extra entity event 3), shulker teleport (sound from the old spot,
  `TELEPORT`, particles 2016), ghast warn/shoot (1015/1016), wet sponge evaporating (2009),
  turtle egg on sand (2012), brewing (1035), sniffer egg boost (3009), skeleton to stray (1048,
  with the whole freeze conversion that was missing: 140 ticks in powder snow, then 300, and
  skeletons no longer take freezing damage), portal travel sound (1032 to the player after nether
  portals and end portals into the End). Left: 2017 (chorus fruit directional particles, the
  consume effect has no `directional_particles` field yet), 1020 (unused in vanilla).
- 2026-12-08: scheduled tick delays are `i32` like vanilla (the tick wheel had 256 slots and a
  u8 delay): ticks beyond 256 steps wait in a per-chunk map and save their real delay; the pump
  chunk format is version 2 (version 1 still loads). Frogspawn (3600..12000), dried ghast (5000)
  and dripstone drips stop being cut to 255 ticks; sniffer eggs wait 4000-4300 / 8000-8300 ticks
  per stage instead of 100/200, with `BLOCK_PLACE` and the boost particles on each crack. The WIT
  `schedule-block-tick` still takes a u8.

- 2026-12-08: entity events vanilla sends that were never sent (found by diffing every
  `broadcastEntityEvent` / `ClientboundEntityEventPacket` site): wolves get wet in water or
  rain and shake on the ground (`Wolf.tick` / `aiStep` / `die`, events 8 and 56, shake sound,
  `ENTITY_ACTION`), the witch hat sparkles (event 15, 7.5E-4 per tick), an item use that
  completes tells the player's client (`completeUsingItem`, event 9), a hand swap reaches
  trackers as event 55 and stops the item in use. Left: event 5 is unused in vanilla.

- 2026-12-08: game rule changes reach clients like `MinecraftServer.onGameRuleChanged`:
  `reduced_debug_info` sends entity event 22/23 to every player, `limited_crafting` and
  `immediate_respawn` send their game events, also from `/gamerule` (which skipped the world
  hook, so `advance_time` did not resync time either). The login packet carries the three rules
  (they were hardcoded off, so `immediate_respawn` never worked). `locator_bar` still has no
  waypoint manager to update.

- 2026-12-08: six advancement triggers that were defined but never fired now fire like 26.3:
  `enter_block` (`Entity.onInsideBlock` for players), `slide_down_block` (honey block, once a
  second), `levitation` (every tick from where the effect started, `ServerPlayer.onEffectAdded`
  / `onEffectsRemoved`), `fall_after_explosion` (`trackStartFallingPosition` against
  `onExplosionHit`), `nether_travel` (overworld entry point kept on the way into the nether)
  and `bee_nest_destroyed` (`BeehiveBlock.playerDestroy`, bees left inside). `fall_from_height`
  now measures from `startingToFallPosition` and fires from `resetFallDistance`, which is one
  function again (`entity::reset_fall_distance`: landing, water, climbing, slow falling,
  levitation, fall resetting blocks, moving up, mace smash). `entered_nether_pos` and
  `last_explosion_impact_pos` are saved. The honey block's `entityInside` was missing: entities
  sliding down a side slow to 0.05, lose their fall distance, play the slide sound and entity
  event 53; landing on it plays the slide sound, event 54 and the fall sound.

- 2026-12-08: the `any_block_use` advancement trigger fires (it was never fired): after a
  block use or item use on a block that consumed the action, with the block read again at the
  position and the live hand stack as the tool (`handleUseItemOn` ->
  `AnyBlockInteractionTrigger`). No vanilla advancement uses it; datapacks can.

- 2026-12-08: Villager and wandering trader trades are data driven like 26.3. The vanilla
  `trade_set` / `villager_trade` / trade tag JSON is embedded (codegen) and datapacks override
  or extend it. Offers come from `VillagerTrade.getOffer` (`entity/passive/merchant_trades.rs`):
  merchant predicate, `given_item_modifier` through the loot engine (`LootSession`), additional
  trade cost (doubled for `double_trade_price_enchantments`), wants components, defaults
  (max_uses 4, xp 1, discount 0). New loot functions `set_random_dyes` / `set_random_potion`,
  the `add` number provider, and the entity predicate `predicates` (`villager/variant`).

- 2026-12-07: `exploration_map` follows 26.3: it maps the stack it is given (vanilla chest
  tables drop the dedicated `*_map` items, which stayed blank before) and with
  `skip_existing_chunks` first claims the structure the chest is in. The 16 treasure map items
  share the filled map's item behaviour (`MapItem` in vanilla).

- 2026-12-07: `copy_components` is a loot function again (the parser dropped it, so 71 block
  tables lost it and the block entity's components were added after the drop event instead):
  it runs in table order from the `block_entity` context with `include`/`exclude`, so
  `BlockDropItemEvent` sees the finished stacks. Loot tables regenerated.

- 2026-12-07: an explosion breaking a creaking heart kills its creaking with the explosion's own
  damage source (type, direct source, causing entity), as `removeProtector(getDamageSource())`.

- 2026-12-07: structure start references (`StructureStart.references`, max 1): exploration map
  loot (`skip_existing_chunks`, default true) and cartographer map trades pass over a structure
  another map already points at, like `findNearestMapStructure(.., true)`.

- 2026-12-07: the raid bar counts an unloaded raider at the health it had when last seen and
  takes that off the total when it is dropped (vanilla keeps the `Raider` object).

- 2026-12-07: functions are parsed when they load (`validate_functions`, after plugins register
  commands and on `/reload`): a function whose command does not parse for a game master source
  is dropped with `Failed to load function`, like `CommandFunction.fromLines`. `/function`,
  tick/load tags and `/schedule` run with vanilla's capped sources (`withMaximumPermission`
  GAMEMASTER, `getGameLoopSender`): permission nodes defaulting above op 2 are refused there.

- 2026-12-07: `exploration_map` loot function (`world/exploration_map.rs`): the
  nearest structure of `destination` (tag or id) within `search_radius`, a filled map with
  `zoom`, biome preview and the `decoration` marker, so treasure/explorer maps drop from chests
  again.

- 2026-12-07: `StyleArgument` reads SNBT (`{bold:true,color:red}`; JSON objects are
  SNBT too); NBT bytes read as booleans in `TextComponent::from_nbt` / `Style::from_nbt`.

- 2026-12-07: rails that cannot stay use `dropResources` + `removeBlock` (no break
  particles or destroy event, water if waterlogged). A creaking killed with its heart runs
  `blameSourceForDamage` + `die(source)` (player attack or explosion: kill credit, stats, death
  event) and twitches through `Creaking.tickDeath` for 45 ticks before crumbling (the generic
  death animation removed it after 20).

- 2026-12-07: POI scans (`find`, `findAllWithType`) inside a section follow vanilla's
  `byType` `HashSet<PoiRecord>`: `BlockPos.hashCode` bucket for the set's size, then insertion
  order (an unsaved `PoiEntry::seq`), instead of the packed position.

- 2026-12-07: `GlobalPos` keys by level (`World::level_key`, the `Server::world_key`
  string, interned) instead of the dimension type, so brain memories (home, job site, meeting
  point, doors, liked noteblock, sniffer explored positions) tell plugin worlds of the same
  dimension apart and `world_for_level` finds the right world. NBT keeps vanilla's
  `dimension` field holding the level key.

- 2026-12-07: container menus opened from a container block entity close when that
  block entity is no longer the one at the position (`Container.stillValidBlockEntity`, identity
  instead of the block id). Scheduled ticks of loaded non-ticking chunks were already skipped
  (`get_tick_data` only reads ticking chunks, since the 2026-12-06 chunk ticking port).

Factory mode (user, 2026-12-07): items below marked were committed locally with only
`cargo check`; clippy, tests and the tester run later in one pass, then `dev` is pushed.

- 2026-12-07: 26.3 `LivingEntity.SwingState`: a swing starts only when none runs or
  the current one is past half its duration (Haste/Conduit shorten, Mining Fatigue lengthens it),
  and only a started swing is sent; the swing packet carries the item's `attack_animation` /
  `interact_animation`; use-item swings reset the attack charge only when they start
  (`swingAndResetAttackStrength`); BreakDoor swings only while not swinging. Fixed
  `SwingAnimationType` ids (vanilla NONE=0, WHACK=1, STAB=2; ours sent whack as none, stab as
  whack).

- 2026-12-07: every entity keeps vanilla's `Entity.fallDistance` (items, boats, minecarts, XP orbs,
  TNT, bobbers; saved as `fall_distance`). Landing runs `Block.fallOn` and `HIT_GROUND` for them
  (sculk sensors hear items land), `Entity.causeFallDamage` passes the fall to all passengers
  (riders of a falling minecart take it), boats only build and drop it (`AbstractBoat`), a TNT
  minecart falling 3+ explodes with `(fall/10)^2`. Also: sneaking onto slime takes full fall damage
  (`isSuppressingBounce` -> `super.fallOn`), the turtle egg spares every `Zombie` subclass. Bot:
  pig in a minecart dropped 10 -> 7 damage, boat rider 0, TNT minecart from 5 explodes.

- 2026-12-06: ender dragon fights through vanilla's 11 phases (ids sent to clients, holding pattern
  paths over the 24 nodes, landing/sitting/takeoff, strafe fireballs, dying flight to the podium),
  parts with their own sizes (head and neck take hits in full, others a quarter plus up to 1; only
  players and `always_hurts_ender_dragons` hurt it; sitting phases burn arrows), wing knockback and
  head bites, crystal healing every 10 ticks; summoned dragons hover without a fight. Bot check: head
  10 -> 190, wing 10 -> 186.5, non-player hit ignored. Not ported: vanilla's `damage < 0.01` refusal
  after the quarter (only reachable with near-zero damage).

- 2026-12-05: mfr worldgen batch A (see "mfr worldgen port"): 36 small generation fixes checked against
  26.3 bytecode (strongholds, jigsaw, fortress, ocean ruins, buried treasure, mansion start, jungle
  temple wiring, mineshafts, block age, ruined portals, palettes, shipwreck seeds, coral claw, fungi,
  iceberg, mushrooms, ores, magma, beehive bees, spring ticks, `BlockState::liquid()`, aquifer in f64,
  /locate with the level's biome source, spawn dimension in level.dat, 3D noise thresholds).
  `cargo run -p pumpkin-codegen` crashes on Windows at a template name with backslashes
  (`ABANDONED_CAMP\\CAMP\\...`); files written before the crash are usable.

- 2026-12-03: loot tables run the component-setting functions they used to drop (structure chests
  gave bare books and tools and skipped those draws): `enchant_randomly`, `enchant_with_levels`
  (`EnchantmentHelper.selectEnchantment`, `Mth.nextInt` without a draw for one-level
  enchantments), `set_enchantments`, `set_damage`, `set_potion`, `set_ominous_bottle_amplifier`,
  `set_instrument`, `set_name`, `set_components`, `copy_state`, `filtered`, `discard`. They keep
  their JSON (`LootFunctionKind::Json`, regenerated `loot_table.rs`); enchanted books keep
  `stored_enchantments`; item predicates treat a plain component id as `AnyValue`.

- 2026-12-03: rails follow vanilla `RailState` (was a flanking-rail heuristic):
  `getStateForPlacement` gives a flat shape from the player's facing, `onPlace` runs
  `RailState.place` (removeSoftConnections, canConnectTo, signal-dependent junction priority,
  slopes, connectTo on each neighbour) only when the block was not already that rail; a plain
  rail junction re-picks its shape only when a neighbouring signal source changes; the detector
  rail's `updatePowerToConnected` notifies its RailState connections. Powered/activator power
  propagation already matched. Test for curves, straight rails and slopes.
- 2026-12-03 (11360b035): creaking heart block entity tick from bytecode (spawn near players,
  UUID binding with 30 tick grace, comparator by distance, hurt emitter sounds/trails, resin
  spreading, uprooting only without logs and creaking, despawn rules, kill on break/explosion,
  20-24 xp for natural hearts). Block follows `CreakingHeartBlock` (scheduled updateState, no
  extra sounds). Tests for uprooting/grace and the BFS.
- 2026-12-03: vanilla 1.20.3+ function execution. `return <value>|fail|run` end the function
  (frames with discard; `return run` runs the rest in return mode, only the first source),
  `function` feedback (`commands.function.scheduled.*`, `commands.function.result`), callbacks
  like `FunctionCommand` (single/accumulated, return mode returns the first value, returnless
  functions report nothing), macros (`$` lines, `StringTemplate`, `MacroFunction.stringify`,
  `function <id> <compound>` and `with block|entity|storage`), `fromLines` load errors,
  `execute store result|success score|bossbar value/max|block/entity/storage <type> <scale>`,
  `execute if|unless function` (isolated frame, no return = fail). Integration test through the
  real dispatcher.

- 2026-12-03 (d1d005c01): `scoreboard.dat` saved/loaded in vanilla `ScoreboardSaveData.Packed`
  format (was an empty stub, all scoreboard data lost on restart). One scoreboard shared by all
  worlds (was one per dimension), changes broadcast to every world's players. Round-trip test.
  Team color white is written as no color (Pumpkin keeps "no color" as white).
- 2026-12-03 (5310e5297): `/scoreboard objectives list|modify|setdisplay` and `players list|display`
  ported from `ScoreboardCommand` (vanilla slot names, already set/empty errors, number formats,
  return values). All scoreboard feedback now uses `getFormattedDisplayName`. Styles are read as
  JSON (vanilla `StyleArgument` also takes SNBT).
- 2026-12-03 (6c5e13171): doors opened/closed by players, `DoorInteractGoal` and `InteractWithDoor`
  emit BLOCK_OPEN/BLOCK_CLOSE with the entity as source after the block change and sound. Skeleton
  bow interval (`with_difficulty_intervals`) picked with the difficulty at creation and again only
  when an equipment slot changes (vanilla `reassessWeaponGoal`); test for both.
- 2026-12-03: physics leftovers, checked against the 26.3 bytecode: non-player living entities
  glide (`travelFallFlying` with `updateFallFlyingMovement` and wall damage, `updateFallFlying`:
  `canGlide`, a random glider slot worn every 20 ticks, `ELYTRA_GLIDE` every 10, `fallFlyTicks`
  after the tick); players keep their client-driven path. Falling blocks save `fall_distance` and
  lose it like any entity (water, lava halves it, `makeStuckInBlock`, the fall damage resetting
  ray in `move`) through `entity::fall_distance`/`set_fall_distance`. `slow_movement`
  (`makeStuckInBlock`) read the living entity and player from the base `Entity`, which never has
  them: cobwebs, powder snow and sweet berry bushes never reset fall distance, never ended a
  player's impulse or spared flying players, and cobwebs ignored Weaving; it now takes the caller.
  Checks: core clippy clean, 986 core lib tests, pumpkin-tester once.
- 2026-12-03: audit backlog "Player" and "World" leftovers, each checked against the 26.3
  bytecode: spear stabs follow `Player.stabAttack` (`cannotAttack`: experience orbs, an
  interaction without `response` records the attack and is skipped; the knockback flag deflects
  fireballs/wind charges first; `causeExtraKnockback` 0.4 then `getKnockback` =
  Knockback-modified `attack_knockback` / 2 for every target, each with the hit-player velocity
  sync; `attackVisualEffects` as a knockback attack; `itemAttackInteraction` (weapon stat,
  enchantment post-attack effects only when hurt, durability in the used hand);
  `damageStatsAndHearts`); mob stabs follow `LivingEntity.stabAttack` (enchanted damage from the
  helper, extra knockback halved like vanilla, was double, post-attack effects through the
  helper); spear and kinetic targets use `PiercingWeapon.canHitEntity` (any entity hittable by
  projectiles and interaction entities, not only living ones). Player attacks now run the
  enchantment post-attack effects only when the target was hurt. `checkSpawnObstruction`
  overrides: ocelot (above sea level on grass or leaves), ravager (liquids only), strider,
  guardian/elder guardian, nautilus (`isUnobstructed` only); `getWalkTargetValue`: happy ghast,
  nautilus/zombie nautilus, creaking, pillager, warden (0 or vanilla values instead of the
  animal/monster light rule), giant. The first raid id is 2 (`Raids` starts `nextId` at 1 and
  pre-increments).
- 2026-12-03: audit backlog "Physics", each checked against the 26.3 bytecode: concrete powder
  `onLand` ignores the block below (the powder is already placed); `checkFallDamage` adds the
  landing tick's drop first (not in water), then `fallOn` and `HIT_GROUND`; Mending follows
  `repairPlayerItems` (one entry per `repair_with_xp` enchantment in a matching slot, slots in
  `EquipmentSlot.VALUES` order, `amount - repaired * amount / toRepair`, recursion); stuck XP orbs
  keep collision; one `restituteMovementAfterCollisions` for both move paths (block
  `bounce_restitution`, x0.8 for non-living, `SUPPRESSES_BOUNCE` tag replaces the honey
  override, effective gravity and air drag, `bounceOn` hook, `BOUNCE` event; shelf mushroom sound
  at the block); fluid current minimum push tests the push length; `stepOn` once at
  `getOnPosLegacy` for every entity; items merge only with the same owner; the thrown-item trigger
  resolves player throwers; falling blocks hurt by their accumulated `fallDistance` through
  `fallOn` (dripstone tip +2.5, powder snow none, fall reduction); suspicious sand/gravel break
  with 2001 and `BLOCK_DESTROY`; resting items apply block effects every tick; striders swim in
  water.
- 2026-12-02: audit backlog "Brain", each checked against the 26.3 bytecode: `InsideBrownianWalk`
  takes a candidate whose own top face is full (`loadedAndEntityCanStandOn(pos)`, was the block
  below) and checks `noCollision(mob)` with entities and the border; `SetWalkTargetAwayFrom.pos`
  flees from `Vec3.atBottomCenterOf`; `LookAndFollowTradingPlayerSink` stops on `wasHurtRecently`
  (hurt animation, was the 20-tick invulnerability); `SetClosestHomeAsWalkTarget` and
  `NearestBedSensor` batch POIs in scan order (`findAllWithType`: chunks x fastest then z, sections
  bottom up) and `LocateHidingPlace` takes the first home in scan order (`find`), not the closest;
  `PoiCompetitorScan`/`YieldJobSite` have no alive filter; `EntityTracker.isVisibleBy` and
  `AnimalMakeLove` use the health-aware `LivingEntity.isAlive`; the bell's `BLOCK_CHANGE` has the
  ringer as source; `PlayTagWithOtherKids` flees to the containing block. Checks: core clippy clean,
  986 core + 318 world lib tests (panda flake once, passes alone 2/2), pumpkin-tester once.

- 2026-12-02: audit backlog "Goals", each checked against the 26.3 bytecode:
  `RangedBowAttackGoal`: arrow base damage from `BowItem.getPowerForTime(ticksUsingItem)` (1.0 at
  20 ticks, was the 1.6 arrow speed), bow in either hand (`getWeaponHoldingHand`), the draw counter
  is the living entity's use ticks (counts without line of sight too), strafing turns the mob (and a
  mob it controls) at once with `Mob.lookAt`, look control only when not strafing,
  `EntityShootBowEvent` force = power. `EatBlockGoal` no longer every tick (20 goal ticks, eats at
  2). `bred_animals` matches parent, partner and child as live entities from the player's
  position, parent/partner in either order, a child condition fails without a child (was: any of
  the three by type). `RandomStrollGoal` stops only for a controlling passenger.
  `OwnerHurtByTargetGoal` ignores damage tagged `no_wolf_retaliation` within 100 ticks
  (`getLastDamageSource(int)`; the 40-tick read no longer clears the stored source, like vanilla).
  `BreakDoorGoal` 2001 reads the state after removal (air). `DefendVillageTargetGoal` keeps
  `potentialTarget` after stop. `TemptGoal.start` records only the position. `FollowOwnerGoal`
  follows a dead owner (no alive check). Checks: core clippy clean, 986 core lib tests,
  pumpkin-tester once.

- 2026-12-02: audit backlog "Blocks", each checked against the 26.3 bytecode:
  fluids rewritten after `FlowingFluid` (`tick`/`spread`/`spreadToSides`/`getNewLiquid`/
  `getSpread`/depth-first `getSlopeDistance` with `SpreadContext`/`spreadTo`): fluids enter only
  `LiquidBlockContainer`s or `#washed_away_by_fluids`; waterloggable blocks take only source
  water (an infinite source forming beside a slab waterlogs it; flowing water never enters
  stairs), kelp/seagrass/double slabs/barriers nothing; water drops the block's loot without break
  particles (`dropResources`), lava only fizzes; infinite sources use the legacy `isSolid` (glass
  floors work); a source with its own fluid below also spreads sideways; three sources around
  spread sideways while falling; `canBeReplacedWith` per fluid (no overwriting of lower flowing
  levels); lava `getSpreadDelay` (x4 three times in four on a level rise); lava falling into
  water makes stone only in a liquid block (waterlogged: fizz); `BlockFromToEvent` now carries the
  source position and the right fluid block. Bamboo new segment age (was inverted). Fire tick:
  `canSpreadFireAround` gates the whole tick (corner distance, like `ChunkMap`), no return after
  the survive check, out-of-fuel always returns, burn-out and spread use the age from before the
  increase, age change with flags 260, `checkBurnOut` rain at the one position, `getStateWithAge`
  (soul fire on soul bases, also on shape updates), ignite odds for `canBurn`, waterlogged
  neighbours only skipped, spread sets with flags 3. Ice melt: neighbour update at the position and
  `BLOCK_DESTROY`; breaking ice melts over `#ice_melts_when_destroyed_above` or a liquid. Snow
  melt: `dropResources` + remove + `BLOCK_DESTROY` (no break effects). Sweet berry bush:
  `BLOCK_CHANGE` on growth and on picking. Scratch bot: flat spread 8..1, diagonal, slab
  waterlogged between sources, stairs stay dry, glass floor source, torch washed away, lava over
  water -> stone, waterfall top spreads sideways. Checks: core clippy clean, 985 core lib tests,
  pumpkin-tester twice.

- 2026-12-02: `FORK_STATUS.md` (Korean overview of done and open work for the user); the audit backlog above now marks what 3001afd05, 735976709 and da16b3920 closed.

- 2026-12-02: other-fork backlog "Small, confirmed", each checked against the 26.3 bytecode:
  scheduled ticks resume when a chunk loads and `LevelTicks` runs at most 65536 per tick (overdue
  first, the rest requeued); `/effect` targets any entity, `MobEffectInstance.update` hidden-effect
  chain (weaker long effects come back, saved as `hidden_effect`), absorption/attribute updates per
  vanilla; rcon output as one string in 4096-char chunks; use_item_on rejects a cursor outside
  ±1.0000001; eyeblossom TrailParticleOption and creaking BlockCrumble particles; painting variant
  id +1; attributes sent when a player starts tracking a living entity; wolf tame health 40/8 and
  powder-snow malus; creaking malus; baby piglin speed modifier; portal cooldown paused while
  changing dimension (`is_changing_dimension` until the teleport is confirmed); `/give` cap of
  100 stacks; `giveExperiencePoints`/`giveExperienceLevels` loops with the level-up sound (was
  missing) and 9*level-158 wrapping; container `stillValid` (block still there, any anvil for an
  anvil, range + 4) checked every tick and on clicks; keep-alive like
  `ServerCommonPacketListenerImpl` (one pending challenge, timeout when the next is due, a wrong
  id kicks); desert pyramid/jungle temple rejected below sea level (`getLowestY` corners); end
  spikes and geode noise seeded from the world seed (dragon fight too); world border rewritten after
  `WorldBorder`: tick-based `MovingBorderExtent`, bounds from the previous tick's size clamped to
  29999984, per-dimension `data/minecraft/world_border.dat` (overworld falls back to the level.dat
  fields), lerp time sent in ticks (x50 ms for clients before 1.21.9), `/worldborder` uses the
  current size. Checks: workspace clippy clean, `cargo test --workspace` green, pumpkin-tester
  twice (210 GameTests + bots).
  Still differs (2026-12-07: the first two are fixed, see Done): the 1.21.9
  ms/ticks boundary for the border packets is from memory, not checked against a 1.21.8 jar.

- 2026-11-29: vanilla bow/crossbow shooting: shooter motion on bow arrows, sound range/stat,
  off-hand bow main-hand arrow priority, crossbow up-vector multishot + per-bolt shot pitch +
  CROSSBOW_HIT (SoundEvent NBT). Unit test for the shot vector. Next: trident, spear, fishing rod.

- 2026-11-29: vanilla `checkMovementStatistics`/`checkRidingStatistics` (fall no longer double
  counted, airborne >25cm = fly, exhaustion per stat), Mining Fatigue pow(0.3, amp+1), damage stat
  caps. Food (`FoodData.tick/eat`, `FoodProperties.onConsume`) audited: already matches. Scratch:
  walk 20 / sprint 30 / exhaustion 0.03 / fly 30, fatigue IV stone 0.0081. Note: panda
  `a_panda_with_an_item_sits_and_eats_through_the_real_tick` failed once in the full run (passes
  alone 3/3) -> flaky.

- 2026-11-29: vanilla `LivingEntity.hurtServer`/`actuallyHurt`: sleeping player wakes on hit,
  NaN damage, player credit on every accepted hit (+ tame wolf owner), effects `onMobHurt` now
  called (Infested was dead code), totem no longer skips triggers, thorns secondary sound,
  `ENTITY_HURT_PLAYER` fires (dealt/taken split). Scratch: 200 infested hits -> 36 silverfish,
  absorption-only hit credits the player. Not ported: hurtTime/hurtDuration fields.

- 2026-11-29: vanilla `Player.attack` (method-level bytecode audit, first system): crit no longer
  multiplies the enchantment bonus, sweep per `isSweepAttack`/`doSweepAttack`, extra knockback
  ends the sprint and pushes non-living targets, attack sounds at the attacker, magic crit
  animation, `DAMAGE_DEALT` only from melee + damage indicator particles. Scratch bot: Sharpness V
  crit 13.5, sweep neighbour 4, sprint hit no sweep, zero-charge 1.53. Not ported:
  `postPiercingAttack` (the fork has no `post_piercing_attack` enchantment effects yet).
  Audit order next: LivingEntity.hurtServer/actuallyHurt, food, item use, block breaking, movement.

- 2026-11-29: vanilla `/version` (was a `/pumpkin` alias; level 2, 26.3 `version.json` values,
  build time as a UTC JVM prints it). Audit against the 26.3 jar by class name found nothing else
  missing: all 161 entity types have their own class, every vanilla goal/behaviour/sensor has a
  port (often under the Yarn name, e.g. `DestroyEggGoal`, `EscapeDangerGoal::mount`), commands
  match except dev/integrated-only ones (jfr, publish, chase, debug*, spawn_armor_trims,
  warden_spawn_tracker, serverpack). Remaining vanilla work is behaviour detail inside classes.

- 2026-11-29: Paper API gap batch 6 (4a17895ef): player send-op-level, get/set-affects-spawning
  (left out of natural spawn chunks, mob caps, spawners, despawn distance; trial spawners still
  see the player), get/set-flying-fall-damage (TriState as option<bool>); living
  get/set-maximum-no-damage-ticks (cooldown cut at half, like CraftBukkit), arrow/bee stinger
  cooldowns, set/is-collidable (no pushing either way; a player's client still predicts its own
  pushes); entity lock-freeze-ticks (`Paper.FreezeLock`); world get/set-ticks-per-spawns (creature
  value replaces the 400-tick persistent schedule). Vanilla fix: mob spawners now use
  `hasNearbyAlivePlayer` (no spectators/dead, exclusive range, negative = any). Checked: clippy
  workspace, SDK wasm, workspace tests, tester twice, scratch bot (all of the above). Already
  present (no work): clear weather duration, chunk/entity counts, strike-lightning effect,
  set-persistent (`saves-to-disk`), spectator target (`set-camera`).
  Next candidates: player boost-elytra, entity pick item stack, collidable exemptions, trial
  spawner affects-spawning, world unload/regenerate chunk.

- 2026-11-29: Paper API gap batch 5 (1ce2960a2): world get-block-state-sound-group (vanilla
  `SoundType`, custom block pack sounds), entity is-in-rain/bubble-column variants and
  is-allied-to, spawn reason saved (`Paper.SpawnReason` Bukkit name + `Pumpkin.SpawnReason`
  exact), living start-using-item/clear-active-item/can-breathe-underwater, mob set-aware/is-aware
  (Paper: AI step skipped, physics kept, `Bukkit.Aware`; Paper's FloatGoal-only tick for
  unaware mobs is not ported), player get-fly/walk-speed, get/set-death-screen-score
  (`DATA_SCORE_ID`). Checked: clippy workspace, SDK wasm, workspace tests, tester twice,
  scratch bot (unaware zombie falls without targeting, NBT round trip, bubble column, score).
  Next candidates (javap name diff in an older scratchpad `paperapi/javap.txt`): player
  spectator target, flying fall damage, affects-spawning, boost-elytra, send op level; living
  collidable/exemptions, arrow cooldowns, max no-damage ticks; entity persistent, pick item
  stack, lock freeze ticks; world ticks-per-spawn, clear weather duration, chunk/entity counts,
  strike-lightning-effect, refresh/unload/regenerate chunk. Bukkit sync/async scheduler split
  stays out (one WASM thread model).

- 2026-11-29: Paper API gap batch 4: player get/set-view-distance (own server-side distance,
  `CSetChunkCacheRadius` + chunk reload; MSMP view_distance/set now resends to all players),
  world mob-category + get/set-spawn-limit (global and local mob caps). Checked: clippy, SDK wasm,
  workspace tests, tester twice. Not checked in-game. Left: Bukkit sync/async scheduler split,
  block sound group, saving the spawn reason.

- 2026-11-29: vanilla TODO fixes (18ad943c8, checked against the 26.3 bytecode): kelp/seagrass/
  bubble columns are water sources for flowing (`getFluidState`), straw beds follow
  `gameplay/straw_bed_rule` (new `Dimension.straw_bed_rule` + `BedRule.destroy_on_leave` in
  codegen and the datapack override; break on use in the Nether/End, break on leave only with
  `destroy_on_leave`), `isStackable` excludes damaged items, sculk growth/vein waterlog on any
  fluid (`onDischarged`), mangrove roots waterlog in flowing water, structure templates keep default
  property values. Removed the stale dripstone TODO (random tick was already ported).
- 2026-11-29: Paper API gap batch 3 (155b5da57): set-default-gamemode (one value shared by
  `/defaultgamemode`, MSMP and plugins), player get-block-break-speed, entity get-spawn-reason
  (vanilla reason of the last `finalize_spawn`, not saved) and get-origin (saved as Paper's
  `Paper.Origin`/`Paper.OriginWorld`). Cookies were already there. Checked: clippy, SDK wasm,
  workspace tests, tester twice, scratch bot (kelp spreads water like a source, default game mode,
  spawn reason/origin, straw bed rules).
- Codegen note 2026-11-29: running `pumpkin-codegen` rewrites many generated files that no longer
  match the committed ones (WIT packet lists, `generated_packets.rs` referencing a missing
  `SMapInfoRequest`, block/item/structure_template order). Only the intended file was kept; a full
  regenerate needs that drift sorted out first.

- 2026-11-29: Paper API gap batch 1 (c3989d5b6, WIT v0.2 only; the Rust SDK is generated from
  v0.2). Player: give-exp/apply-mending/send-experience-change, previous game mode,
  update-inventory, attack cooldown progress/reset, idle duration, enchantment seed,
  sleep(pos, force)/wake-up (`BedBlock::plugin_sleep`: vanilla checks without messages unless
  forced, bed enter event, respawn point like `startSleepInBed`), sleep ticks, fishing hook id,
  current input, warden warning level/cooldown/time, multi block change, sign change (oak sign
  block entity update like Paper, Java only), fake potion effects, win/demo/elder guardian screens,
  sent chunks; free function `get-players-seeing-chunk`. World: is-day-time
  (`isBrightOutside`), auto save, locate structure/biome/poi (`/locate` code moved into
  `locate::locate_structure`/`locate_biome`, `StructuresLocateEvent` still fires), tick/random
  tick/fluid tick now, replaceable, collision shape, can-block-survive. Entity: pose, body yaw, no
  physics, under water, powdered snow, leash holder. Living: jumping, hurt animation. Mob: left
  handed, aggressive, in daylight, possible experience reward. ItemStack: max use duration, rarity,
  repairable by, tooltip display (hidden components cover Paper `ItemFlag`). Server: current tick,
  tick times, idle timeout, is-stopping, shutdown. Checked: clippy workspace clean, SDK wasm32-wasip2
  check, `cargo test --workspace` green, pumpkin-tester twice, scratch bot test (sleep, survive,
  tick, warden clamp, locate).
- 2026-11-29: Paper API gap batch 2 (dcf9ac268): server set-max-players/set-motd (runtime values
  shared with MSMP now used by logins, status, /list, Query, login packet), scheduler
  is-task-queued/get-pending-tasks/cancel-all-tasks, player health scaling (own client gets scaled
  health + max health attribute, Paper `injectScaledMaxHealth`), get-tracking-players, world raids
  (get-raids, get-raid-at, set-raid-bad-omen-level, stop-raid). Checked: clippy, SDK wasm, workspace
  tests, tester twice, scratch bot (status MOTD/max, scaled CSetHealth 19→38, tracking).
  Still open: Bukkit sync/async task distinction (WASM has one thread model), per-world spawn
  limits, default game mode setter, per-player view distance, block sound group/destroy speed,
  entity spawn reason/origin.
- Build note 2026-11-29: `target/debug/deps` is unreadable on this machine ("File exists") and a
  stray `ㄴ` had been typed into `~/.cargo/registry/src/.../quote-1.0.47/src/ext.rs` (restored from
  the .crate). Builds now use `CARGO_TARGET_DIR=target/claude`.

- 2026-11-28: datapack advancements (a6e2a55fb). The loader turns each into a
  `DatapackAdvancement` (vanilla validation messages; overrides of vanilla ids replace them);
  `advancement_data::set_datapack_advancements` rebuilds the tree like vanilla
  `AdvancementTree.addAll` (orphans dropped with "Couldn't load advancements") and lays out
  roots holding datapack nodes again with a runtime `TreeNodePosition` port. Criteria
  conditions come from the datapack map first. Rewards in vanilla order: experience, loot
  (inventory or a pickable drop + pickup sound), recipes, function (run as the player,
  silent). `/reload` refreshes every player's tree. `minecraft:tick` now fires every tick
  like `ServerPlayer.tick` (f1837eef8; it was every 20). Verified with a scratch bot test
  (tick root, inventory_changed child, xp/loot/function rewards, orphan, override, layout).
  Differences: the reward function runs with console permission, not level 2; child order
  follows insertion instead of vanilla's `ReferenceOpenHashSet` order; the codegen layout
  port omits `shift_outer_right += mod` (the generated positions still match vanilla).

- 2026-11-28: recipe book follow-ups. Dye/imbue recipes get their vanilla 26.3 displays
  (shapeless target + `only_with_component(dye)` with a `dyed` result demo; 3x3 with
  `with_any_potion`), codegen now keeps their `group`/`category`; vanilla and dynamic
  stonecutter, smithing transform and trim recipes send stonecutter/smithing displays (trim
  result `smithing_trim` demo, pattern as registry holder). One list (`recipe_book_displays`)
  drives the packet, the index and place recipe (which now also places dye and imbue). Clients
  before 26.3 get plain slot displays (21b84f9fc). Plugin advancements take `recipes` rewards
  (WIT v0.2 `advancement-definition.recipes`, breaking record change; e4a741714). The recipe
  discover functions are in WIT v0.1 too (2a97ec908); the Rust SDK is generated from v0.2, so
  it has them as `Player` methods already (SDK builds for wasm32-wasip2). Checked: clippy
  workspace clean, `cargo test --workspace` green, pumpkin-tester twice (210 GameTests + bots).
- 2026-11-28: vanilla recipe book (d8f170e34). ServerRecipeBook per player (known, highlight, the
  settings of 4 books) saved under `recipeBook` like vanilla; unknown ids dropped with the vanilla
  log on join. Only known recipes are sent (`sendInitialRecipeBook` on join and on recipe reload,
  add with notification/highlight flags, remove by display id). Learned from advancement
  `recipes` rewards (codegen now emits them), crafting/stonecutting/smithing results
  (`awardUsedRecipes`, special recipes skipped) and furnace output (`awardUsedRecipesAndPopExperience`).
  `recipe_crafted` now fires with the real recipe id (it used the item key, and `recipe_unlocked`
  fired on crafting). `/recipe give|take` uses CommandResponseTracker semantics (failed errors,
  single/multiple messages, `*` = learnable). Knowledge book: vanilla use (consumes first,
  "Invalid recipe" on unknown ids, CustomData fallback removed). `limited_crafting` through a
  per-player RecipeProvider (`can_craft`). Place recipe needs a known recipe; the seen packet
  clears the highlight (it fired PlayerRecipeDiscoverEvent before, now that fires on learning,
  cancellable). WIT v0.2: discover-recipe(s), undiscover-recipe(s), has-discovered-recipe,
  get-discovered-recipes. `CRecipeBookAddEntries` is separate so the plugin packet mapping
  stays unchanged.
- 2026-11-28: biome temperature/humidity in WIT v0.2 (15d75ae7e).
- 2026-11-27: Paper-style entity in death/spawn/creature-spawn events plus the death damage source (b2d78f22c); addon-smoke reads `event.entity`. Tester login-movement flake fixed the same day (bots confirm every server teleport through a background reader; login waits until the server has no pending teleport).
- 2026-11-27: loot rolls from vanilla RandomSequences (MD5 + upgradeSeedTo128bitUnmixed seeding, random_sequences.dat saved/loaded); seed != 0 uses LegacyRandomSource like RandomSource.create(seed), seed 0 uses the table's random_sequence; seedless vanilla callers pass 0; container fill shuffles with the rolling random (884083c57). Level.random / Entity.random are RandomSource.create() in vanilla too (not seed-reproducible), so no change there.
- 2026-11-27: chunk `structures` tag like vanilla (starts with every piece's addAdditionalSaveData fields, jigsaw pool_element codec, References as ChunkPos.asLong), kept through Anvil and Pump round trips (c652563d9). Note: `target/debug/deps` is corrupted on disk (OS error 1392, cannot delete); build with `CARGO_TARGET_DIR=C:/Users/User/Documents/.pumpkinmc/target-alt` until the user runs chkdsk.
- 2026-11-27: vanilla onEquipItem (equip sound in own slot, equip/unequip game event for armor; skips spectator, first tick, same item) for all player equipment changes; 2x2 crafting result cleared on close (179e99262).
(newest first)

- 2026-11-27 — open items from the 11-23 list:
  - Tester: `sign_authorization` failed because the server teleported the fresh bot again after
    the join sync and the bot only confirmed the first teleport, so its moves were ignored
    (`HeadlessBot::confirm_pending_teleports`). Tester green again (210 GameTests + bots).
  - Chunk/entity lifecycle events: `ChunkLoad` (with `is_new`), `ChunkPopulateEvent`,
    `ChunkUnloadEvent`, `ChunkSave`, `EntitiesLoadEvent`, `EntitiesUnloadEvent` were declared
    but never fired. pumpkin-world reports `LoadedChunkChange::Generated` / `Saved`; the world
    fires them from the tick (`fire_chunk_lifecycle_events`), only while handlers exist.
    Notifications only (cancelling changes nothing, as on Paper).
  - Tester loads the addon-smoke WASM plugin before world setup (same order as
    `init_plugins`) and checks custom block callbacks, nested events and death drops.
  - Not done: Bedrock packs (custom blocks/items for Bedrock clients; lowest priority).

- 2026-11-23 (second) — Monolab requests, second batch (one build at the end):
  - WIT `world.get-light-level` (Paper `getLightLevel`, vanilla `getMaxLocalRawBrightness`) and
    `get-raw-brightness(pos, sky-darken)` for crop light checks.
  - Rust SDK `ChunkBuffer::set_biome_by_name` / `fill_biome_by_name`.
  - `world-generator.noise-with-plugin-biomes(generator-id)`: vanilla noise terrain for one world
    whose chunks get the plugin's `biomes` phase right after the vanilla biome stage
    (`VanillaGenerator::biome_populator`, `BiomePopulator`), so surface rules, carvers and
    features follow those biomes. Structure placement, `/locate biome` and explorer maps still
    read the vanilla biome source. `WorldGeneratorChoice::build` now builds every generator for
    plugin worlds and `[world.generators]`.
  - `context.register-world-generator-with(name, world-generator)`: default worlds can use any
    generator (`noise-warped`, `noise-with-plugin-biomes`, flat, ...).
  - `server.get-process-memory` (resident, virtual, cgroup limit or physical memory).
  - `server.get-command-suggestions(sender, line)` (Paper `tabComplete`).
  - `player-trade-event` (Paper `PlayerPurchaseEvent`/`PlayerTradeEvent`) before a trade
    result is taken, for villagers, wandering traders and `open-merchant` screens; cancelling
    moves nothing (`MerchantScreenHandler::before_trade`). The handler runs while the player's
    screen handler is locked, so it must not open or close screens.
  - Cancelled block use (`PlayerInteractEvent`) resends the block on the clicked face too, as
    vanilla `handleUseItemOn` does. The addon's "note block first, sound twice" is client
    prediction: its block items are `note_block` items, and it plays the place sound to the
    placer too. Told the addon to use non-block base items.
  - Checks: workspace clippy clean, merchant tests (new `refused_trade_moves_nothing`),
    `cargo test --workspace` (pumpkin-core 959, all crates pass).
  - Not run: a real addon against these APIs; the noise-with-plugin-biomes world in game.

- 2026-11-23 — Monolab batch (one build at the end, as the user asked). Clippy on the changed
  crates, the SDK wasm check and the tests for each new piece pass.
  - C15: custom biomes can now be placed, not only registered. WIT `world.set-biome-by-name` and
    `chunk-buffer.set-biome-by-name` / `fill-biome-by-name` take vanilla or registered ids.
    Chunks save custom biomes by name and load them back through `dynamic_registry`. On the
    server a custom biome acts like plains (the `Biome::from_id` fallbacks); clients get its
    colours, fog and sounds. At most 127 biome ids fit the network palette.
  - Recipe registration (`register-shaped/shapeless/cooking/stonecutting/smithing`) returns
    `result<_, string>`. Unknown item ids and invalid patterns fail instead of being skipped.
    The SDK error is `RecipeError::Rejected`.
  - `official-plugins/addon-smoke`: a test plugin that uses the same API as the addon (custom
    block, recipes, offline permissions and metadata, `/smoke` display model).
  - Release workflow: Windows builds are published unsigned when the SignPath secrets are
    missing (the fork has none), so a tag push publishes Linux x64/arm64, macOS, Windows and
    Android. `releases/latest/download/<file>` gives fixed download URLs.
  - `permissions.json`: player permissions and the new per-player metadata are loaded at
    start and saved on save-all, shutdown and API changes. WIT `server.set-player-permission`,
    `get-player-permissions`, `set-player-meta`, `get-player-meta` and `get-all-player-meta`
    work for offline players.
  - `server.properties` next to the server is applied on top of `pumpkin.toml` (ports, motd,
    online mode, distances, difficulty, gamemode, level, whitelist, op level, pvp, query, rcon).
  - Vanilla RCON is back (reverse of 34a85ae94, `networking.rcon`).
  - Vanilla `Done (Xs)! For help, type "help"` line; plugin log lines carry `[plugin]`;
    event failures name the plugin and the event. WIT `world.get-entity-count` and
    `get-player-count`.
  - C14: plugin structure templates (`server.register-structure-template`,
    `world.place-structure-template`, `server.get-structure-template-blocks`).
  - C9: `player.open-merchant(title, trades)` opens a villager-style trade screen.
  - Checked and already present: B17/C7/C8 (display interpolation, per-player
    `hide-entity`, passengers) and MSMP.
  - Still open: Bedrock packs (custom items, blocks and forms for Bedrock clients). Lowest
    priority (user, 2026-11-23): do it only after everything else.

- 2026-11-22 — Monolab C10 / D "all handlers modify, ignoreCancelled". Event handlers now run
  in Paper order (`Lowest` first, `Highest` last; they used to run in registration order),
  kept sorted at registration (`plugin::sort_by_priority`); runs of non-blocking native
  handlers still run concurrently. Every Wasm handler's returned event is applied (registered as
  blocking whatever `blocking` says). `Payload::is_cancelled` (derived from the
  `#[cancellable]` field) backs WIT `context.register-event-with-options(..., ignore-cancelled)`
  and SDK `register_event_handler_ignoring_cancelled`.

- 2026-11-22 — Monolab C1/C5/C6. WIT v0.2 `server.register-registry-entry(registry, id, json)`
  adds plugin entries (vanilla datapack JSON) to synced registries; they survive `/reload` and
  reach players who join afterwards (`DatapackManager::register_plugin_registry_entry`).
  `pumpkin_data::dynamic_registry` mirrors the server's registry ids/elements so codecs whose
  generated tables only know vanilla entries (trim, provides_trim_material, jukebox_playable,
  painting variant) send the right holder ids; `jukebox_playable` reads custom song ids;
  jukeboxes play custom songs through `SongInfo::resolve` (length, comparator output) — also
  fixes datapack-added songs. Biomes register client-side only (C15 stays open).

- 2026-11-22 — Monolab C2. Custom block callbacks `can-bonemeal` / `on-bonemeal` (vanilla
  `isValidBonemealTarget` / `performBonemeal`): bone meal from players and dispensers works
  on custom crops, uses up the item and fires `block-fertilize-event` first.

- 2026-11-22 — Monolab B26/C18. Plugin permissions `fs.read.worlds` / `fs.write.worlds`
  (world folder mounted as `worlds`; granted like the other permissions: the plugin asks, the
  user approves at the prompt or with `allowed_permissions`/`trusted`). WIT v0.2
  `server.copy-world(from, to)` / `delete-world(name)` for unloaded plugin worlds
  (`server/world_folders.rs`: plain folder names only, never the default world's own data
  folders, refuses loaded worlds, skips `session.lock`), needing `fs.write.worlds` or
  `fs.write.server`. `fs.*.server` already covered the whole server folder.

- 2026-11-22 — Monolab B25. Resource packs served from the game port
  (`net/java/pack_host.rs`): a connection starting with `GET ` is answered as HTTP with a
  hosted zip (`/resourcepacks/<sha1>.zip`), only while a pack is hosted. WIT v0.2
  `server.host-resource-pack(zip) -> sha1`, `unhost-resource-pack`,
  `java-player.get-hosted-resource-pack-url(sha1)` (handshake address and port, or config
  `resource_pack.java.host_base_url`). The handshake port is now kept on the client.
  `player-resource-pack-status-event` already existed. Tests serve a pack over a socket.

- 2026-11-22 — Monolab B22. WIT v0.2 `entity.get-nbt` / `entity.merge-nbt` (vanilla
  `/data merge entity`: deep merge, UUID kept, players refused). Skinned NPCs are mannequins
  (`entity-type.mannequin`, already in the fork) set up with
  `{profile: {name, properties: [{name: "textures", value, signature}]}, hide_description: 1b}`;
  name tags with `set-custom-name-visible` or team `nametag-visibility`.

- 2026-11-22 — Monolab B21. WIT v0.2 `item-stack.set-as-hover-of(text)` (Adventure
  `HoverEvent.showItem(stack)`: id, count and the stack's components as the hover). The rest
  of B21 was already there: text click/hover/translate/font/atlas-sprite/shadow, team
  prefix/suffix, sidebar `number-format`.

- 2026-11-22 — Monolab B20. `InventoryDragEvent` like Bukkit: fired once when a drag ends,
  with the slots, drag type (even/single/clone) and old cursor (WIT `raw-slots`, `drag-type`,
  `old-cursor`); drag steps no longer fire `inventory-click-event` (they fired a click and a
  data-less drag event per step before). Click types (shift, number key incl. 40 = offhand,
  double click, drop, middle), close and `prepare-anvil-event` (any anvil screen, also plugin
  ones) were already there.

- 2026-11-22 — Monolab B24/C13. Plugin advancements without a datapack: WIT v0.2
  `server.register-advancement(advancement-definition)` / `unregister-advancement(id)`.
  pumpkin-data keeps the vanilla tree and builds (and leaks) a new tree per change
  (`advancement_data::advancement_tree()`, `find_advancement`, `register_plugin_advancement`);
  core uses it everywhere the static tree was used (players, visibility, /advancement,
  seen-tab, suggestions). Criteria use `minecraft:impossible`; plugins grant them.
  `PlayerAdvancement::refresh_tree` resends the screen (reset packet) to online players.
  Saved progress for advancements not registered (yet) is kept in `unknown_progress` and
  written back, instead of being dropped with a warning. Tests in pumpkin-data and core.

- 2026-11-22 — Monolab B23. WIT v0.2 `world.play-custom-sound-from-entity` (vanilla
  `ClientboundSoundEntityPacket`, sound follows the entity; core
  `World::play_custom_sound_from_entity`). Sounds by name at a position already existed
  (`world.play-custom-sound`, `player.play-custom-sound-at`).

- 2026-11-22 — Monolab B18. WIT v0.2 `entity.knockback(strength, dx, dz, attacker)` (Paper
  `LivingEntity#knockback`, scaled by knockback resistance, through the knockback events).
  Target/knockback events, `mob.set-target`, `get-nearby-entities` and
  `world.get-entities-in-box` were already there. B19 was already done (0e07598c2, 151633291).

- 2026-11-22 — Monolab B16. A cancelled `BlockPlaceEvent` sends the placer the block that is
  really at the target (CraftBukkit), so a state a handler placed there in the same tick shows
  at once. (A handler that sets the block without cancelling already won over vanilla.)

- 2026-11-22 — Monolab B15/C11. WIT v0.2 `item-stack.get-component-nbt` /
  `set-component-nbt(component, nbt-tree) -> result`: every vanilla data component read and
  written in vanilla's NBT form (`/give`/datapack form) through `data_component_impl::read_data`
  and `write_data`, effective value (patch, else item default). Round-trip test for food,
  consumable, tool, equippable, damage_resistant, use_cooldown.

- 2026-11-22 — Monolab A8. WIT v0.2 `server.set-block-state-hardness(state-id, option<f32>)`:
  plugin hardness for vanilla states used as plugin blocks (core
  `block::set_state_hardness_override`, read by `calc_block_breaking`); such states are dug
  server-driven like custom states (`block::is_server_driven_dig`), so the client's instant
  tripwire break is held back. Tester `bot:state_hardness_override` (all tripwire states at
  hardness 1, survival dig takes about 30 ticks). The tester's sign_authorization failure
  was the bot not confirming a second teleport (fixed 2026-11-27).

- 2026-11-22 — Monolab A12. Worlds get Paper-style level keys (`Server::world_key`: the
  dimension id for each dimension's default world, `minecraft:<folder>` otherwise;
  `world_by_key`); `/execute in`, `execute if/unless dimension` and `/clone` resolve them, and
  the login packet lists every world key so the client's dimension argument offers them.
  `create-world-with-generator` saves its choice in `<world>/pumpkin_generator.json`;
  `create-world` reopens the world with it after a restart (plugin generators only for the
  plugin that saved them).

- 2026-11-22 — Monolab A15/A13, WIT v0.2: `server.get-known-commands` (Paper
  `getKnownCommands`: name, aliases, description, owning plugin, console usage; built on new
  `CommandDispatcher::known_commands`, aliases folded into their command, disabled and unloaded
  plugin commands left out) and `player.update-commands` (Paper `updateCommands`). A13's
  aliases (`command` constructor names), argument suggestions and unload cleanup already existed.

- 2026-11-22 — Monolab A6/A7. Chat: every chat message and command was its own spawned task,
  so one player's messages could run out of order or at once; signed chat broadcast out of its
  numbered order makes receivers drop it. Now a per-client chain like vanilla
  `chatMessageChain` (`JavaClient::run_in_chat_chain`). Dismount: a cancelled
  `EntityDismountEvent`/`VehicleExitEvent` resends the passenger list to the rider (stays
  seated on the client); a handler that moves the rider wins over the vanilla dismount search,
  and its position is sent again after the passenger list. Not tried with a real client.

- 2026-11-22 — Monolab request doc (`Monolab/docs/pumpkin-fork-requests.md`, section A), WIT v0.2:
  `player.send-block-damage` takes `source-id: option<s32>` (one crack overlay per id, as in
  v0.1); `world.add/remove/get-plugin-chunk-ticket(s)` (v0.1's plugin tickets, apart from
  `/forceload`); `world.get-block-power` / `is-block-powered` / `is-block-indirectly-powered`
  (Paper; vanilla `getBestNeighborSignal`, `getDirectSignalTo`, `hasNeighborSignal`; new core
  `redstone::best_neighbor_signal` / `direct_signal_to`). A4 (cave_air at (1,20,1) and
  (264,-20,8) in a `plugin(u32)` world): a native stone-filling custom generator gives stone at
  both, and no pure plugin generator stage writes cave_air (only vanilla carvers, dungeons,
  lakes, mineshafts, strongholds, sculk do); needs the addon's world creation code / folder.

- 2026-11-22 — Plugin shaped recipes go through vanilla `ShapedRecipePattern.shrink` (the
  datapack loader's `shrink`, now public); invalid patterns are logged and skipped. Mob goals get
  Paper `GoalKey`-style keys from their type (`minecraft:wander_around`, custom
  `plugin:custom_<id>`); new WIT v0.2 `mob.get-ai-goals` and async `mob.remove-ai-goal(key)`
  (both selectors). Vanilla fix: strength/weakness were added twice to player melee and spear
  damage (the attribute already holds their modifiers). Checked non-player potion effects and
  player `launch-projectile` in a tester run: both work.

- 2026-11-22 — `PlayerInteractEvent` like Paper: new `hand` field (core, WIT v0.2 record: guests
  recompile). `UseItem` whose ray hits a block no longer fires a second `RIGHT_CLICK_BLOCK`
  (CraftBukkit `handleUseItem` fires only `RIGHT_CLICK_AIR` on a miss; the `UseItemOn` of the
  same click already fired). `LEFT_CLICK_AIR` fires only for main hand swings that do not follow
  an item use, block/entity interaction, attack or drop in the same or previous tick
  (`Player::mark_right_click_action` / `swing_follows_action`). Right clicks still come once per
  hand the client tries, as in Paper; plugins filter on `hand`. Unrelated flaky test seen once:
  `panda_panics_only_from_environmental_damage_and_stops_when_it_sits` (passes alone).

- 2026-11-22 — Monolab requests, section 2 priorities (see 2c). Breaking WIT v0.2 change (guests
  recompile): `entity-damage-by-entity-event-data` gained `causing-entity-id`, `damage-type`
  and `weapon` (`damager-id` stays the direct entity: arrow or attacker); the core event has
  `EntityDamageByEntityEvent::new(victim, direct, causing, damage, type)`, weapon = the causing
  living entity's main hand. Interaction entities fire it for player hits (Paper
  `Interaction.skipAttackInteraction`: 1 damage, `player_attack`, a cancelled hit is not
  recorded). Death: `drop_equipment` uses `spawn_at_location` (vanilla `spawnAtLocation`), so
  equipment is in `EntityDeathEvent.drops`. New `player-pick-entity-event` (WIT, host, SDK,
  core `PlayerPickEntityEvent`): fired on every entity pick with the spawn egg or an empty
  item; plugins replace or cancel. Checked: clippy clean, core + v0.2 host lib tests, SDK on
  wasm32-wasip2; not with a client or the addon.

- 2026-11-22 — Monolab requests, section 1 (see 2c). Plugin scheduler: due tasks run in order
  inside the tick (`tick_worlds`, before the worlds) and the tick waits for them, at most 500 ms
  before the rest go on in the background (they were spawned and ran beside the tick, so "next
  tick" work landed mid-tick or later and held the root admission while the tick's blocking
  events waited). Place: a state a `BlockPlaceEvent` handler writes at the target is kept
  instead of being overwritten by the vanilla state (Paper fires the event after placing).
  Commands registered with permission "" get no permission check. `RecipeManager` keeps plugin
  recipes separately and puts them back on top after each datapack load. Item
  `add-attribute-modifier`/`remove-attribute-modifiers` (v0.1/v0.2) work on the stack's own
  component only and store the result even when empty, so defaults no longer stack or come back.
  Attack cooldown uses the live ATTACK_SPEED attribute (vanilla
  `getCurrentItemAttackStrengthDelay`; bare hand 4.0, was 1.6); `Player::detect_main_hand_update`
  re-applies the main hand's modifiers every tick when the held stack changed (join, pickup,
  plugin edit, slot switch) and restarts the cooldown on an item switch; the old
  `update_weapon_attributes` (replaced all ATTACK_SPEED/DAMAGE modifiers, slot-blind) is gone.
  `teleport_world` into the current world only moves the player. Scoreboard: `add_objective`
  for an existing name updates it; a player's first custom Java scoreboard removes the world's
  objectives and teams from the client, `reset_scoreboard` removes the custom ones. Trial
  spawner chunk/update NBT is vanilla's `getUpdateTag` (`spawn_data`, `next_mob_spawns_at`)
  instead of the whole save data, whose config holders need a registry clients lack.
  Checked: `cargo check`, clippy (core + wasm hosts) clean, core lib tests; not yet with a client.

- 2026-11-22 — Plugin generators for the default worlds. Startup no longer generates chunks
  before plugins load: the default worlds' init/load events, a new world's spawn search and
  `#minecraft:load` moved to `Server::finish_world_setup` (run at the end of `init_plugins`,
  or right away for non-standalone embeds; `Server::new` is now sync). So `set-chunk-generator`
  on a default world in `on-load` makes its first chunk, and the advanced config's
  `[world.generators]` (`"minecraft:overworld" = "<plugin>:<name>"`) picks a generator a plugin
  registered with v0.2 `context.register-world-generator(name, plugin-generator-settings)`.
  Verified on a fresh world: overworld via `on-load`, nether via config, spawn search on the
  plugin terrain. Local `.cargo/config.toml` (not committed) adds `--profile quick`
  (incremental + rust-lld).

- 2026-11-22 — Plugin worldgen for the Monolab addon (v0.2 WIT, host, SDK): `world-generator`
  `plugin(u32)` (generator from the first chunk), `plugin-with-vanilla` (keep carvers /
  structures / vanilla features), `noise-warped(spiral)` (vanilla terrain and biomes sampled at
  spiral-warped cell corners; structures, beards and ore veins stay unwarped); chunk-buffer
  `get-seed`, `set-section`/`get-section` (y·z·x), `set-block-relative`/`get-block-relative`
  (±1 chunk in the features phase, also for populators); `add-surface-populator`. Deadlock fix:
  generation calls go through `StoreHandle::call_guest_unadmitted` (no root admission, concurrent
  stores only), so a plugin task awaiting a chunk no longer blocks the generator; phase errors are
  logged and skipped instead of panicking; plugin generators prime heightmaps from their blocks
  before features. Also fixed: the host deleted the chunk-buffer slot again after the call, which
  under concurrency removed another resource (the plugin's `Chunk` drop trapped with "resource not
  present"). Verified on a server with a probe plugin (all items). v0.1 unchanged apart from the
  shared `ChunkBuffer` fields.

- 2026-11-22 v0.1-only fork API brought to WIT v0.2, host and SDK (for the Monolab addon), same
  names and shapes: `context.unregister-command`; `server.create-world-with-generator` (async)
  with `world-generator`/`flat-world-settings`/`flat-world-layer`; entity `saves-to-disk`,
  riding offset and keep-position; mob `persistence-required`, `can-pick-up-loot`; living
  `damage-by-entity` (async); item `set-use-remainder` (async); `java-dialogs` is now the v0.1
  file (message/item bodies, input keys and options, dialog pause/columns/button width/exit
  action, all actions incl. `dynamic-custom` with `additions`, `wait-for-response`), and
  `dialog-click-action-event.payload-nbt`. The v0.2 host's dialog conversion is the v0.1 one.
  Not brought over (not asked): plugin chunk tickets and other v0.1-only calls.
  Checked: v0_1/v0_2 host clippy clean, SDK builds for wasm; a scratch v0.2 plugin on a server
  made void and flat worlds, used every entity/mob call, damage-by-entity (20 -> 17.06),
  use remainder and unregister-command. Dialogs were not shown to a real client.

- 2026-11-22 Rust SDK (`pumpkin-plugin-api`) on WIT v0.2 (asked by an addon author 2026-11-21):
  - Bindings from `v0.2` with wit-bindgen's `async` feature. The v0.2 world is the async ABI, so
    the SDK API is async: `Plugin::on_load/on_unload/handle_ipc_message`, `EventHandler::handle`,
    `CommandHandler`, `CommandSuggestionHandler`, `AiGoal` are `async fn` traits (stored behind
    object-safe `Erased*` wrappers), scheduled tasks take `|server| async move { .. }`. Helpers
    over async host calls are async too (`PersistentDataHolder`, `ItemStackExt`, enchantment
    and recipe registration, `set_item_stack`, `set_all_ender_chest_items`). `ChunkGenerator`
    stays sync (chunk buffer calls are sync).
  - New: `custom_block` (register blocks / block entity types with an async handler; the
    `handle-block-callback` and `handle-block-entity-callback` exports dispatch to it),
    `gametest` (closure registries behind the callback ids, `gametest-callbacks` export), event
    markers for the six v0.2-only events (connection packets, player pick block, toggle sit).
  - `Ingredient` is no longer `Clone` (copying an exact stack is an async host call);
    `ingredient_count` takes a `Clone` ingredient instead.
  - Debug builds of the SDK's `handle-event` glue exceed wasm's 50000 local limit and the server
    cannot compile them; plugins set `[profile.dev.package.pumpkin-plugin-api] opt-level = 1`
    (documented in the crate docs, set in `safety`). Wasmtime errors now print their whole chain.
  - `plugin-v0_2` is now a default feature of `pumpkin`, so default builds load SDK plugins.
  - `official-plugins/safety` ported. Checked: SDK and safety build for wasm32-wasip2, SDK lib
    tests 20 and safety tests 8 pass, SDK clippy clean, `pumpkin-plugin-utils` checks. A server
    built with `plugin-v0_2` loads safety (debug and release): commands, death event, permissions,
    scheduler and the startup backup (`save-off`, `save_all`, copy, `save-on`) work.

- 2026-11-21 custom block server base (CraftEngine-level plugins), WIT v0.2 `custom-block`:
  - Registry (`pumpkin_data::custom_block`): custom blocks with string properties and per-state
    hardness, resistance, tool requirement (via tags such as `mineable/pickaxe`,
    `needs_iron_tool`), collision/outline shapes, light, opacity, sound group, map colour,
    piston reaction, loot table, flags. Ids follow the vanilla ones; lock-free fixed tables;
    one branch per lookup when nothing is registered. Registration only while plugins load;
    the first tick waits for `init_plugins` (`freeze`). Generated lookups changed through
    codegen (`new_vanilla` for constants, non-const `from_id`).
  - Clients see each state's required vanilla `client-state` (Java and Bedrock, via
    `block_remap`, which now treats any custom state as active).
  - Save/load: Anvil palette and `BlockStateCodec` by name and properties; pump chunks carry a
    custom id table. Unknown non-minecraft names load as placeholders that save back unchanged.
  - Behaviour: one `CustomBlockBehaviour` calls the owning plugin (`handle-block-callback`)
    only for registered callbacks: use, can-place, placement state, placed, broken, drops,
    neighbour update, random/scheduled tick (`world.schedule-block-tick`), entity inside,
    stepped on, exploded, attacked, removed.
  - Server-driven mining for custom states (client-only break speed lock, crack stage to the
    digger, server break at full progress, resync of predicted breaks).
  - Custom block entities: plugin types with free NBT and tick/load/unload/remove callbacks;
    unknown ids are kept instead of dropped and never sent to clients (they were sent as type
    0); a type may show a vanilla type with its `client_nbt`.
  - Commands: block/block predicate arguments take custom ids and properties; item arguments
    take custom item ids (`register-item`); server suggestions once custom content exists.
  - Extras: plugin loot tables (JSON, survive /reload), resource pack sound groups played by
    the server, `player-pick-block-event` and custom item pick, chunk populators after the
    vanilla feature stage, v0.2 recipes at v0.1 parity plus smithing and brewing with exact
    (component/custom-data) ingredients and component-keeping results, native client item
    views by custom data. Interaction entity size and click events already existed.
  - Verification: new unit tests in pumpkin-data (registry, placeholders, tags, remap,
    custom items, client views), pumpkin-world (palette round trip, placeholders),
    pumpkin-command (custom block argument), pumpkin-core (custom block entities).
    `cargo test -j 2 --workspace`: 1927 passed, 0 failed; `pumpkin-tester` (bot tests and
    210 GameTests) passed once. `cargo clippy --workspace
    --all-targets` clean. Nothing registered = vanilla paths unchanged except one id
    compare per lookup. See the 2b entry for what still needs a real client.

- 2026-11-21 cooking recipes from plugins and datapacks work: furnaces, blast furnaces, smokers
  and campfires (and the `furnace_smelt` loot function, the furnace input slot check) look them
  up through `pumpkin_inventory::cooking`, plugin/datapack recipes first, results keep their
  components and give their own experience. The recipe book fills furnace inputs for them too,
  and its dynamic display ids now count only crafting/cooking recipes like `CRecipeBookAdd`
  (before, a datapack stonecutting recipe earlier in the list shifted crafting autofill).


- 2026-11-21 MiniMessage: `pumpkin_util::text::minimessage` parses Adventure MiniMessage into text
  components (lenient: unknown tags stay as text) and writes it back; WIT v0.1 and v0.2
  `text-component.from-minimessage`, `from-minimessage-with` (component placeholders) and
  `to-minimessage`.


- 2026-11-21 plugin API gaps from the user's addon list (Rust SDK = WIT v0.1; all new calls are
  synchronous for the guest; also in v0.2 where noted):
  - Items: world.drop-item / drop-item-naturally / spawn-experience-orb; item-stack.copy and
    set-use-remainder (food leftovers); item entity stack and pickup delay.
  - Entities: is-valid / is-dead, saves-to-disk (Paper setPersistent, also as a passenger);
    living effects, heal, damage-by-entity (kill credit, by-entity event); mob
    persistence-required and can-pick-up-loot; `look-at-player` goals from plugins never
    targeted anyone (empty mob reference; fixed in v0.1 and v0.2 via
    `LookAtEntityGoal::for_entity`); EntityCombustEvent has a cause and fires for players.
  - Blocks: player.send-block-damage with source id; physics/note/piston events carry the world
    (physics only builds its event while a plugin listens).
  - Recipes: Pumpkin never sent ClientboundUpdateRecipesPacket, so clients had no property sets
    and an empty stonecutter list; now sent on join, /reload and after plugin changes (end of
    tick, with the recipe book). Plugin results keep components, exact ingredients (Paper
    ExactChoice), register-stonecutting, remove/has/list recipes, re-register replaces;
    context.unregister-command.
  - Dialogs: plugin dialogs were never sent (struct serialization returned "not supported").
    `Dialog::to_nbt` writes vanilla 26.3 NBT; WIT v0.1 dialogs gained widths, keys, item
    bodies, dynamic actions, pause/columns/exit action; click events carry `payload-nbt`.
    Text shadow_color reads vanilla's int/float-list form.
  - World: create-world-with-generator (flat/void), /forceload from plugins, Paper plugin chunk
    tickets (per plugin, dropped on unload).
  - Checks: clippy workspace clean, core 948 + protocol/inventory/util/sdk lib tests pass.
    `pumpkin-tester` fails on this Windows machine in the bot movement tests, also at
    `b5f96a295` before this work, so it is environmental here.
  - Riding: entity.set-keeps-position-while-riding / set-riding-offset: the rider stays at its
    offset from the vehicle (world-aligned) instead of the seat and stays put on dismount;
    displays send a corrected translation so clients (which draw riders on the seat) show them
    there too. Not for players. Body-text clicks cannot carry dialog inputs (vanilla clients
    only send them for dynamic actions on buttons). Found on the way: v0.2 did not get the new dialog/recipe/world functions (done 2026-11-22, see the entry above).


- 2026-11-19 (second session): upstream merge (see Upstream); vanilla `ComponentUtils.resolve`
  (`command/resolve_component.rs`): selector and score components are filled in by `/tellraw`
  and `/title` (per target, which stands for `*`), `/bossbar` names, team display name/prefix/
  suffix, objective display names and `/datapack create`; translation arguments and show-text
  hovers are resolved too, depth limit 100. Score and atlas sprite components exist in the text
  model (vanilla codecs; atlas sprites fall back to `[sprite]`/`[sprite@atlas]` before 26.1).
  Styled score number formats now write their style (the packet carried nothing before).
  Written books resolve once when opened (`openItemGui`) and when put on a lectern
  (`resolveBook`, game master source at the lectern). Not yet: signs (vanilla resolves only
  op-feature sign NBT applied in a loaded world, e.g. `/data merge` or `/setblock` with NBT;
  chunk loading has no level yet), NBT components.
  Checked: workspace clippy, `cargo test --workspace` (1905 passed), pumpkin-tester twice.

- 2026-11-19 (items 2-4, tests at the end): plugin API: `ClientItemViewEvent` also for item
  templates and trade costs, user-cache profile lookups, chat `{DISPLAYNAME}` from plugin display
  names, `set-visible-by-default`, `EntityDeathEvent.drops`, editable `LootGenerateEvent.items`
  (fired once by the unpacking thread), translation fallback and custom click actions, cookies
  (`store-cookie`, `request-cookie`, `PlayerCookieResponseEvent`); `[gameplay]` options
  (creeper/enderman griefing, phantoms, farmland trampling, silk touch spawners, item despawn
  ticks; vanilla by default). Code TODOs: pickup events before taking, saved effects unblended,
  Bedrock `dodaylightcycle`, structured join log, `kill` game event, armor bypass from the tag,
  experience updated as one, shared trade codec, `Mob::is_baby`. Vanilla: explosion block XP and
  source in the game event, shulker box loot tables, GENERATE_LOOT before filling, locked sound to
  the player only, concrete powder landing in water, source-only waterlogging, bounciness off walls
  and ceilings, hopper empty-stack and pickup-count quirks, container leftovers dropped for dead or
  disconnected players. Mob loot now spawns at the entity like vanilla `spawnAtLocation`.
  Left: refactors (teleport/world-change code shared with `World`, one chunk-send lifecycle for both
  editions), protocol enum cleanups, pumpkin-world chunk system notes.

- 2026-11-18 scheduled run: upstream merge (see Upstream); all five unfired events now fire
  (vault display via a full vanilla vault port, `/dialog` show/clear with a summary `Dialog`,
  multi-block placement, mob block targets, furnace/brewing/campfire start); dispensed items
  are pickable at once (pickup delay 0, was 40); vanilla spawn search for join, respawn and new
  worlds; the `Entity.move` fall-reset ray replaces the 3x3 area check; `getOnPos` keeps
  fences/walls/gates; `DEFAULT_BLOCK_USE`; structure spawn lists computed on the spot instead
  of skipping; Bedrock map packets behind `bedrock.map_packets` (off). Also: vault placement used
  ladder properties, Bedrock chat vanished with chat reports on, Bedrock resource pack replies
  after spawn are ignored. Checked: workspace clippy, core/protocol/world/config tests (1423),
  pumpkin-tester (209 GameTests + bots), a vault bot scenario (activate, wrong key, unlock, eject
  3 items, inactive, second key refused), redstone-compare after the second merge: all 55
  scenarios match (`repeater_line` lagged on the fresh vanilla start and matched on a rerun).

- 2026-11-17 plugin events: 46 declared-but-unfired events now fire (see item 2). Vanilla gaps
  found on the way and fixed: armor stands take and give equipment on right click
  (`interact`/`getClickedSlot`/`swapItem`), their disabled-slot bits use the filter flag (main
  hand and feet shared a bit), pigs struck by lightning turn into zombified piglins, a creative
  player breaking a painting no longer gets it dropped. Full verification not run yet.

- 2026-11-17 merged `origin/dev` (the parallel 2026-11-15 session): its moving-piston support
  checks (`is_face_sturdy`), piston pushability by block entity type and the dev-branch rule in
  CLAUDE.md came in; for pistons and the comparison tools this branch's versions stayed (51
  scenarios checked against vanilla). Pushed to `dev`.

- 2026-11-17 second TODO sweep (42 -> 17): structure lookups start on chunk load, Bedrock
  StartGame permission level follows op status (was operator for everyone), unique Bedrock
  correlation id per world, `pack_degrees` everywhere, stale notes on validation, reach,
  listing, chests and difficulty removed.

- 2026-11-17 code TODO sweep (65 -> 42):
  - Names: `Player`/`Entity.getDisplayName` go through `formatNameForTeam` (team prefix, suffix,
    color) for chat, death messages and commands.
  - Respawn/dimension change re-sends difficulty, the experience bar and active effects.
  - Ender dragon parts are found by id (`getEntityOrPart`), so players can hit the dragon;
    parts other than the head take `damage / 4 + min(damage, 1)`.
  - Command blocks: `CustomName` (from a renamed item too) is the command source name,
    `LastExecution`/`UpdateLastExecution` saved and honoured (once per game tick).
  - Stale notes removed: gliding exhaustion, enchantment cooldown damage, spawn chunk check,
    world spawn packet, hunger loading, client-only gravity and ladder sneaking, effect
    metadata, view distance; dead code (`PathAwareEntity`, `tick_block_underneath`,
    `ValidInventories`) removed.

- 2026-11-17 remaining TODO items:
  - Spawner minecarts run the block spawner's vanilla `BaseSpawner` (`MobSpawnerBlockEntity::
    tick_at`): full `SpawnData`, `SpawnPotentials`, `custom_spawn_rules`, `equipment`; upstream's
    id-only helpers are gone.
  - Natural spawning skips an attempt while the chunk's structure lookup is pending.
  - Hoppers pull from (and push into) chest boats: every container entity, through
    `get_container_inventory` (loot unpacking included), like `CONTAINER_ENTITY_SELECTOR`.
  - Fifth comparison batch (see Background).

- 2026-11-16 the last vanilla gaps from the code TODOs:
  - Enchantment `minecraft:attributes` effects are generated (`EnchantmentEffects.attributes`) and
    applied per equipment slot with vanilla ids (`<id>/<slot>`), like `ItemStack.forEachModifier`:
    Depth Strider, Swift Sneak, Respiration, Fire/Blast Protection, Aqua Affinity (the earlier
    special case is gone). Efficiency and Sweeping Edge keep their main-hand paths (same values).
  - Players: Respiration (`oxygen_bonus`, `decreaseAirSupply` chance) and Conduit Power keep air;
    Fire Protection (`burning_time`) shortens fire on players and mobs.
  - Eyes in water use 26.3 `getHeightForCamera` (a source under a sturdy block counts as full).
    The `getEyeY() - 0.111` offset noted before was from older versions; 26.3 uses the plain
    eye height.
  - `processMobExperience`: `mob_experience` effects of everything the killer wears.
  - Spawn light and spawn position use a fresh unseeded RNG; vanilla's level random is unseeded
    too, so there is no difference (comments updated).

- 2026-11-16 upstream merge (3 commits, see Upstream) and this file tidied: open items in the
  user's order with a checklist for the real-client test, build notes on memory and batching,
  shorter upstream notes, entries up to 2026-11-14 moved to `FORK_DONE.md`.

- 2026-11-16 tests: the world skips block entities removed earlier in the tick (vanilla
  `isRemoved`; a leftover daylight detector panicked on air), bot `/setblock` and trapdoor checks
  use the server-side position, the anvil GameTest accepts a chipped anvil, the creeper flee test
  allows vanilla's random retries (4 of 300 runs needed over 20 ticks), `world_info_save` skips its
  permission check as root. The tester passed 3 runs in a row afterwards.

- 2026-11-16 vanilla gaps from the code TODOs, ported from the 26.3 bytecode:
  - Beds: checks in vanilla order (occupied, too far, obstructed, spawn point, "no sleep",
    monsters; no early "no sleep" before the spawn point is set), and a sleeping villager in an
    occupied bed is woken up (`kickVillagerOutOfBed`, with `LAST_WOKEN`) instead of the message.
  - Bells: `onHit` sends block event 1 (clients see the swing); `triggerEvent` gives villagers
    within 32 blocks `HEARD_BELL_TIME`; raiders within 32 make it resonate, and the resonation end
    gives raiders within 48 Glowing for 60 ticks.
  - Using an item on a block does nothing while the item (or its `use_cooldown` group) cools down.
  - Players get off their vehicle when they start sleeping.
  - Falling blocks leave their fluid behind (waterlogged dripstone leaves water) and fall
    un-waterlogged.
  - Slimes spawn on swamp surfaces (y 51..69, moon phase chance, dark enough).
  - Mining: `block_break_speed` and `submerged_mining_speed` apply (eyes in water mine 5x slower),
    Aqua Affinity lifts the latter.
  - Setting an entity on fire clears its freezing.

- 2026-11-16 redstone comparison, fourth batch: 10 container scenarios (composter, brewing stand,
  furnace, crafter, chiseled bookshelf, jukebox, decorated pot fed by hoppers, read by
  comparators) identical to vanilla, so the merged upstream containers behave like vanilla there.

- 2026-11-16 upstream merge (3 commits, see Upstream). The fork's own `DeathProtection` gap is
  gone: the component's `death_effects` are read and applied.

- 2026-11-16 redstone comparison, third batch run on vanilla: all 30 scenarios identical. Two
  harness bugs on the way: `vanilla_run.py` missed vanilla's `Count:` (capital C) so every vanilla
  entity count read 0, and the tester's bot stood in the area and picked up the cane farm's item at
  t29 (it is now a spectator there).

- 2026-11-15 pistons, checked against the 26.3 bytecode with the new TNT scenarios:
  - `PistonStructureResolver.resolve` re-reads `toPush.size()` on each pass; Pumpkin fixed the
    length up front, so blocks stuck on during the loop (slime on slime, then TNT on that) were
    left behind. A BUD-powered TNT next to such a slime stayed put and primed from the slime's
    neighbour update.
  - `Level.setBlock` skips shape updates only with `UPDATE_KNOWN_SHAPE` (16); Pumpkin also skipped
    them for every piston move (`MOVED`). Moving blocks now shape-update their neighbours like
    vanilla (flags 324/67), so a wall fan hanging on a moving slime pops at once, and its neighbour
    update reaches a TNT that is still at its old spot: TNT duplication works. The head removal
    (276), removed blocks (82), broken blocks (18) and finished air (340) keep skipping them.
- 2026-11-15 upstream merge (19 commits, see "Upstream") and FORK_TODO reorganised (open items in
  priority order, known differences, background). `tools/redstone-compare` counts entities per tick
  and has 6 new scenarios (open item 1).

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

Older entries (up to 2026-11-14): `FORK_DONE.md`.

- 2026-11-28: Paper events PlayerJump, PlayerPostRespawn, PlayerPickupExperience, PlayerTrackEntity, PlayerUntrackEntity (v0.2). Paper API 26.3 coverage by event name: 257/435 before this batch (~59%); remaining list: diff paper-api-26.3 jar event classes against v0.2 event.wit records.
- 2026-11-28 (63068d839): Paper events EntityAddToWorld, EntityRemoveFromWorld (spawn/load and remove/unload; not for players yet), EntityMove (non-player living, after aiStep; cancel/changed `to` snap like absSnapTo), PrePlayerAttackEntity (will-attack = not exp orb, interaction only with response; a cancelled hit on an interaction entity does not record the attack, Paper does), PlayerStopUsingItem (Java + Bedrock release; ticks = use duration - remaining). Coverage 262/435. Next candidates: PlayerArmSwing (PlayerAnimationEvent already covers swings), PlayerLaunchProjectile, PlayerInventorySlotChange, PlayerItemCooldown, EntityPathfind, ProjectileCollide. Tester: `vault reward flow` failed once ("items near: 0") and passed the next two runs; watch for a flake.
- 2026-11-28 (61d3a9c5b): 43 more Paper events (v0.2), coverage about 305/435 (~70%).
  - Player: ItemGroupCooldown, ItemCooldown, LaunchProjectile (snowball, egg, pearl, xp bottle, splash/lingering potion, wind charge, trident; a cancelled launch skips the use cooldown through `Player::item_use_failed`), Start/StopSpectatingEntity (`set_camera_entity_id`), AttackEntityCooldownReset, ArmorChange, DeepSleep (cancel restarts the sleep count), ShieldDisable, ArmSwing, ClientTickEnd, ClientOptionsChange, SwapWithEquipmentSlot, MapFilled, FlowerPotManipulate, ConnectionClose, ItemFrameChange (PLACE/ROTATE), ReadyArrow.
  - Entity: CreeperIgnite, PufferFishStateChange, EndermanAttackPlayer, ThrownEggHatch, ElderGuardianAppearance, EntityJump (non-players), ExperienceOrbMerge, EntityPathfind, EntityInsideBlock, SkeletonHorseTrap, EntityLoadCrossbow.
  - Block: AnvilDamaged, BeaconEffect/Activated/Deactivated, TargetHit, BlockPreDispense, BlockFailedDispense, VaultChangeState, BlockBreakProgressUpdate, DragonEggForm, BellRevealRaider. World/server: WorldDifficultyChange, WorldGameRuleChange (packet/management path and `/gamerule`, main world), ServerResourcesReloaded.
  - Differences from Paper: ServerResourcesReloaded cause is always COMMAND; EntityPathfind has no target entity; VaultChangeState has no player; ItemFrameChange has no REMOVE (breaking a frame fires the damage events); EntityJump skips players (PlayerJump covers them).
  - Still missing: PlayerInventorySlotChange, CompostItem, WhitelistToggle, UnknownCommand, TameableDeathMessage, PlayerAdvancementCriterionGrant (award runs under the advancement lock), PlayerChunkLoad/Unload (ChunkSender has no player), TabComplete/PluginEnable/PluginDisable (core structs exist but are not in WIT or fired), ProjectileCollide (deprecated in Paper).
  - Fixed the flaky `binomial_stem_count_is_not_a_uniform_range` test (seed 0 means a random seed). Tester passed 3/3. addon-smoke must be built into its own `target/` (not the shared target dir) or the tester loads a stale wasm.
- 2026-11-28 (4dac3f291): 82 more Paper events (v0.2); every real Paper 26.3 event is now covered except the ones listed below.
  - Entity/mob: EndermanEscape, EnderDragonFlame/ShootFireball/FireballHit, EntityZap (villager to witch), Slime Swim/ChangeDirection/Wander/TargetLivingEntity, TurtleLayEgg/StartDigging/GoHome, WitchThrow/Consume/ReadyPotion, ShulkerDuplicate, SulfurCubeSwallowItem, EntityIgnite, EntityFertilizeEgg, EntityConstruct, EntityCompostItem, EntityEffectTick, EntityAttemptSpin/SmashAttack, EntityCollideWithEntity, EntityEquipmentChanged, EntityDamageItem, TameableDeathMessage, EntityPortalReady (nether only), EntityTeleportEndGateway, EntityPushedByEntityAttack (mace), FishHookStateChange, ItemTransportingEntityValidateTarget, WaterBottleSplash, PreCreatureSpawn, PhantomPreSpawn, PreSpawnerSpawn.
  - Block: BlockDestroy (no-player breaks), BlockBreakBlock (fluid), BlockLockCheck, CompostItem, PlayerShearBlock (pumpkin, beehive).
  - Player: BedFailEnter, SetSpawn, ChunkLoad/Unload (fired after the chunk sender lock), ClientLoadedWorld, InventorySlotChange (player menu only, fired on the player's tick), AdvancementCriterionGrant (fired with the advancement lock released, then relocked), AttemptPickupItem, LecternPageChange, InsertLecternBook, LoomPatternSelect, StonecutterRecipeSelect (new `InventoryPlayer`/`LecternController` hooks), ChangeBeaconEffect, SignCommandPreprocess, UncheckedSignChange, UseUnknownEntity, ToggleEntityAgeLock, TeleportEndGateway, NaturallySpawnCreatures, ItemCrafted, AsyncChatDecorate.
  - Server/connection: AsyncTabComplete, TabComplete, AsyncPlayerSendSuggestions, AsyncPlayerSendCommands (root commands), UnknownCommand (`CommandSource::unknown_command` in pumpkin-command), WhitelistToggle, WhitelistStateUpdate, ProfileWhitelistVerify, RemoteServerCommand, PluginEnable/Disable (plugin manager), PlayerHandshake, PlayerConnectionInitialConfigure, AsyncPlayerConnectionConfigure, PlayerConnectionValidateLogin, PlayerServerFullCheck. World: WorldBorderBoundsChange, WorldBorderCenterChange (`/worldborder`, fired outside the border lock), StructuresLocate (`/locate structure`).
  - Vanilla fixes: shulkers duplicate when hit by a shulker bullet (and teleport below half health), a tamed pet's death message goes to its owner, the player is the composter's source.
  - Not added: aliases of existing events (PlayerPurchase = PlayerTrade, PrepareResult, ClockTimeSkip = TimeSkip, AsyncPlayerSpawnLocation = PlayerSpawnLocation, PlayerPickItem = base of PickBlock/PickEntity, CartographyItem), deprecated ones, base classes, and ones with no matching Pumpkin feature: PlayerFailMove (no moved-too-quickly checks), PlayerCodeOfConductSend (no code of conduct), PlayerConnectionReconfigure (no reconfiguration), WorldBorderBoundsChangeFinish (the border does not track its lerp server-side), EntityLunge, AsyncChatCommandDecorate, ServerException, GS4Query, profile Fill/Lookup events, Service(Un)Register (core structs exist, not in WIT).
  - Generator: `genOne` (REPL) adds the opt-player, list-bpos, opt-bpos and opt-pos field types and mutable entity lists. Host code is in `events/paper_events2.rs`.
  - Checks: clippy clean, 962 lib tests, addon-smoke, tester 3/3.


## 2026-11-28 full vanilla audit (6d1dd16d3)
- Done: attribute sync (creative reach), UseItemOn block resend, interaction ranges, boat push/pickup, minecart port, portals for TNT/falling, fishing hook, hanging survives, placement states, sound player-skip, dimension-change resends, compass world spawn.
- Closed 2026-11-28 (9c8d66c13): falling-block End portal dupe (`forceTickAfterTeleportToDuplicate` emulated on the async teleport: the old spot lands, the entity waits until moved, gives up after 200 ticks), fishing open water + loot predicate, boat splash game event and paddle sounds, unused `EntityBase::push_entities` removed, join/respawn queue every attribute (and loading creates missing instances), `set_velocity` = `setDeltaMovement` / `add_velocity` = `push` (plugin setVelocity marks hurt), `/place` gravity reads live heightmaps (OCEAN_FLOOR scanned). Boat push loop was already ported. Tester 4/5 (vault flake once). Still ask the user to retest the bucket "other face after jump" case, and check the sand dupe with a real client.
- Build note: the default `target/` fails on this machine (crates not found); use `--target-dir ../target-agent`.

## 2026-12-08 26.3 parity batch (pushed da655fbe4)
- d9f9826c7 location-changed enchantments (soul speed, frost walker): generated ConditionalEffect requirements, enchantment_active_check, attribute effect, per-slot active list, spectator stop/start.
- 82648806e /compute: conditional, number_dispatcher, weighted_list, binomial, from_float, length, storage providers. Still missing: environment_attribute, enchantment_level.
- 60ba09384 turtle eggs hatch by the turtle_egg_hatch_chance environment attribute.
- dcec2f815 CParticle carries 26.3 per-axis speed + RandomizationType; snowflake (powder snow), mooshroom feed particles, bucket evaporation LARGE_SMOKE, age-lock PAUSE/RESET_MOB_GROWTH particles.
- da655fbe4 clippy fixes. Checks: workspace clippy clean, workspace tests (1011 core), tester 3/3.
- Next: C (datapack-only loot functions/conditions, enchantment components, game rules), D (open FORK_TODO items), then E (behaviour diffs).

## 2026-12-09 C batch (pushed 5bbafebc5)
- 96afe300d loot functions that the parser dropped: set_custom_data, copy_custom_data (entity/block entity/storage sources, NbtPath ops), set_lore, copy_name, toggle_tooltips, set_custom_model_data, set_item, set_book_cover, set_written/writable_book_pages, set_firework_explosion, set_fireworks, set_banner_pattern, set_attributes, fill_player_head, set_loot_table (26.3 field `loot_table_id`). ListOperation modes/limits ported. Code: `world/loot/generation/component_functions.rs`.
- b98342aa5 conditions: int_value_check, float_value_check, entity_scores, environment_attribute_check.
- 7d9d0a477 set_contents (every expanded generator, no weighted pick), modify_contents.
- c4e3c2f36 /compute float environment_attribute (float/angle_degrees/integer at the source position), int environment_attribute (always fails: no 26.3 attribute has toInt), enchantment_level (LevelBasedValue at level 0).
- 6a43749d7 random_chance with a number provider chance.
- 95f7e50f1 modify_contents resolves item modifier ids; set/modify_contents resolve named predicates.
- Game rules: log_admin_commands (console copy of admin broadcasts), ender_pearls_vanish_on_death (ThrownEnderpearl.tick), global_sound_events (globalLevelEvent; wither spawn + dragon death now global), max_command_sequence_length (function chain budget).
- Left in C: copy_name on a Nameable but unnamed block entity (vanilla removes the name, we keep it); enchantment components for datapack enchantments (not audited); game rules with no Pumpkin feature behind them: player_movement_check / elytra_movement_check (no movement validation), max_command_forks (execute forks not counted), locator_bar (waypoint manager not wired to the rule), allow_entering_nether_using_portals (vanilla MinecraftServer.isLevelEnabled), max_minecart_speed (only gated, not used by minecart physics).

## Lantern server requests (done 2026-12-09, leftovers)
- Colliders: bedrock clients get no shulkers (Java only); happy ghast variant for 1.21.6+ not used (shulkers + scale work on every supported version).
- Colliders are not saved: plugins re-add them on start (they live only in memory).
- prepare-item-craft: v0.1 plugins see no matrix/result and cannot change the result.
- would-use-block: fletching table and a few menu blocks not cross-checked against 26.3 classes.

## 2026-12-09 D batch (pushed 5bbafebc5; clippy, workspace tests 2087 pass, tester 2x pass. sign_authorization tester now teleports the bot: one 100-block move packet is refused like vanilla)
- eeee81249 movement checks: `handlePlayerPositionChange` moved-too-quickly (firstGood vs deltaMovement, 100/300 x packets) and moved-wrongly (horizontal error > 0.0625, vertical always zeroed like vanilla), snap back on new collisions, floating kick (`getMaximumFlyingTicks`). Gated by player_movement_check / elytra_movement_check. Java clients only. The 26.3 one-position-packet-per-tick kick (`receivedPositionThisTick`) is NOT ported. New config `allow_flight` (basic, default false) like server.properties. allow_entering_nether_using_portals gates Nether portal travel.
- bcfdf4c27 max_command_forks: `BuildContexts.execute` limit, `command.forkLimit` error when not forked.
- 635b34c8c locator bar: `ClientboundTrackedWaypointPacket` rewritten to the 26.3 format; `world/waypoints.rs` ports `ServerWaypointManager` (block/chunk/azimuth connections, isBroken/update rules, team colour icons). Updated once per world tick after entity tracking instead of from `setPosRaw` (same packets, up to one tick later). locator_bar false breaks all connections. `locator_bar_icon` NBT on living entities; /waypoint list and modify use the stored icon.
- 2f409feaa copy_name: unnamed Nameable block entity (containers, banner, beacon, enchanting table) removes the name; others leave the stack.
- Left: max_minecart_speed (only matters with the minecart experiment; minecart physics don't read it). Enchantment components for datapack enchantments still not audited.

## 26.4 port (started 2026-12-09)
- **2026-12-11: real-client pass done, pushed since.** With the 26.4 client: all 128 particles, all effects, all summonable entities, 1311 blocks and 1685 items, no disconnects. Workspace clippy clean, workspace tests pass, tester 2x pass.
  - Found and fixed there: NBT getters only took the exact number type; builder `then()` overwrote same-named nodes (`/item ... entity` was dead); attribute packets for attributes the entity type lacks; `/attribute base reset` used the attribute default and wrong results.
  - Client warnings that remain are vanilla (empty ambient sounds of cod, salmon, tropical_fish, snow_golem) or the client's own (`end_of_frame`).
  - Real-client setup: `C:/Users/User/AppData/Local/Temp/claude/s/492067380576/scratchpad/client264` (start with `java @C:/Users/User/AppData/Local/Temp/claude/s/492067380576/scratchpad/client264/args.txt`; it joins 127.0.0.1:25565 as "Tester"). Server directory: `C:/Users/User/AppData/Local/Temp/claude/s/492067380576/scratchpad/client264/server` (run `C:/Users/User/orca/workspaces/PumpkinMC/goblin/target/debug/pumpkin.exe` from there; offline mode, RCON 25575, password `localtest`). RCON: `node C:/Users/User/AppData/Local/Temp/claude/s/492067380576/scratchpad/client264/jars/rcon.mjs <file with commands> <gap ms>`. Window screenshot: `C:/Users/User/AppData/Local/Temp/claude/s/492067380576/scratchpad/client264/jars/shot.ps1 -Out <png>`. It is a temp directory and may be cleaned up.
  - Decompiled 26.4 sources: `C:/Users/User/AppData/Local/Temp/claude/s/088311427983/scratchpad/srcs4` (core, data, server, util, world), classes: `C:/Users/User/AppData/Local/Temp/claude/s/088311427983/scratchpad/in4`.
26.4 released 2026-12-08: protocol 777 -> 778, world 5023 -> 5136, data pack 129, resource pack 104. Server jar classes extracted to the session scratchpad (mc264/cls); class diff vs 26.3: 326 added, 147 removed, 2505 changed (diff.json there).
Big areas:
- Login protocol rewritten: ClientboundHelloPacket/LoginCompression removed; new ClientboundKeyPacket, ClientboundSetupCompressionPacket, ConnectionOptionsPacket, ClientboundApplyOptionsPacket, ServerboundOptionsAppliedPacket; util/Crypt replaced by util/crypto (SessionKeyExchange, SessionKeys, SigningCryptoUtils, StreamCryptoUtils). Must port first or no client can join.
- Command argument sync rewritten: commands/synchronization (ArgumentTypeInfos) removed; SerializableArgumentTypes, SerializableSuggestionTypes, CustomSuggestion/AskServer. Declare Commands packet format changes.
- Dispenser behaviours data-driven (core/dispenser/*DispenseBehavior + DispenseBehaviorTypes).
- Block sounds data-driven (SoundType removed; BlockSoundSet/BlockSoundSets, block_sound_set tags).
- New content: Frostbite and RangedZombie, ice ball item/projectile, brittle/cracking ice, ice crystal, icicle, crevasse and large speleothem features, freezing effect, JukeboxMenu, ClientboundAddEntityMotionPacket.
- Worldgen: NoiseBiomeChunk/resolver, ChunkTerrainBuilder, DomainWarpFunction, upscale functions (InterpolatedFunction removed), RetroGen (BelowZeroRetrogen removed), SurfaceExtensions.
- New datafixes: LocatorBarIconStyleFix, FluidRenameFix, MoveNoiseBiomesFix, CommandBlock custom name fixes.
Order: data regen (extractor) -> protocol/login -> play packets + command sync -> new blocks/items/entities -> behaviour diffs from the changed classes.
Progress (2026-12-09):
- Extractor ported: local clone C:/Users/User/Documents/Project/Extractor, branch mc-26.4 (be07bba, not pushed anywhere). Block sounds from the block_sound_set registry, dye colours frozen at 26.3 (server lost them), density functions emit "Upscale" and anchored gradient coordinates. ChunkDumpTests/BiomeDumpTests and the NoiseBasedChunkGenerator/ChunkAccessBiomeCache mixins disabled (26.4 merged doFill/buildSurface/generateCarvers into buildTerrain, new NOISE_BIOMES status).
- Pumpkin branch chicodev11/mc-26-4 (goblin worktree), 1ca6aea5a: assets regenerated, MC_VERSION 26.4, assets/datapack replaced locally (ignored). tests/stage_hashes.json and density_function_tests.json kept at 26.3.
- New in data: 25 blocks (snow/packed ice bricks, calcite family, brittle_ice, ice_crystal, icicle, chiseled_soulshale), 28 items (ice_ball, frostbite_spawn_egg, music_disc_flurry), entities frostbite, ice_ball.
- Step 1 done (ee7ca40c7, extractor a8813ba): codegen runs, whole workspace cargo checks. Not yet run: tests (fluid mapping test in pumpkin-data fluid.rs rewritten for one-fluid-per-family).

- Step 5 done (2026-12-10, last commit e848a7381). Every changed server class from the 26.3 -> 26.4 diff list was read and ported, or skipped as a pure refactor. Tests, clippy, tester and the real client ran on 2026-12-11.
  Last commits: b02a2a325 (packet handling, legacy ping), c381be961 (sine table, effects, food sounds), 3d4f7cf97 (optional sounds), f9f6d91e6 (translation keys, /time, /effect), 8347b376f (data version), bb3927d82 (/item, execute if items|slots, slot sources), 985d52f74 (item validation, int provider overflow). Extractor mc-26.4: 9ee201d (local only).
  Known differences: old saves upscale with the chunk's own border cells; /fillbiome fixed 32768 limit; plugin Surface populators run after carving; only interpolate_linear upscale; corner_constraint/trunk_width not implemented (unused by vanilla data); block-effect movement uses last_pos to pos; pre-26.4 clients hear fire's block sound.
  Small gaps, mostly datapack-only:
  - No constant-condition validation warnings; nested fixed_placement domains and biome feature XZ domains are not checked.

- Done 2026-12-11 (9afc7317a..7d07fc7ad, pushed): dropper events, item predicates in commands (shared with loot tables, `pumpkin-command/src/component_predicate.rs`), native ice ball launch, wandering trader inventory. Clippy, workspace tests and tester pass; tried on a live server with commands (not with a player or a plugin listening to the dropper events).

- Done 2026-12-12 (cee3e9302, 2926c0605, 092c168e3). Not tried on a live server.
  - /effect suggests datapack effect tags.
  - Game time, clocks and weather are saved and restored (they were lost on every restart), and worlds share the overworld clock; the End has its own.
  - /place uses the world seed and the loaded terrain (`WorldGenerationCache::with_chunk`, `apply_structure`); new template arguments rotation, mirror, integrity, seed, strict.
  - To check on a live server: restart keeps time and weather; /place structure (village, mineshaft, monument, mansion), jigsaw, template with every argument, feature with a tree and a spring.
  Known differences: /place updates shapes after the last block of each chunk, not after every block; /place random is not the level's own random (not reproducible in vanilla either).
- Done 2026-12-12 (18a85f521, 74c278518): datapack tags go to clients on join and after /reload (`datapack/network_tags.rs`); plugin worlds keep their clock and weather in their own folder; /weather in a dimension without weather sets the overworld's; WIT v0.2 has `v-26-4` and `ice-ball` (v0.1 frozen: still V263, no ice ball). Lantern and Shade must be rebuilt if they use v0.2.
  To check on a live server: a datapack tag in a client's tag list after join and after /reload, a plugin world's time after unload and restart.

- Done 2026-12-12 (010646f68, 25fd63803, f9bbc51b0, 7fe3522b9, 7c443003e): chat signature checks, kick for two positions in a tick, can_break for arrows, structure blocks in /place template, Lantern's server requests (8 bugs, 3 API groups; docs/server-requests.md in the Lantern repo), and datapack tags on the server (`pumpkin-data/src/loaded_tag.rs`, `datapack/server_tags.rs`). Clippy, workspace tests and tester pass for everything up to here. Not tried on a live server: the /place variants, time/weather after a restart, datapack tags after join and /reload, signed chat, arrows with can_break. Lantern and Shade must be rebuilt against the new WIT.
- `assets/datapack` (ignored) is the 26.4 data since 2026-12-12; the 26.3 copy is in D:/dev/backup/pumpkin-datapack-26.3. With 26.3 data the codegen undoes generated files and `vanilla_datapack_coverage_test` fails.
- `official-plugins/addon-smoke` (ignored) must be rebuilt for wasm32-wasip2 after a WIT change, or the tester does not start.
- World generation was already compared with 26.4 on 2026-12-10 (ac030cc96: stage, biome and density function references regenerated from the 26.4 extractor, merged terrain step).
- 2026-12-12: all 55 redstone scenarios match a vanilla 26.4 server tick for tick (the first run lagged in `repeater_line` after a fresh vanilla start; the rerun matched). Vanilla server for it: the 26.4 jar in a scratchpad, `tail -f /dev/null | java -jar server.jar nogui` keeps stdin open.
- Done 2026-12-12 (32569fa03, 66a970129, local, cargo check + the enchantment tests only): datapack enchantments on the server (`pumpkin-data/src/enchantment_loader.rs`): new entries and replaced vanilla ones are parsed at load and `Enchantment::from_name/from_id/all` find them; requirements from datapacks are dynamic loot conditions; plugins registering an enchantment are included. Damage and protection effects check their requirements like vanilla (`EnchantmentHelper::modify_damage_for_hit`, `damage_protection`) instead of picking Sharpness/Smite/... by identity.
  - Known differences: new datapack enchantments get network ids after the vanilla ones (vanilla sorts the whole registry; clients follow the server, so only the ids differ). Enchantments are frozen after startup like vanilla.
  - To check on a live server: a datapack with a new enchantment (enchant command, anvil, enchanting table, damage effect with an entity type requirement) and one that changes Sharpness.
- Done 2026-12-12 (c6fe4f0e7, local, cargo check + related tests): every enchantment value effect checks its requirements in vanilla's context (item: ammo/tool; entity: shooter, trident, fisher, killed mob; damage: knockback, Density, Breach, equipment drops). Found on the way: Breach multiplied instead of adding to the armor fraction; arrows applied Power/Punch at shooting (now on hit, from the weapon; saved base damage no longer includes Power, so arrows saved before keep a doubled Power once); mobs dropped equipment on any death (vanilla: player kill or preserved slot); Looting through processEquipmentDropChance (vanilla passes the attacker as the "victim" entity, kept); remove_binomial was all-or-nothing; infested blocks use #prevents_infested_spawns; ammo use from the intangible drawn arrow, not an Infinity check. Unbreaking runs through a requirement test that pumpkin-core installs into pumpkin-data (`enchantment_loader::set_item_requirement_test`); without it (pumpkin-data unit tests) the old armor split applies.
- Done 2026-12-12 fc98ef134: enchantments and their network registry are frozen after startup (`DatapackManager::freeze_enchantments`), /reload keeps them like vanilla; /fillbiome uses max_block_modifications.
  - Left from the 26.4 list on purpose: pre-26.4 fire sound, validation warnings, /place shape updates per chunk, old-save upscale borders, corner_constraint/trunk_width (unused by vanilla data).
- Pushed 2026-12-12 (up to f382d02cc): workspace clippy clean, workspace tests pass (core 1042), tester 3 runs: 2 pass, 1 vault activation timeout (flaky, unrelated area).
- Done 2026-12-12 (local, clippy for pumpkin-core + fishing/raid tests): the last three items of the 2026-11-30 audit backlog. The fishing rod finds its hook in any world and casts again when the hook is gone (vanilla clears `player.fishing` in `FishingHook.remove`; before, a hook lost to chunk unload or /kill took one extra click, and a hook left in another dimension could not be reeled in). Vanilla keeps a hook over a dimension change (cached owner, coordinate-only distance), so that stays. ITEM_INTERACT_START/FINISH were already sent. Raiders refresh the raid bar when hurt, before the damage (`Raider.hurtServer`, `raid::raider_hurt`); unloaded raiders already count their last health.
  - To check on a live server: the raid bar while hitting raiders, recasting after the hook's chunk unloads.
- Done 2026-12-12 (local, clippy core/command/config + datapack/command tests + check of pumpkin and wasm hosts): vanilla command execution queue (`command/frame.rs`): no nesting limit, vanilla quota costs and silent stop, re-entrant commands queued, macro parse check + 8-entry cache, execute if function as silent gamemaster, `function-permission-level`. Known difference: tasks queued at the running frame's own depth before a source's command could end up after the commands started from inside it (no vanilla command does that).
- Done 2026-12-12: commands started while a multi-source command runs now run before the next source's command (vanilla `ContinuationTask`, `run_queued_commands`); advancement reward functions at permission level 2 instead of the console's 4; enchantment `run_function` uses the server source at level 2 as the affected entity (it used the owner player's own permissions). Kept on purpose (stability, invisible to players, user rule 2026-12-12): datapack enchantments get network ids after the vanilla ones (vanilla sorts the registry by path then namespace, which would shift the compile-time vanilla ids that the code compares).
- Pushed 2026-12-12 (up to ba5539d6e): workspace clippy clean, workspace tests pass (core 1041), tester 3/3 pass. Not tried on a live server: function queue, re-entrant commands, macro checks, reward/enchantment function permissions.
- Next: pick from the 2.x lists in FORK_STATUS.md.

## 26.4 protocol follow-ups (branch chicodev11/mc-26-4)
- Commands: resource_key / resource_or_tag_key were removed in 26.4; they fall back to the 26.4 serializable ids. vec2/vec3 centerCorrect is always true. Config-phase commands are not sent (vanilla doesn't either).
- BlockTransformer optional sound lives in the registry entry; check the block_transformer registry handling if sounds are played server-side.

## 26.4 content follow-ups
- Frostbite: RangedAttackGoal intervals refreshed through `set_attack_intervals` (vanilla IntSupplier).
- `/environmentattribute` is dev-only in vanilla (DEBUG_ENABLED / IDE) — not ported.
