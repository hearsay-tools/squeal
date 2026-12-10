#!/usr/bin/env node
// Throwaway probe for research topic ci-select-command (spec 018). Not product code.
//
// Export-backed, stateless selection: which test files must run at a target tree,
// given a Squeal export (squeal-results/1, decoded JSON) of an earlier commit.
// Needs git and Node only: no node_modules, no daemon, no store.
//
//   node select.mjs --repo <clone> --export <export.json> --from <export commit>
//                   --to <commit or tree> [--project-globs <json>] [--json]
//
// Rule: a test file keeps the export's pass only when no path it is known to read
// changed between --from and --to. Everything else is selected, with a reason.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { matchesGlob } from 'node:path';

const arg = name => { const i = process.argv.indexOf(`--${name}`); return i < 0 ? undefined : process.argv[i + 1]; };
const repo = arg('repo'); const from = arg('from'); const to = arg('to');
const git = (...a) => execFileSync('git', ['-C', repo, ...a], { encoding: 'utf8', maxBuffer: 1 << 30 });
const t0 = performance.now();
const exp = JSON.parse(readFileSync(arg('export'), 'utf8'));
const tLoad = performance.now();

// The project's test-file globs. Squeal's export does not carry them today (finding Q1);
// the probe takes them from a file written by hand from the project's configs.
const projectGlobs = JSON.parse(readFileSync(arg('project-globs'), 'utf8'));

// 1. Changed paths, renames as delete plus add.
const changed = new Map();
const raw = git('diff-tree', '-r', '--no-renames', '--name-status', '-z', from, to).split('\0');
for (let i = 0; i + 1 < raw.length; i += 2) changed.set(raw[i + 1], raw[i]);
const added = [...changed].filter(([, s]) => s === 'A' || s === 'D').map(([p]) => p);

// 2. Test files present at --to, by the project's globs.
const treeFiles = git('ls-tree', '-r', '--name-only', '-z', to).split('\0').filter(Boolean);
const projectOf = path => Object.entries(projectGlobs).find(([, g]) => g.include.some(x => matchesGlob(path, x))
  && !(g.exclude ?? []).some(x => matchesGlob(path, x)))?.[0];
const universe = new Map();
for (const p of treeFiles) { const project = projectOf(p); if (project) universe.set(p, project); }

// 3. Whole-run triggers: anything that changes every key or the set of tests.
const GLOBAL = ['pnpm-lock.yaml', 'package-lock.json', 'yarn.lock', '.npmrc', 'pnpm-workspace.yaml', '.node-version', '.nvmrc'];
const configAt = rev => { try { return JSON.parse(git('show', `${rev}:squeal.config.json`)); } catch { return {}; } };
const cfgFrom = configAt(from); const cfgTo = configAt(to);
const strip = c => JSON.stringify({ ...c, inputs: undefined, coverage: undefined, lint: undefined, complexity: undefined });
const reasonsGlobal = [];
for (const p of changed.keys()) if (GLOBAL.some(g => matchesGlob(p, g))) reasonsGlobal.push(`dependency or toolchain input: ${p}`);
if (changed.has('squeal.config.json') && strip(cfgFrom) !== strip(cfgTo)) reasonsGlobal.push('squeal.config.json changed outside inputs');

// 4. Per project: environment files (runner config, setup, sequencer...) and start-up reads.
const projectWide = new Map();
for (const e of exp.environments) for (const [p] of e.descriptor.files ?? []) if (changed.has(p)) projectWide.set(e.project, `environment file ${p}`);
for (const s of exp.observedStartup ?? []) for (const p of s.paths) if (changed.has(p)) projectWide.set(s.project, `start-up read ${p}`);

