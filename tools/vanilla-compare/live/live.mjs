// Records which vanilla methods a real server runs and sorts the classes without a known Rust
// counterpart by it, so the comparison starts with what matters in play.
//   node tools/vanilla-compare/live/live.mjs run <vanilla> [--bot]
//   node tools/vanilla-compare/live/live.mjs report <vanilla> <srcs>
//   node tools/vanilla-compare/live/live.mjs methods <vanilla> <Class>...
// <vanilla> is the unpacked server (../README.md), <srcs> the decompiled sources.
import { readFileSync, readdirSync, writeFileSync, existsSync, rmSync } from 'node:fs';
import { join, dirname, basename, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { compileAgent, startServer, need } from './server.mjs';
import * as scenario from './scenario.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '../../..');
const [command, vanilla, ...rest] = process.argv.slice(2);
const traceFile = (name) => join(vanilla, 'trace', name + '.txt');

const files = (dir, ext) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile() && f.name.endsWith(ext))
    .map((f) => join(f.parentPath, f.name));

/** class -> { loaded, play: Set, start: Set, never: Set } over every recorded run; inner classes count for their outer one. */
function readTraces() {
  const classes = new Map();
  for (const f of files(join(vanilla, 'trace'), '.txt'))
    for (const line of readFileSync(f, 'utf8').split('\n')) {
      const [phase, cls, method] = line.trim().split(' ');
      if (!method) continue;
      const outer = cls.replace('net/minecraft/', '').replace(/\$.*/, '');
      if (!classes.has(outer)) classes.set(outer, { play: new Set(), start: new Set(), never: new Set() });
      const c = classes.get(outer);
      const label = (cls.includes('$') ? cls.slice(cls.indexOf('$') + 1) + '.' : '') + method;
      if (phase & 2) c.play.add(label);
      else if (phase & 1) c.start.add(label);
      else c.never.add(label);
    }
  return classes;
}

