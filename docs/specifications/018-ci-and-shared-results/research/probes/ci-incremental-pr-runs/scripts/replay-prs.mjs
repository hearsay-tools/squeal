// Replay multi-push PRs: push 1 against the nearest main export, pushes 2..K against the
// main export plus the previous completed push's export (carried forward: everything valid at its tree).
import fs from 'node:fs';
import { exportAt, changes, rekeys, mergeTree, gitOut, group, GIT_DIR } from './lib.mjs';
import { listTree, prefetch, resolver, reach, isCode } from './scan.mjs';
import { execFileSync } from 'node:child_process';
const fetched = new Set();
function ensure(oids) {
  const need = [...oids].filter((o) => !fetched.has(o));
  for (let i = 0; i < need.length; i += 800) execFileSync('git', ['--git-dir', GIT_DIR, '-c', 'fetch.negotiationAlgorithm=noop', 'fetch', '-q', '--no-tags', '--no-write-fetch-head', 'origin', ...need.slice(i, i + 800)]);
  for (const o of need) fetched.add(o);
  prefetch(oids);
}
const scanStats = { pushes: 0, filesGrown: 0, pathsAdded: 0 };

const sel = new Set(fs.readFileSync('data/selected.txt', 'utf8').trim().split(/\s+/).map(Number));
const prs = JSON.parse(fs.readFileSync('data/pushes.json', 'utf8')).filter((b) => sel.has(b.pr));
const refs = new Set(fs.readFileSync('ref-shas.txt', 'utf8').trim().split('\n'));
const fp = fs.readFileSync('main-fp-all.txt', 'utf8').trim().split('\n').map((l) => l.split(' ')[0]); // newest first
const land = new Map(fs.readFileSync('data/main-push-runs.jsonl', 'utf8').trim().split('\n').map(JSON.parse).filter((r) => r.head_branch === 'main').map((r) => [r.head_sha, Date.parse(r.created_at)]));
const failedFiles = fs.existsSync('data/failed-files.json') ? JSON.parse(fs.readFileSync('data/failed-files.json', 'utf8')) : {};
const TEST = /\.(test|spec|e2e)\.[cm]?[jt]sx?$|\.test\.(cjs|mjs)$/;

function mainAt(t) { for (const s of fp) { const l = land.get(s); if (l !== undefined && l <= t) return s; } return null; }
function refAtOrBefore(m) { const i = fp.indexOf(m); for (let k = i; k < fp.length; k++) if (refs.has(fp[k])) return { sha: fp[k], behind: k - i }; return null; }
const mergeBase = (a, b) => gitOut('merge-base', a, b).trim();

