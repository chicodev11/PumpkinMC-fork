// Finds where the Rust code may differ from vanilla without reading whole files.
//   node tools/vanilla-compare/compare.mjs scan <srcs> [path filter] [--top n] [--all]
//   node tools/vanilla-compare/compare.mjs absent <srcs>
//   node tools/vanilla-compare/compare.mjs gaps <srcs> <Class>...
//   node tools/vanilla-compare/compare.mjs show <srcs> <Class> <method>[,<method>...]
// <srcs> is the folder with the decompiled vanilla sources (FORK_TODO "26.4 port").
// Classes listed in checked.txt ("Class sha1-of-source") are skipped by scan until vanilla changes them;
//   the hashes are of the IntelliJ 2026.2 java-decompiler output (another decompiler gives other hashes).
//   node tools/vanilla-compare/compare.mjs done <srcs> <Class>... adds them.
import { readFileSync, readdirSync, writeFileSync, existsSync } from 'node:fs';
import { join, basename, dirname, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';

const here = dirname(fileURLToPath(import.meta.url));
const crates = join(here, '../../crates/pumpkin-core/src');
const ledger = join(here, 'checked.txt');

const files = (dir, ext) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile() && f.name.endsWith(ext))
    .map((f) => join(f.parentPath, f.name));
const snake = (s) =>
  s.replace(/([a-z0-9])([A-Z])/g, '$1_$2').replace(/([A-Z])([A-Z][a-z])/g, '$1_$2').toLowerCase();
const pascal = (s) => s.toLowerCase().replace(/(^|_)([a-z0-9])/g, (_, __, c) => c.toUpperCase());
const hash = (s) => createHash('sha1').update(s).digest('hex').slice(0, 12);
const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/// The text from `start` to the brace that closes the first one after it.
function block(text, start) {
  let depth = 0;
  for (let i = text.indexOf('{', start); i >= 0 && i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}' && --depth === 0) return text.slice(start, i + 1);
  }
  return '';
}

function javaMethods(text, name) {
  const re = new RegExp('^ +(?:[\\w<>\\[\\]@?,.]+ )+' + esc(name) + '\\([^;{]*\\{', 'gm');
  return [...text.matchAll(re)].map((m) => block(text, m.index));
}

function rustMethods(text, name) {
  const re = new RegExp('^ *(?:pub(?:\\([a-z]+\\))? )?(?:const |async )*fn ' + esc(name) + '\\b', 'gm');
  return [...text.matchAll(re)].map((m) => block(text, m.index));
}

const rust = [crates, join(here, '../../crates/pumpkin-inventory/src')].flatMap((d) => files(d, '.rs')).map((path) => ({ path, text: readFileSync(path, 'utf8') }));

/// Rust files for a vanilla class: named after it, defining it, or naming it in a comment.
function counterparts(cls) {
  const bare = cls.replace(/(Goal|Block|Item|Entity)$/, '');
  const names = new Set([snake(cls), snake(bare)]);
  const defines = new RegExp('\\b(?:struct|trait|enum) (?:' + esc(cls) + '|' + esc(bare) + ')(?:Goal|Block|Item|Entity)?\\b');
  const mentions = new RegExp('[`\\s(]' + esc(cls) + '[.`#]');
  // `bee.rs` and everything in `bee/`.
  const strong = rust.filter(
    (f) => names.has(basename(f.path, '.rs')) || names.has(basename(dirname(f.path))) || defines.test(f.text),
  );
  return [...new Set([...strong, ...rust.filter((f) => f.text.includes(cls) && mentions.test(f.text))])];
}

/// Methods whose content the fork takes from generated data or spells differently by design.
const BY_DATA =
  /^(create\w*Attributes|get\w*Sound|get(Ambient|Hurt|Death|Step|Swim|SwimSplash|Fall|Default\w*|Celebrate)\w*|getDefaultDimensions|defineSynchedData|registerGoals|addBehaviourGoals|onSyncedDataUpdated|codec|getBrain\w*|makeBrain|brainProvider|getActivities|init\w*Activity|getSoundSource|createNavigation|check\w*SpawnRules|getMaxSpawnClusterSize|playStepSound|animateTick|handleEntityEvent|get\w*Scale|get\w*Anim\w*|toString|hashCode|equals|getShape|createBlockStateDefinition|newBlockEntity|getTicker|requiresUpdateEveryTick|setFlags|clientTick|hurtClient|tickClient|spawnItemParticles|add\w*Particles?(AroundSelf)?|make\w*Particles?|update\w*(Animation\w*|Amount)|setupAnimationStates|get\w*LeashOffset|getQuadLeashOffsets|getPassengerAttachmentPoint|animation\w*|clampRotation|lerp\w*|shouldRender\w*|recreateFromPacket|getDimensions|isFood|getExperienceReward|getBaseExperienceReward|makeShapes|aiStep\$client)$/;