if (command === 'run') {
  need(join(vanilla, 'lib'), 'unpack the server jar first (../README.md)');
  need(join(vanilla, 'reports/reports/registries.json'), 'write the vanilla reports first (../README.md)');
  const out = traceFile(rest.includes('--bot') ? 'player' : 'world');
  const dir = join(vanilla, 'run');
  const agent = compileAgent(join(here, 'MethodTrace.java'), join(vanilla, 'agent'));
  readdirSync(vanilla).includes('trace') || (await import('node:fs')).mkdirSync(join(vanilla, 'trace'));
  rmSync(out + '.play', { force: true });
  const server = await startServer({ vanilla, dir, jvmArgs: [`-javaagent:${agent}=${out}`] });
  console.log('server up');
  writeFileSync(out + '.play', '');
  try {
    const failed = await (rest.includes('--bot') ? scenario.player : scenario.world)(server.rcon, vanilla, (l) => console.log(l), server);
    console.log(`${failed.length} commands failed\n` + failed.slice(0, 40).join('\n'));
  } finally {
    console.log('server exit code', await server.stop());
    rmSync(out + '.play', { force: true });
    writeFileSync(join(dir, 'server.log'), server.log());
  }
  console.log(`${readTraces().size} classes traced`);
} else if (command === 'report') {
  const srcs = rest[0];
  const traced = readTraces();
  const rust = [join(root, 'crates'), join(root, 'tools/pumpkin-codegen')]
    .flatMap((d) => files(d, '.rs'))
    .filter((f) => !/[\\/](target|generated)[\\/]/.test(f))
    .map((path) => ({ path: relative(root, path).replaceAll('\\', '/'), text: readFileSync(path, 'utf8') }));
  const words = new Map();
  for (const f of rust) for (const w of new Set(f.text.match(/\w+/g))) words.has(w) ? words.get(w).push(f.path) : words.set(w, [f.path]);
  const stems = new Map(rust.map((f) => [basename(f.path, '.rs'), f.path]));
  const snake = (s) => s.replace(/([a-z0-9])([A-Z])/g, '$1_$2').replace(/([A-Z])([A-Z][a-z])/g, '$1_$2').toLowerCase();
  const checked = new Set(readFileSync(join(here, '../checked.txt'), 'utf8').split(/\r?\n/).map((l) => l.split(' ')[0]));
  // triage.txt: * stays within a folder, ** crosses folders.
  const escaped = (s) => s.replace(/[.+?^${}()|[\]\\]/g, '\\$&');
  const glob = (g) => new RegExp('^' + g.split('**').map((s) => s.split('*').map(escaped).join('[^/]*')).join('.*') + '$');
  const rules = readFileSync(join(here, '../triage.txt'), 'utf8').split(/\r?\n/).filter((l) => l && !l.startsWith('#'))
    .flatMap((l) => { const [kind, ...globs] = l.trim().split(/\s+/); return globs.map((g) => [kind, glob(g)]); });
  const kindOf = (rel) => rules.find(([, r]) => r.test(rel))?.[0] ?? 'keep';
  const lines = (path) => readFileSync(path, 'utf8').split('\n').filter((l) => /[;{]\s*$/.test(l) && !/^(import|package)\b/.test(l)).length;
  const groups = { missing: [], elsewhere: [], startup: [], idle: [], unloaded: [] };
  const skipped = { worldgen: [], data: [], internal: [] };
  const done = { count: 0, lines: 0 };
  for (const path of files(srcs, '.java')) {
    const rel = relative(srcs, path).replaceAll('\\', '/').slice(0, -5);
    const cls = basename(rel);
    if (cls === 'package-info') continue;
    if (checked.has(cls)) {
      if (kindOf(rel) !== 'keep') continue;
      done.count++;
      done.lines += lines(path);
      continue;
    }
    const t = traced.get(rel);
    // Constructors, static initialisers and accessors say little about behaviour.
    const real = (set) => [...set].filter((m) => !/<|^(?:.*\.)?(?:codec|type|toString|equals|hashCode|values|valueOf|lambda\$.*|access\$.*)$/.test(m));
    const bare = cls.replace(/(Goal|Block|Item|Entity|Command|Commands|Feature|Argument|Trigger|Predicate)$/, '');
    const found = [...new Set([...(words.get(cls) ?? []), stems.get(snake(cls)), stems.get(snake(bare))].filter(Boolean))];
    const row = { rel, play: t ? real(t.play) : [], found, lines: lines(path) };
    const kind = kindOf(rel);
    if (kind !== 'keep') {
      skipped[kind].push(row);
      continue;
    }
    if (!t) groups.unloaded.push(row);
    else if (row.play.length) groups[found.length ? 'elsewhere' : 'missing'].push(row);
    else (real(t.start).length ? groups.startup : groups.idle).push(row);
  }
  for (const g of Object.values(groups)) g.sort((a, b) => b.play.length - a.play.length);
  const list = (rows) => rows.map((r) => `- [ ] ${r.rel} (${r.play.length}): ${r.play.slice(0, 8).join(', ')}`).join('\n');
  const names = (rows) => {
    const by = new Map();
    for (const r of rows) by.set(dirname(r.rel), [...(by.get(dirname(r.rel)) ?? []), basename(r.rel)]);
    return [...by].sort().map(([d, c]) => `- **${d}** (${c.length}): ${c.sort().join(', ')}`).join('\n');
  };
  const table = [
    ['대조 완료 (checked.txt)', done.count, done.lines],
    ...[
      ['1. 플레이 중 실행, Rust 전체에서 이름을 못 찾음', groups.missing],
      ['2. 플레이 중 실행, Rust에 이름이 있음', groups.elsewhere],
      ['3. 서버 시작 때만 실행', groups.startup],
      ['4. 로드됐지만 의미 있는 메서드는 실행 안 됨', groups.idle],
      ['5. 로드되지 않음', groups.unloaded],
      ['6. 월드 생성 (생성된 청크로 비교)', skipped.worldgen],
      ['7. 데이터 (생성된 데이터에서 옴)', skipped.data],
      ['8. 내부 구현 (비교 안 함)', skipped.internal],
    ].map(([name, rows]) => [name, rows.length, rows.reduce((sum, r) => sum + r.lines, 0)]),
  ].map((row) => '| ' + row.join(' | ') + ' |').join('\n');
  const out = `# 실제로 실행되는 바닐라 코드 (live)

생성: \`node tools/vanilla-compare/live/live.mjs report <vanilla> <srcs>\`. 이미 대조한 클래스(checked.txt)는 뺐습니다.
바닐라 서버에서 시나리오를 돌리며 실행된 메서드를 기록한 결과입니다. 시나리오가 안 건드린 기능은 "실행 안 됨"으로 나오므로, 순서를 정하는 용도이고 필요 없다는 증거는 아닙니다.

직접 비교할 필요가 없는 클래스는 \`triage.txt\` 규칙으로 걸러 6-8에 따로 적었습니다. 줄 수는 \`;\`나 \`{\`로 끝나는 코드 줄만 센 것입니다.

| 구분 | 클래스 | 코드 줄 |
|---|---|---|
${table}

## 1. 플레이 중 실행, Rust 전체에서 이름을 못 찾음

괄호는 실행된 메서드 수, 뒤는 그중 일부입니다.

${list(groups.missing)}

## 2. 플레이 중 실행, Rust에 이름이 있음

${list(groups.elsewhere)}

## 3. 서버 시작 때만 실행

${names(groups.startup)}

## 4. 로드됐지만 의미 있는 메서드는 실행 안 됨

${names(groups.idle)}

## 5. 로드되지 않음

${names(groups.unloaded)}

## 6. 월드 생성

${names(skipped.worldgen)}

## 7. 데이터

${names(skipped.data)}

## 8. 내부 구현

${names(skipped.internal)}
`;
  writeFileSync(join(here, '../LIVE.md'), out);
  console.log(Object.entries({ ...groups, ...skipped }).map(([k, v]) => `${k} ${v.length}`).join(', '));
} else if (command === 'methods') {
  const traced = readTraces();
  for (const cls of rest)
    for (const [name, c] of traced)
      if (basename(name) === cls) console.log(`# ${name}\nplay: ${[...c.play].join(', ')}\nstart: ${[...c.start].join(', ')}\nnever: ${[...c.never].join(', ')}`);
} else {
  console.log(readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(2, 6).join('\n'));
}