// 5. Declared inputs at --to: a changed path that a row's glob matches selects the row's tests,
//    and a row that differs between the two configs selects its tests.
const rowsTo = Object.entries(cfgTo.inputs ?? {}); const rowsFrom = cfgFrom.inputs ?? {};
const declared = new Map();
for (const [testKey, globs] of rowsTo) {
  const hit = [...changed.keys()].find(p => globs.some(g => matchesGlob(p, g)));
  const edited = JSON.stringify(rowsFrom[testKey]) !== JSON.stringify(globs);
  if (!hit && !edited) continue;
  for (const t of universe.keys()) if (t === testKey || matchesGlob(t, testKey)) declared.set(t, hit ? `declared input ${hit}` : 'declared inputs row edited');
}

// 6. Per file: the export's closure plus observed reads; a listing entry `dir/` is hit by any add or delete under it.
const exported = new Map(exp.testFiles.map(f => [f.path, f]));
const duration = new Map(exp.results.filter(r => r.kind === 'file').map(r => [r.testPath, r.durationMs]));
// --static-only models the export-free mode: only static imports plus declared inputs
// (closure.paths), no observed reads, and a changed path that no closure, no environment
// file and no test glob accounts for selects everything (fail closed).
const staticOnly = process.argv.includes('--static-only');
const readsOf = f => staticOnly ? (f.closure?.paths ?? [])
  : [...(f.closure?.paths ?? []), ...(f.observed?.observed ?? []), ...(f.observed?.observedDirect ?? []), ...(f.observed?.observedModules ?? [])];
if (staticOnly && !reasonsGlobal.length) {
  const known = new Set(); const listings = [];
  for (const f of exp.testFiles) for (const p of readsOf(f)) p.endsWith('/') ? listings.push(p) : known.add(p);
  for (const e of exp.environments) for (const [p] of e.descriptor.files ?? []) known.add(p);
  const unmapped = [...changed.keys()].filter(p => !known.has(p) && !universe.has(p) && !exported.has(p)
    && !listings.some(l => p.startsWith(l)) && !rowsTo.some(([, g]) => g.some(x => matchesGlob(p, x))));
  if (unmapped.length) reasonsGlobal.push(`unmapped path ${unmapped[0]} (+${unmapped.length - 1} more)`);
}
const hitBy = f => {
  const paths = readsOf(f);
  for (const p of paths) {
    if (p.endsWith('/')) { const a = added.find(x => x.startsWith(p)); if (a) return `listing ${p} gained or lost ${a}`; }
    else if (changed.has(p)) return `reads ${p}`;
  }
  return undefined;
};

const files = [];
for (const [path, project] of universe) {
  const f = exported.get(path);
  let reason;
  if (reasonsGlobal.length) reason = reasonsGlobal[0];
  else if (projectWide.has(project)) reason = projectWide.get(project);
  else if (!f) reason = changed.get(path) === 'A' ? 'new test file' : 'no passing result in the export';
  else if (f.project !== project) reason = 'project changed';
  else reason = declared.get(path) ?? hitBy(f);
  files.push({ path, project, selected: Boolean(reason), reason: reason ?? null, estimatedMs: duration.get(path) ?? null });
}
const tEnd = performance.now();

const summary = {};
for (const f of files) {
  const s = summary[f.project] ??= { total: 0, selected: 0, selectedMs: 0, totalMs: 0, unknownMs: 0 };
  s.total++; s.totalMs += f.estimatedMs ?? 0;
  if (f.selected) { s.selected++; if (f.estimatedMs == null) s.unknownMs++; else s.selectedMs += f.estimatedMs; }
}
const reasons = {};
for (const f of files) if (f.selected) { const k = f.reason.replace(/ \S+.*$/, ''); reasons[k] = (reasons[k] ?? 0) + 1; }
const out = {
  from, to, changedPaths: changed.size, fullRun: reasonsGlobal.length > 0, globalReasons: reasonsGlobal,
  projectWide: Object.fromEntries(projectWide), summary, reasons,
  timingsMs: { loadExport: Math.round(tLoad - t0), select: Math.round(tEnd - tLoad) },
  files: process.argv.includes('--files') ? files : undefined,
};
console.log(JSON.stringify(out, null, process.argv.includes('--json') ? 0 : 2));
