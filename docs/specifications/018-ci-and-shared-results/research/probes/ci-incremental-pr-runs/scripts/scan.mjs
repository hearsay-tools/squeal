// Static import scan at a tree: enough to see the imports a PR adds that the main export's
// closures lack. Relative specifiers, workspace package names and the tsconfig aliases used here.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { GIT_DIR } from './lib.mjs';
const CODE = /\.(ts|tsx|mts|cts|js|mjs|cjs|jsx)$/;
const git = (...a) => execFileSync('git', ['--git-dir', GIT_DIR, ...a], { encoding: 'utf8', maxBuffer: 1 << 28 });
export function listTree(tree) {
  const m = new Map();
  for (const l of git('ls-tree', '-r', '-z', tree).split('\0')) { if (!l) continue; const [meta, p] = l.split('\t'); const oid = meta.split(' ')[2]; m.set(p, oid); }
  return m;
}
const textOf = new Map();
export function prefetch(oids) {
  const need = [...oids].filter((o) => !textOf.has(o));
  if (!need.length) return;
  const out = execFileSync('git', ['--git-dir', GIT_DIR, 'cat-file', '--batch'], { input: need.join('\n') + '\n', maxBuffer: 1 << 30 });
  let i = 0;
  while (i < out.length) {
    const nl = out.indexOf(10, i); const head = out.subarray(i, nl).toString(); const [oid, type, size] = head.split(' ');
    if (type === 'missing') { i = nl + 1; continue; }
    const n = Number(size); textOf.set(oid, out.subarray(nl + 1, nl + 1 + n).toString('utf8')); i = nl + 1 + n + 1;
  }
}
const RE = /(?:^|[\s;}])(?:import|export)\s[^'"`;]*?from\s*['"]([^'"]+)['"]|(?:^|[^\w.])import\s*['"]([^'"]+)['"]|import\(\s*['"]([^'"]+)['"]\s*\)|require\(\s*['"]([^'"]+)['"]\s*\)|vi\.mock\(\s*['"]([^'"]+)['"]/gm;
const ALIAS = [
  [/^@open-mercato\/cezar-contract(\/.*)?$/, (s) => 'packages/contract/src' + (s ?? '/index')],
  [/^@open-mercato\/cezar-api-client(\/.*)?$/, (s) => 'packages/api-client/src' + (s ?? '/index')],
  [/^@hearsay-tools\/squawk\/plugin(\/.*)?$/, (s) => 'packages/cezar/src/plugin' + (s ?? '/index')],
  [/^@wjarka\/cezarion\/app-type$/, () => 'packages/cezar/src/server/app-type'],
];
function candidates(base) {
  const b = base.replace(/\.(js|mjs|cjs|jsx)$/, '');
  return [base, b + '.ts', b + '.tsx', b + '.mts', b + '.cts', base.replace(/\.js$/, '.ts'), b + '.js', b + '.mjs', b + '.cjs', b + '/index.ts', b + '/index.tsx', b + '/index.js'];
}
export function resolver(files) {
  return (from, spec) => {
    let base = null;
    if (spec.startsWith('.')) base = path.posix.normalize(path.posix.join(path.posix.dirname(from), spec));
    else if (spec.startsWith('@/') && from.startsWith('packages/web/')) base = 'packages/web/src/' + spec.slice(2);
    else for (const [re, f] of ALIAS) { const m = re.exec(spec); if (m) { base = f(m[1]); break; } }
    if (base === null) return null;
    base = base.split('?')[0];
    for (const c of candidates(base)) if (files.has(c)) return c;
    return null;
  };
}
export function importsOf(p, files, resolve) {
  const oid = files.get(p); if (!oid || !CODE.test(p)) return [];
  const t = textOf.get(oid); if (t === undefined) return [];
  const out = new Set();
  for (const m of t.matchAll(RE)) {
    if (m[1] !== undefined && /^[\s;}]*(import|export)\s+type[\s{]/.test(m[0])) continue; // type-only: elided before Vite sees it
    const s = m[1] ?? m[2] ?? m[3] ?? m[4] ?? m[5]; const r = resolve(p, s); if (r) out.add(r);
  }
  return [...out];
}
// Transitive reach from a start set at one tree, memo per call site.
export function reach(starts, files, resolve, memo) {
  const seen = new Set(); const stack = [...starts];
  while (stack.length) {
    const p = stack.pop(); if (seen.has(p)) continue; seen.add(p);
    let im = memo.get(p); if (!im) { im = importsOf(p, files, resolve); memo.set(p, im); }
    for (const q of im) if (!seen.has(q)) stack.push(q);
  }
  return seen;
}
export const isCode = (p) => CODE.test(p);
