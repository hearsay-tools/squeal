// Compare the path model's "unchanged" with real key equality between consecutive main exports.
import fs from 'node:fs';
import { exportAt, changes, rekeys, group } from './lib.mjs';
const refs = new Set(fs.readFileSync('ref-shas.txt', 'utf8').trim().split('\n'));
const fp = fs.readFileSync('main-fp-all.txt', 'utf8').trim().split('\n').map((l) => l.split(' ')[0]).filter((s) => refs.has(s)).reverse();
const pairs = []; const step = Number(process.argv[2] ?? 1);
for (let i = 0; i + step < fp.length; i += step) pairs.push([fp[i], fp[i + step]]);
const tot = {};
const bump = (g, k, ms) => { tot[g] ??= {}; tot[g][k] = (tot[g][k] ?? 0) + 1; tot[g][k + 'Ms'] = (tot[g][k + 'Ms'] ?? 0) + ms; };
const examples = [];
for (const [a, b] of pairs) {
  const A = exportAt(a), B = exportAt(b);
  const ch = changes(a, b);
  for (const [id, fa] of A.files) {
    const fb = B.files.get(id); if (!fb) continue;
    const g = group(fa.project);
    const model = rekeys(fa, ch) ? 'moved' : 'same';
    const real = fa.key === fb.key ? 'same' : 'moved';
    bump(g, `${model}/${real}`, fb.ms);
    if (model === 'same' && real === 'moved' && examples.length < 40) {
      const pa = new Set(fa.paths), pb = new Set(fb.paths);
      examples.push({ a: a.slice(0, 8), b: b.slice(0, 8), id, onlyA: fa.paths.filter((p) => !pb.has(p)).slice(0, 4), onlyB: fb.paths.filter((p) => !pa.has(p)).slice(0, 4), envA: A.envs.get(fa.project) === B.envs.get(fa.project), rt: fa.runtime === fb.runtime });
    }
  }
}
console.log(JSON.stringify({ pairs: pairs.length, step, tot }, null, 1));
fs.writeFileSync(`results/validate-step${step}-examples.json`, JSON.stringify(examples, null, 1));
