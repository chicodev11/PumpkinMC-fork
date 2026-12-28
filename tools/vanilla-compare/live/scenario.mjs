// What the traced vanilla server is made to do. More here means fewer methods wrongly listed as unused.
import { readFileSync, readdirSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { join, dirname, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sleep } from './server.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '../../..');
const datapack = join(root, 'assets/datapack/data/minecraft');

/** Answers that mean the scenario itself is wrong, not that there was nothing to do. */
const REFUSED = /^(Unknown|Incorrect|Expected|Invalid|Can't find)/;

const ids = (kind) =>
  readdirSync(join(datapack, kind), { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile() && f.name.endsWith('.json'))
    .map((f) => 'minecraft:' + relative(join(datapack, kind), join(f.parentPath, f.name)).replaceAll('\\', '/').slice(0, -5));

/** Runs without a player: blocks, entities, world generation, loot, commands. */
export async function world(rcon, vanilla, note) {
  const registries = JSON.parse(readFileSync(join(vanilla, 'reports/reports/registries.json'), 'utf8'));
  const entries = (r) => Object.keys(registries['minecraft:' + r].entries);
  const failed = [];
  const run = async (command) => {
    const answer = await rcon.send(command);
    if (REFUSED.test(answer)) failed.push(`${command} -> ${answer.slice(0, 120)}`);
    return answer;
  };
  const all = async (label, commands) => {
    for (const c of commands) await run(c);
    note(`${label}: ${commands.length} commands`);
  };
  /** Advances the game as fast as it goes. */
  const ticks = async (n) => {
    await run(`tick sprint ${n}`);
    const start = Date.now();
    // "tick query" names the sprint while it runs.
    while (/sprint/i.test(await rcon.send('tick query')) && Date.now() - start < 120000) await sleep(100);
  };

  await all('setup', ['forceload add 0 0 127 127', 'gamerule minecraft:send_command_feedback true', 'difficulty hard']);
  await all('platforms', [0, 32, 64].flatMap((x) => [`fill ${x} 199 0 ${x + 31} 199 95 minecraft:stone`, `fill ${x} 229 0 ${x + 31} 229 95 minecraft:grass_block`]));

  // Every block, on stone, with a neighbour change, random ticks and a redstone pulse.
  const spot = (i, y) => `${(i % 37) * 2} ${y} ${Math.floor(i / 37) * 2}`;
  const blocks = entries('block');
  await all('place blocks', blocks.map((b, i) => `setblock ${spot(i, 200)} ${b}`));
  await all('neighbours', blocks.flatMap((_, i) => [`setblock ${spot(i, 201)} minecraft:redstone_block keep`]));
  await run('gamerule minecraft:random_tick_speed 300');
  await ticks(200);
  await all('neighbours off', blocks.map((_, i) => `setblock ${spot(i, 201)} minecraft:water`));
  await ticks(100);
  await all('destroy blocks', blocks.map((_, i) => `setblock ${spot(i, 200)} minecraft:air destroy`));
  await run('gamerule minecraft:random_tick_speed 3');
  await run('fill 0 200 0 74 201 74 minecraft:air');
  await run('kill @e[type=minecraft:item]');

  // Every entity, left alone, hurt, under every effect, at night and in rain, then killed.
  const entities = entries('entity_type').filter((e) => !/player|fishing_bobber/.test(e));
  await run('time set night');
  await all('summon', entities.map((e, i) => `summon ${e} ${(i % 13) * 7 + 2} 231 ${Math.floor(i / 13) * 7 + 2}`));
  await ticks(600);
  await run('weather thunder');
  await all('babies and equipment', [
    'execute as @e run data merge entity @s {Age:-24000}',
    'item replace entity @e weapon.mainhand with minecraft:bow',
    'item replace entity @e armor.head with minecraft:diamond_helmet',
    'execute as @e run data merge entity @s {InLove:600}',
  ]);
  await ticks(300);
  await all('damage', entries('mob_effect').map((e) => `effect give @e ${e} 3 1`).concat(['execute as @e run damage @s 1 minecraft:generic', 'execute as @e run damage @s 1 minecraft:mob_attack by @n[type=minecraft:zombie]']));
  await ticks(300);
  await run('kill @e');
  await ticks(100);

  await all('loot', ids('loot_table').map((t) => `loot spawn 50 231 50 loot ${t}`));
  await run('kill @e');

  await all('features', ids('worldgen/feature').map((f, i) => `place feature ${f} ${(i % 12) * 9 + 5} 100 ${(Math.floor(i / 12) % 12) * 9 + 5}`));
  await all('structures', ids('worldgen/structure').map((s, i) => `place structure ${s} ${(i % 7) * 16 + 8} 80 ${Math.floor(i / 7) * 16 + 8}`));
  await ticks(100);

  for (const dimension of ['the_nether', 'the_end'])
    await all(dimension, [`execute in minecraft:${dimension} run forceload add 0 0 95 95`, `execute in minecraft:${dimension} run summon minecraft:enderman 8 90 8`]);
  await ticks(200);

  await all('commands', [
    'scoreboard objectives add t dummy', 'scoreboard players set a t 5', 'scoreboard players operation b t = a t', 'scoreboard objectives setdisplay sidebar t',
    'team add red', 'team join red a', 'team modify red color red', 'bossbar add minecraft:b "b"', 'bossbar set minecraft:b value 5',
    'data merge storage minecraft:s {a:1,b:[1,2]}', 'data get storage minecraft:s b[0]', 'data modify storage minecraft:s b append value 3',
    'worldborder set 1000', 'worldborder add 100 5', 'locate structure minecraft:village_plains', 'locate biome minecraft:desert', 'locate poi minecraft:meeting',
    'clone 0 199 0 10 199 10 20 210 20', 'fillbiome 0 200 0 15 215 15 minecraft:desert', 'random roll 1..10',
    'attribute @n minecraft:max_health get', 'tag @e add x', 'spreadplayers 50 50 2 20 false @e[limit=5]', 'particle minecraft:flame 0 200 0', 'playsound minecraft:block.stone.break master @a',
    'weather clear', 'time add 1000', 'list', 'seed', 'datapack list', 'version', 'help', 'whitelist list', 'banlist', 'save-all flush', 'reload',
  ]);
  await ticks(40);
  return failed;
}

/** The headless client of `pumpkin-tester` (LIVE_BOT mode). */
async function join_bot(port) {
  const exe = join(root, 'target/debug/pumpkin-tester' + (process.platform === 'win32' ? '.exe' : ''));
  const child = spawn(exe, [], { env: { ...process.env, LIVE_BOT: `127.0.0.1:${port}` }, stdio: ['pipe', 'pipe', 'inherit'] });
  let out = '';
  let gone = false;
  child.stdout.on('data', (d) => (out += d));
  child.on('exit', () => (gone = true));
  for (let i = 0; !out.includes('joined'); i++) {
    if (gone || i > 300) throw new Error('the bot did not join: ' + out);
    await sleep(100);
  }
  return { send: (line) => child.stdin.write(line + '\n'), output: () => out, gone: () => gone, quit: () => child.stdin.end('quit\n') };
}

/** Runs with a player: every item used, every menu, fights, food, sleep, riding, falling, death. */
export async function player(rcon, vanilla, note, server) {
  const registries = JSON.parse(readFileSync(join(vanilla, 'reports/reports/registries.json'), 'utf8'));
  const entries = (r) => Object.keys(registries['minecraft:' + r].entries);
  const failed = [];
  let bot = await join_bot(server.port);  const run = async (command) => {
    const answer = await rcon.send(command);
    if (REFUSED.test(answer)) failed.push(`${command} -> ${answer.slice(0, 120)}`);
    return answer;
  };
  // The game runs at 100 ticks a second here, so a pause of 25 ms is about two ticks.
  const act = async (...steps) => {
    for (const l of steps) {
      bot.send(l);
      await sleep(25);
    }
    if (bot.gone()) {
      // Vanilla refused something: say after what, and go on with a new connection.
      failed.push(`disconnected after "${steps.join('; ')}": ` + (server.log().match(/LiveBot lost connection: .*/g)?.at(-1) ?? '?'));
      if (failed.length > 60) throw new Error(failed.join('\n'));
      bot = await join_bot(server.port);
      await run('gamemode survival LiveBot');
      await run(home);
    }
  };
  const home = 'tp LiveBot 8.5 200 8.5 0 60';
  const heal = async () => {
    await run('effect clear LiveBot');
    await run('effect give LiveBot minecraft:instant_health 1 10');
    await run(home);
  };
  await run('forceload add 0 0 47 47');
  await run('fill 0 199 0 31 199 31 minecraft:grass_block');
  await run('op LiveBot');
  await run('gamerule minecraft:immediate_respawn true');
  await run('gamerule minecraft:keep_inventory true');
  await run(home);
  await run('tick rate 100');
  await sleep(1000);

  const items = entries('item').filter((i) => i !== 'minecraft:air');
  for (const [n, item] of items.entries()) {
    await run(`item replace entity LiveBot weapon.mainhand with ${item} 8`);
    await act('use 10 199 8', 'item', 'action 5', 'close');
    if (n % 40 === 0) {
      await run('fill 0 200 0 20 206 20 minecraft:air');
      await run('kill @e[type=!minecraft:player]');
      await heal();
    }
  }
  note(`items used: ${items.length}`);

  // Food and potions to the end, bows and crossbows drawn, in survival.
  await run('gamemode survival LiveBot');
  for (const item of ['apple', 'golden_apple', 'chorus_fruit', 'milk_bucket', 'honey_bottle', 'potion[potion_contents="minecraft:swiftness"]', 'suspicious_stew', 'ominous_bottle', 'bow', 'crossbow', 'trident', 'spyglass', 'shield', 'goat_horn', 'fishing_rod', 'ender_pearl', 'splash_potion', 'wind_charge', 'firework_rocket', 'iron_spear', 'brush', 'bundle', 'ice_ball']) {
    await run('effect give LiveBot minecraft:hunger 1 200');
    await run('give LiveBot minecraft:arrow 5');
    await run(`item replace entity LiveBot weapon.mainhand with minecraft:${item}`);
    await act('item');
    await sleep(700);
    await act('action 5', 'item', 'action 4', 'action 6', 'action 6');
    await heal();
  }

  // Every block with a menu: open, shift-click, pick up, put down, buttons, close.
  const menus = entries('block').filter((b) => /chest$|barrel|furnace|smoker|table|anvil|grindstone|loom|stonecutter|hopper|dispenser|dropper|crafter|beacon|brewing_stand|shulker_box|lectern|jukebox|enchanting/.test(b));
  for (const block of menus) {
    await run(`setblock 10 200 8 ${block}`);
    await run('item replace entity LiveBot hotbar.0 with minecraft:diamond_pickaxe[damage=10]');
    await run('item replace entity LiveBot hotbar.1 with minecraft:lapis_lazuli 10');
    await run('xp set LiveBot 30 levels');
    await act('slot 5', 'use 10 200 8', 'click 0 0 0', 'click 0 0 1', 'click 3 0 1', 'click 20 0 0', 'click 1 0 0', 'click 30 1 0', 'click 31 0 1', 'click 2 0 1', 'button 0', 'button 1', 'click 0 1 2', 'click 0 0 6', 'close', 'slot 0');
    await run('setblock 10 200 8 minecraft:air');
  }
  note(`menus: ${menus.length}`);

  // Digging with and without the right tool.
  for (const block of ['dirt', 'stone', 'diamond_ore', 'oak_log', 'glass', 'chest', 'bee_nest', 'ice', 'spawner', 'wheat[age=7]', 'infested_stone', 'suspicious_sand']) {
    await run(`setblock 10 200 8 minecraft:${block}`);
    await act('action 0 10 200 8');
    await sleep(500);
    await act('action 2 10 200 8');
  }

  // Every entity hit with a weapon, interacted with and left to react to a player.
  await run('item replace entity LiveBot weapon.mainhand with minecraft:diamond_sword[enchantments={"minecraft:sharpness":5,"minecraft:fire_aspect":2,"minecraft:looting":3,"minecraft:knockback":2}]');
  for (const armor of ['head with minecraft:diamond_helmet', 'chest with minecraft:diamond_chestplate[enchantments={"minecraft:thorns":3,"minecraft:protection":4}]', 'legs with minecraft:diamond_leggings', 'feet with minecraft:diamond_boots[enchantments={"minecraft:feather_falling":4}]'])
    await run(`item replace entity LiveBot armor.${armor}`);
  const entities = entries('entity_type').filter((e) => !/player|fishing_bobber|ender_dragon$/.test(e));
  for (const entity of entities) {
    await run(`summon ${entity} 9.5 200 9.5`);
    await sleep(60);
    await act('interact', 'interact 1', 'close', 'attack');
    await sleep(250);
    await act('attack', 'input 32', 'input 0');
    await run('kill @e[type=!minecraft:player]');
    await run('ride LiveBot dismount');
    await heal();
  }
  note(`entities met: ${entities.length}`);

  // Riding, sleeping, swimming, gliding, falling, portals, dying.
  await run('summon minecraft:horse 9.5 200 9.5 {Tame:true,equipment:{saddle:{id:"minecraft:saddle"}}}');
  await run('ride LiveBot mount @n[type=minecraft:horse]');
  await act('input 1', 'input 17', 'input 32', 'input 0');
  await run('ride LiveBot dismount');
  await run('kill @e[type=!minecraft:player]');
  await run('time set midnight');
  await run('setblock 10 200 8 minecraft:red_bed[part=head,facing=east]');
  await run('setblock 9 200 8 minecraft:red_bed[part=foot,facing=east]');
  await act('use 10 200 8');
  await sleep(1500);
  await run(home);
  await run('fill 0 200 0 20 203 20 minecraft:water');
  await sleep(1000);
  await run('fill 0 200 0 20 203 20 minecraft:air');
  for (const dimension of ['the_nether', 'the_end', 'overworld']) {
    await run(`execute in minecraft:${dimension} run tp LiveBot 8 120 8`);
    await sleep(2500);
  }
  await run(home);
  await run('setblock 8 200 8 minecraft:nether_portal');
  await sleep(1500);
  await run('execute in minecraft:overworld run ' + home);
  await run('fill 0 200 0 20 203 20 minecraft:air');

  // Left alone at night on the ground: natural spawns, hostile mobs, hunger.
  await run('time set night');
  await run('execute in minecraft:overworld run spreadplayers 100 100 1 30 false LiveBot');
  await sleep(20000);
  await run('place structure minecraft:village_plains 40 100 40');
  await run('execute positioned 40 100 40 run tp LiveBot @n[type=minecraft:villager]');
  await run('effect give LiveBot minecraft:bad_omen 100 2');
  await sleep(20000);
  await run('damage LiveBot 1000');
  await sleep(500);
  await act('client 0', 'client 1');
  await run('advancement grant LiveBot everything');
  await run('recipe take LiveBot *');
  await run('recipe give LiveBot *');
  await run('title LiveBot title "x"');
  await run('kick LiveBot');
  bot.quit();
  failed.push(...bot.output().split('\n').slice(1, 20).filter(Boolean));
  return failed;
}
