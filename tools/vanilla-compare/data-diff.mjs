// Compares the data files of the vanilla server jar with ours, by meaning (key order is ignored).
// node tools/vanilla-compare/data-diff.mjs <unpacked data/minecraft> assets/datapack/data/minecraft
import fs from 'node:fs';
import path from 'node:path';

const [vanilla, ours] = process.argv.slice(2);
const walk = (dir, prefix = '') =>
  fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory()
      ? walk(path.join(dir, entry.name), prefix + entry.name + '/')
      : [prefix + entry.name]);
const sorted = (value) => {
  if (Array.isArray(value)) return value.map(sorted);
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, sorted(value[key])]));
  }
  return value;
};
const same = (file) => {
  const [a, b] = [vanilla, ours].map((root) => fs.readFileSync(path.join(root, file)));
  if (a.equals(b)) return true;
  return file.endsWith('.json')
    && JSON.stringify(sorted(JSON.parse(a))) === JSON.stringify(sorted(JSON.parse(b)));
};

const a = new Set(walk(vanilla));
const b = new Set(walk(ours));
const report = {
  missing: [...a].filter((file) => !b.has(file)),
  extra: [...b].filter((file) => !a.has(file)),
  different: [...a].filter((file) => b.has(file) && !same(file)),
};
for (const [name, files] of Object.entries(report)) {
  console.log(name, files.length);
  for (const file of files.slice(0, 50)) console.log('  ' + file);
}