const rows = [];
for (const pr of prs) {
  let prev = null; // { tree, failed:Set, exportable }
  let prevBase = null;
  let k = 0;
  for (const push of pr.pushes) {
    k++;
    const first = push.runs[0];
    const t = Date.parse(first.created);
    const M = mainAt(t); if (!M) continue;
    const E = refAtOrBefore(M); if (!E) continue;
    const ex = exportAt(E.sha);
    const { tree, upToDate } = mergeTree(M, push.head);
    const chE = changes(E.sha, tree);
    const base = mergeBase(M, push.head);
    // test files at the tree: export's files minus deleted, plus added test files (no duration known)
    const deleted = new Set([...chE.changed].filter((p) => TEST.test(p)));
    const added = gitOut('diff', '--name-only', '--diff-filter=A', '--no-renames', E.sha, tree).split('\n').filter((p) => TEST.test(p));
    const prNew = new Set(gitOut('diff', '--name-only', '--diff-filter=A', '--no-renames', base, push.head).split('\n').filter(Boolean));
    let chP = null, scan = null;
    if (prev?.exportable) {
      chP = changes(prev.tree, tree);
      const files = listTree(prev.tree);
      ensure([...files].filter(([p]) => isCode(p)).map(([, o]) => o));
      const D = [...changes(E.sha, prev.tree).changed].filter((p) => files.has(p) && isCode(p));
      scan = { files, resolve: resolver(files), memo: new Map(), D: new Set(D) };
      scanStats.pushes++;
    }
    const acc = {};
    const add = (g, key, ms) => { acc[g] ??= {}; acc[g][key] = (acc[g][key] ?? 0) + 1; acc[g][key + 'S'] = (acc[g][key + 'S'] ?? 0) + ms / 1000; };
    const runMainIds = new Set();
    for (const f of ex.files.values()) {
      const g = group(f.project);
      add(g, 'all', f.ms);
      const reM = rekeys(f, chE);
      if (!reM) continue;
      runMainIds.add(f.id);
      add(g, 'runMain', f.ms);
      if (!chP) { add(g, 'runBothOpt', f.ms); add(g, 'runBothCons', f.ms); add(g, 'runBothScan', f.ms); continue; }
      const failedBefore = [...prev.failed].some((n) => f.path.endsWith('/' + n));
      const reP = failedBefore || rekeys(f, chP);
      if (reP) add(g, 'runBothOpt', f.ms);
      // closure at the previous push's tree: the main closure plus everything the PR-changed
      // files in it (or the test file itself) import there, transitively.
      let reS = reP;
      if (!reS) {
        const starts = [];
        for (const p of [f.path, ...f.paths]) if (scan.D.has(p)) starts.push(p);
        if (starts.length) {
          const grown = reach(starts, scan.files, scan.resolve, scan.memo);
          const have = new Set(f.paths); let added = 0;
          for (const p of grown) if (!have.has(p)) { added++; if (chP.changed.has(p)) reS = 'scan'; }
          if (added) { scanStats.filesGrown++; scanStats.pathsAdded += added; }
        }
      }
      if (reS) add(g, 'runBothScan', f.ms);
      // conservative: a file the PR touches may have gained imports the main closure lacks;
      // rerun it whenever the push changed any path the PR itself changed or added, or any code path.
      const anyCode = [...chP.changed].some((p) => !/\.md$/.test(p));
      if (reP || anyCode) add(g, 'runBothCons', f.ms);
    }
    for (const p of added) { const g = p.includes('/e2e/') ? 'e2e' : /^(scripts|\.github)\//.test(p) ? 'node:test' : 'vitest'; add(g, 'new', 0); }
    const isRebase = prevBase !== null && prevBase !== base;
    const runs = push.runs.map((r) => `${r.conclusion ?? '?'}${r.attempt > 1 ? '#' + r.attempt : ''}`).join('/');
    const complete = (str) => !/cancelled|none/.test(str) && str.split(',').filter(Boolean).reduce((s, x) => s + Number(x.split(':')[1]), 0) === 8;
    const completed = push.runs.some((r) => complete(r.vitest) && complete(r.browser));
    const vitestMin = push.runs.reduce((s, r) => s + r.vitestMin, 0), browserMin = push.runs.reduce((s, r) => s + r.browserMin, 0);
    rows.push({ pr: pr.pr, k, head: push.head.slice(0, 8), main: M.slice(0, 8), exp: E.sha.slice(0, 8), behind: E.behind, upToDate, rebase: isRebase, prevExport: !!chP, completed,
      env: chE.env.slice(0, 3), runs, attempts: push.runs.length, vitestMin: +vitestMin.toFixed(1), browserMin: +browserMin.toFixed(1), deleted: deleted.size, acc,
      deltaPrev: chP ? chP.changed.size : null, deltaPrevEnv: chP ? chP.env : null, failed: failedFiles[`${pr.pr}:${k}`] ?? [] });
    const failed = new Set(failedFiles[`${pr.pr}:${k}`] ?? []);
    if (completed) prev = { tree, failed, exportable: true };
    prevBase = base;
  }
}
fs.writeFileSync('results/replay-prs.json', JSON.stringify(rows, null, 1));
console.log('rows', rows.length, JSON.stringify(scanStats));