const RENAMED = {
  canUse: 'can_start', canContinueToUse: 'should_continue', isInterruptable: 'can_stop',
  addAdditionalSaveData: 'write_nbt', readAdditionalSaveData: 'read_nbt', finalizeSpawn: 'finalize_spawn',
  customServerAiStep: 'ai_step', aiStep: 'tick', mobInteract: 'interact', doHurtTarget: 'attack',
  hurtServer: 'damage', randomTick: 'random_tick', useWithoutItem: 'normal_use', useItemOn: 'use_with_item',
  neighborChanged: 'on_neighbor_update', updateShape: 'get_state_for_neighbor_update',
  getStateForPlacement: 'on_place', setPlacedBy: 'placed', canSurvive: 'can_place_at',
};
const METHOD = /^ +(?:(?:public|protected|private|static|final|default|synchronized|abstract) )+(?:<[^>]+> )?[\w<>\[\]?,. @]+? (\w+)\([^;{]*\{/gm;

const TRIVIAL = new Set(['0', '1', '2', '0.0', '1.0', '2.0', '0.5']);
// Pi and its fractions, as the decompiler writes them.
const number = (s) => String(Math.fround(Number(s.replace(/[FfDdLl_]/g, ''))));

/// What a port must contain: numbers, sounds, particles, game events, synced data and random calls.
function facts(java) {
  const methods = [...java.matchAll(METHOD)]
    .filter((m) => !BY_DATA.test(m[1]))
    .map((m) => [m[1], block(java, m.index)]);
  const body = methods.map(([, code]) => code).join('\n').replace(/"(?:[^"\\]|\\.)*"/g, '""');
  const out = new Map();
  const add = (k, v) => out.set(k, v);
  for (const [, n] of body.matchAll(/(?<![\w.$])(\d+(?:\.\d+)?(?:E-?\d+)?)[FDL]?\b/g))
    if (!TRIVIAL.has(n) && !/^3\.14/.test(n)) add('number ' + n, { number: number(n) });
  for (const [, kind, n] of body.matchAll(/\b(SoundEvents|ParticleTypes|GameEvent|MobEffects)\.([A-Z_0-9]+)/g))
    add(kind + '.' + n, { word: [(kind === 'SoundEvents' && soundIds.get(n)) || pascal(n), n] });
  for (const [m, code] of methods)
    // Accessors and framework methods are often inlined.
    if (code.split('\n').length > 5 && !/^\w+\$/.test(m))
      add('method ' + m, { word: [snake(m), m, RENAMED[m] ?? m], weak: true });
  return out;
}

function missing(java, texts) {
  const all = texts.join('\n');
  const numbers = new Set(
    [...all.matchAll(/(?<![\w.])(\d[\d_]*(?:\.\d[\d_]*)?(?:e-?\d+)?)(?:_?[fiu]\d+)?/g)].map(([, n]) => number(n)),
  );
  const result = [];
  for (const [label, f] of facts(java)) {
    const found = f.number ? numbers.has(f.number) || (events.has(f.number) && all.includes(events.get(f.number))) : f.word.some((w) => all.includes(w));
    if (!found) result.push({ label, weight: f.weak ? 1 : 3 });
  }
  return result;
}

/// Level event numbers are used by name.
const events = new Map();
for (const f of files(join(here, '../../crates/pumpkin-data/src'), 'world_event.rs'))
  for (const [, name, id] of readFileSync(f, 'utf8').matchAll(/\b([A-Z]\w+)\s*=\s*(\d+)/g)) events.set(id, name);

const readLedger = () =>
  new Map(
    (existsSync(ledger) ? readFileSync(ledger, 'utf8') : '')
      .split(/\r?\n/)
      .filter(Boolean)
      .map((l) => l.split(' ')),
  );

const [command, srcs, ...rest] = process.argv.slice(2);

/// Rust names its sounds after their id, which often differs from the Java constant.
const soundIds = new Map();
const soundRegistry = srcs && join(srcs, 'sounds/SoundEvents.java');
if (soundRegistry && existsSync(soundRegistry))
  for (const [, constant, id] of readFileSync(soundRegistry, 'utf8').matchAll(/ ([A-Z_0-9]+) = register\w*\((?:[^;"]*)"([^"]+)"/g))
    soundIds.set(constant, pascal(id.replaceAll('.', '_')));
const javaFiles = () => files(srcs, '.java');

if (command === 'scan') {
  const opt = (n) => (rest.includes(n) ? Number(rest[rest.indexOf(n) + 1]) : undefined);
  const top = opt('--top') ?? 30;
  const filter = rest[0]?.startsWith('--') ? '' : (rest[0] ?? '');
  const checked = readLedger();
  const rows = [];
  let skipped = 0;
  for (const path of javaFiles()) {
    const rel = relative(srcs, path).replaceAll('\\', '/');
    if (!rel.includes(filter)) continue;
    const cls = basename(path, '.java');
    const java = readFileSync(path, 'utf8');
    if (!rest.includes('--all') && checked.get(cls) === hash(java)) {
      skipped++;
      continue;
    }
    if (!/\bclass /.test(java)) continue;
    const found = counterparts(cls);
    const gaps = found.length ? missing(java, found.map((f) => f.text)) : [];
    const score = gaps.reduce((s, g) => s + g.weight, 0);
    if (!found.length || score) rows.push({ rel, score: found.length ? score : -1, gaps, files: found.length });
  }
  rows.sort((a, b) => b.score - a.score);
  for (const r of rows.filter((r) => r.score >= 0).slice(0, top))
    console.log(`${r.score}\t${r.rel}\t${r.gaps.sort((a, b) => b.weight - a.weight).slice(0, 12).map((g) => g.label.replace('method ', '')).join(', ')}`);
  const none = rows.filter((r) => r.score < 0);
  console.log(`${rows.length - none.length} classes with gaps, ${none.length} without a counterpart, ${skipped} checked`);
  if (rest.includes('--none')) console.log(none.map((r) => r.rel).join('\n'));
} else if (command === 'show') {
  const [cls, methods] = rest;
  const path = javaFiles().find((f) => basename(f, '.java') === cls);
  const java = readFileSync(path, 'utf8');
  const found = counterparts(cls);
  for (const m of methods.split(',')) {
    for (const code of javaMethods(java, m)) console.log(code);
    for (const f of found)
      for (const code of rustMethods(f.text, snake(m))) console.log(`// ${relative(crates, f.path)}\n${code}`);
  }
  console.log('// Rust files: ' + found.map((f) => relative(crates, f.path)).join(', '));
} else if (command === 'absent') {
  // Sounds, particles and level events of server code that occur nowhere in the Rust code.
  // Sounds that are data per entity type count too.
  const data = join(here, '../../crates/pumpkin-data/src/generated/entity_type.rs');
  const all = [...rust.map((f) => f.text), existsSync(data) ? readFileSync(data, 'utf8') : ''].join('\n');
  const words = new Set(all.match(/\w+/g));
  const lower = new Set([...words].map((w) => w.toLowerCase()));
  for (const path of javaFiles()) {
    const java = readFileSync(path, 'utf8');
    const out = [];
    for (const m of java.matchAll(METHOD)) {
      if (BY_DATA.test(m[1])) continue;
      const code = block(java, m.index);
      for (const [, kind, n] of code.matchAll(/\b(SoundEvents|ParticleTypes|GameEvent|MobEffects)\.([A-Z_0-9]+)/g))
        if (!lower.has(((kind === 'SoundEvents' && soundIds.get(n)) || pascal(n)).toLowerCase()) && !words.has(n))
          out.push(`${m[1]}:${n}`);
      for (const [, n] of code.matchAll(/levelEvent\([^;]*?\b(\d{4})\b/g))
        if (!words.has(events.get(n))) out.push(`${m[1]}:event ${n} ${events.get(n)}`);
    }
    if (out.length) console.log(relative(srcs, path).replaceAll('\\', '/') + '\t' + [...new Set(out)].join(', '));
  }
} else if (command === 'gaps') {
  // The gaps of one class, per vanilla method.
  for (const cls of rest) {
    const java = readFileSync(javaFiles().find((f) => basename(f, '.java') === cls), 'utf8');
    const found = counterparts(cls);
    const labels = missing(java, found.map((f) => f.text)).map((g) => g.label);
    console.log(`# ${cls}: ${found.map((f) => relative(crates, f.path).replaceAll('\\', '/')).join(', ')}`);
    for (const m of java.matchAll(METHOD)) {
      if (BY_DATA.test(m[1])) continue;
      const here = [...facts(block(java, m.index)).keys()].filter((l) => labels.includes(l));
      if (labels.includes('method ' + m[1])) here.unshift('(no such fn)');
      if (here.length) console.log(`  ${m[1]}: ${here.map((l) => l.replace('number ', '')).join(', ')}`);
    }
  }
} else if (command === 'done') {
  const checked = readLedger();
  const byName = new Map(javaFiles().map((f) => [basename(f, '.java'), f]));
  for (const cls of rest) checked.set(cls, hash(readFileSync(byName.get(cls), 'utf8')));
  writeFileSync(ledger, [...checked].sort().map((e) => e.join(' ')).join('\n') + '\n');
} else {
  console.log(readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(0, 7).join('\n'));
}
