// Throwaway replay helpers. GIT_DIR points at a blobless bare clone of hearsay-tools/squawk
// with refs/squeal/* fetched. Exports are cached as gz files beside it.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

export const GIT_DIR = process.env.SQ_GIT ?? 'squawk.git';
export const CACHE = process.env.SQ_EXPORTS ?? 'exports';
const git = (...a) => execFileSync('git', ['--git-dir', GIT_DIR, ...a], { encoding: 'utf8', maxBuffer: 1 << 28 });

const loaded = new Map();
export function exportAt(sha) {
  if (loaded.has(sha)) { const v = loaded.get(sha); loaded.delete(sha); loaded.set(sha, v); return v; }
  const f = path.join(CACHE, `${sha}.json.gz`);
  if (!fs.existsSync(f)) {
    fs.mkdirSync(CACHE, { recursive: true });
    const buf = execFileSync('git', ['--git-dir', GIT_DIR, 'cat-file', 'blob', `refs/squeal/${sha}:squeal-results.json.gz`], { maxBuffer: 1 << 28 });
    fs.writeFileSync(f, buf);
  }
  const j = JSON.parse(zlib.gunzipSync(fs.readFileSync(f)).toString('utf8'));
  const dur = new Map();
  for (const r of j.results) if (r.kind === 'file') dur.set(`${r.project}|${r.testPath}`, (dur.get(`${r.project}|${r.testPath}`) ?? 0) + (r.durationMs ?? 0));
  const files = new Map();
  for (const t of j.testFiles) {
    const id = `${t.project}|${t.path}`;
    files.set(id, { id, project: t.project, path: t.path, key: t.key, paths: t.closure.paths, runtime: t.keyParts?.runtime ?? '', ms: dur.get(id) ?? 0 });
  }
  const envs = new Map(j.environments.map((e) => [e.project, e.hash]));
  const out = { sha, header: j.header, files, envs };
  loaded.set(sha, out);
  while (loaded.size > Number(process.env.SQ_LRU ?? 3)) loaded.delete(loaded.keys().next().value);
  return out;
}

// Paths whose change moves a project's environment descriptor (installed dependencies,
// runner config, Node version, Squeal config). Conservative: any of them re-keys every file.
export const ENV_TRIGGER = /(^|\/)(package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml|\.npmrc|\.node-version|squeal\.config\.json|vitest\.(config|workspace)[^/]*|vite\.config[^/]*)$/;

export function changes(a, b) {
  if (a === b) return { changed: new Set(), listed: new Set(), env: [] };
  const out = git('diff', '--name-status', '--no-renames', '-z', a, b).split('\0').filter(Boolean);
  const changed = new Set(); const listed = new Set(); const env = [];
  for (let i = 0; i < out.length; i += 2) {
    const st = out[i]; const p = out[i + 1];
    changed.add(p);
    if (st === 'A' || st === 'D') { // a listing changes only when names are added or removed
      const parts = p.split('/');
      for (let k = 1; k <= parts.length - 1; k++) listed.add(parts.slice(0, k).join('/') + '/');
      listed.add('');
    }
    if (ENV_TRIGGER.test(p)) env.push(p);
  }
  return { changed, listed, env };
}

// A file re-keys when a closure path changed, a listed directory gained or lost a name
// (any depth is treated as a change: conservative for recursive listings), or an env trigger moved.
export function rekeys(file, ch) {
  if (ch.env.length) return 'env';
  for (const p of file.paths) {
    if (p.endsWith('/')) { if (ch.listed.has(p)) return 'listing'; }
    else if (ch.changed.has(p)) return 'path';
  }
  return null;
}

export function treeOf(commit) { return git('rev-parse', `${commit}^{tree}`).trim(); }
export function mergeTree(main, head) {
  // The tree GitHub's test merge would hold (refs/pull/N/merge), without conflicts.
  const isAnc = (() => { try { git('merge-base', '--is-ancestor', main, head); return true; } catch { return false; } })();
  if (isAnc) return { tree: treeOf(head), upToDate: true };
  const r = execFileSync('git', ['--git-dir', GIT_DIR, 'merge-tree', '--write-tree', '--no-messages', main, head], { encoding: 'utf8' }).split('\n')[0].trim();
  return { tree: r, upToDate: false };
}
export function gitOut(...a) { return git(...a); }
export const group = (project) => project === 'e2e' ? 'e2e' : /test:unit/.test(project) ? 'node:test' : 'vitest';
