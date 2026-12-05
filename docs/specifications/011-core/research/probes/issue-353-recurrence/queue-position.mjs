// Throwaway probe for research/issue-353-recurrence.md. Reads only: a COPY of a Squeal store
// (store.sqlite), the run report.json files it points at, and a `git archive` of one Squawk commit.
// Starts no daemon and runs no test. For one gate of one slice it prints, for the direct readers of
// the change (Squawk's scripts/direct-importers.mjs rule), when each first ran after `--from`, how
// many files ran before it, and the counterfactual position if direct readers ran first.
//
// node queue-position.mjs --store <copy>/store.sqlite --tree <archive dir> --importers <direct-importers.mjs>
//   --worktree <squeal worktree id> --base <sha> --head <sha> --repo <git dir> --from <ISO> --gate <ISO>
import { DatabaseSync } from 'node:sqlite';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const { values: a } = parseArgs({ options: Object.fromEntries(
  ['store', 'tree', 'importers', 'worktree', 'base', 'head', 'repo', 'from', 'gate', 'to'].map(k => [k, { type: 'string' }])) });
const { directImporters } = await import(pathToFileURL(a.importers).href);
const git = (...args) => execFileSync('git', ['--git-dir', a.repo, ...args], { encoding: 'utf8', maxBuffer: 1 << 28 });
const mergeBase = git('merge-base', a.base, a.head).trim();
const changed = git('diff', '--name-only', '--no-renames', mergeBase, a.head).split('\n').filter(Boolean);
const tests = git('ls-tree', '-r', '--name-only', a.head).split('\n')
  .filter(p => /\.test\.(?:[cm]?[jt]s|tsx)$/.test(p) && !p.endsWith('.e2e.ts'));
const direct = new Set(directImporters(a.tree, tests, changed));

const db = new DatabaseSync(a.store, { readOnly: true });
const from = Date.parse(a.from), gate = Date.parse(a.gate), to = Date.parse(a.to ?? '2100-01-01');
const runs = db.prepare('select id, revision, test_files, log_dir, started_at, ended_at from runs where worktree_id = ? and started_at >= ? and started_at <= ? order by started_at').all(a.worktree, from, to);
const order = []; // one entry per file run, in start order
for (const r of runs) {
  let dur = {};
  try { for (const f of JSON.parse(readFileSync(`${r.log_dir}/report.json`, 'utf8')).report.fileDurations ?? []) dur[f.testFile.path] = f.durationMs; } catch {}
  const files = JSON.parse(r.test_files);
  for (const f of files) order.push({ path: f.path, start: r.started_at, end: r.ended_at, runFiles: files.length, ms: dur[f.path] ?? null, direct: direct.has(f.path) });
}
const firstRun = new Map();
order.forEach((x, i) => { if (!firstRun.has(x.path)) firstRun.set(x.path, { ...x, index: i }); });
const iso = t => new Date(t).toISOString().slice(11, 19);
const directRun = [...direct].map(p => firstRun.get(p)).filter(Boolean).sort((x, y) => x.index - y.index);
const byGate = directRun.filter(x => x.end && x.end <= gate);
const median = xs => xs.length ? xs[Math.floor(xs.length / 2)] : null;
const sum = xs => xs.reduce((s, x) => s + (x ?? 0), 0);
const transitiveBefore = x => order.slice(0, x.index).filter(y => !y.direct).length;
const lastDirect = directRun.at(-1);
const directMs = sum(directRun.map(x => x.ms)), allMs = sum(order.map(x => x.ms));
const filesPerMin = order.length / ((Math.max(...order.map(x => x.end ?? x.start)) - from) / 60000);
console.log(JSON.stringify({
  mergeBase: mergeBase.slice(0, 10), head: a.head.slice(0, 10), changed: changed.length, testFiles: tests.length, direct: direct.size,
  window: `${iso(from)}..${runs.length ? iso(Math.max(...runs.map(r => r.ended_at ?? r.started_at))) : '-'}`,
  filesRun: order.length, transitiveRun: order.filter(x => !x.direct).length, filesPerMinute: Math.round(filesPerMin),
  directRunInWindow: directRun.length, directNotRunInWindow: direct.size - directRun.length,
  directEndedByGate: byGate.length,
  // Runs of more than 4 files on this 4-CPU remote were named requests (squeal run tests) or edit tiers.
  directInRunsOver4Files: directRun.filter(x => x.runFiles > 4).length,
  directFirstStarts: directRun.slice(0, 8).map(x => `${iso(x.start)}/${x.runFiles}`),
  medianDirectStart: directRun.length ? iso(median(directRun).start) : null,
  lastDirectStart: lastDirect ? iso(lastDirect.start) : null,
  transitiveBeforeLastDirect: lastDirect ? transitiveBefore(lastDirect) : null,
  transitiveBeforeMedianDirect: directRun.length ? transitiveBefore(median(directRun)) : null,
  directSeconds: Math.round(directMs / 1000), allSeconds: Math.round(allMs / 1000),
  // Counterfactual: same tiers and throughput, direct readers first. Time to the last direct reader
  // scales with the files ahead of it: direct count instead of index of the last direct.
  counterfactualLastDirectMinutes: lastDirect ? +(directRun.length / filesPerMin).toFixed(1) : null,
  actualLastDirectMinutes: lastDirect ? +((lastDirect.end - from) / 60000).toFixed(1) : null,
  slowestAheadOfMedianDirect: directRun.length ? order.slice(0, median(directRun).index).filter(y => !y.direct && y.ms)
    .sort((x, y) => y.ms - x.ms).slice(0, 5).map(y => `${y.path.split('/').pop()} ${Math.round(y.ms / 1000)}s`) : [],
}, null, 1));
