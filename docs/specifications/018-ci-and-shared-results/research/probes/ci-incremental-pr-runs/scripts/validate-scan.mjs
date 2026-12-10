// Scanner reach from a test file at an export's commit vs that file's exported closure.
import { exportAt, gitOut, GIT_DIR } from './lib.mjs';
import { listTree, prefetch, resolver, reach, isCode } from './scan.mjs';
import { execFileSync } from 'node:child_process';
const sha = process.argv[2];
const ex = exportAt(sha);
const files = listTree(sha);
const oids = [...files].filter(([p]) => isCode(p)).map(([, o]) => o);
for (let i = 0; i < oids.length; i += 800) execFileSync('git', ['--git-dir', GIT_DIR, '-c', 'fetch.negotiationAlgorithm=noop', 'fetch', '-q', '--no-tags', '--no-write-fetch-head', 'origin', ...oids.slice(i, i + 800)]);
prefetch(oids);
const resolve = resolver(files); const memo = new Map();
let extra = 0, missing = 0, n = 0, reached = 0, closureCode = 0; const ex1 = {};
for (const f of ex.files.values()) {
  if (f.project === 'e2e') continue;
  n++;
  const r = reach([f.path], files, resolve, memo); const c = new Set(f.paths);
  reached += r.size; closureCode += f.paths.filter(isCode).length;
  for (const p of r) if (!c.has(p)) { extra++; const k = p.split('/').slice(0, 4).join('/'); ex1[k] = (ex1[k] ?? 0) + 1; }
  for (const p of f.paths) if (isCode(p) && !r.has(p)) missing++;
}
console.log({ files: n, reachedAvg: (reached / n).toFixed(1), closureCodeAvg: (closureCode / n).toFixed(1), extraAvg: (extra / n).toFixed(1), closureCodeNotReachedAvg: (missing / n).toFixed(1) });
console.log(Object.entries(ex1).sort((a, b) => b[1] - a[1]).slice(0, 8));
