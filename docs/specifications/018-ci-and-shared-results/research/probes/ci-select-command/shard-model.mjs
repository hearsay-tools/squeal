#!/usr/bin/env node
// Throwaway probe (ci-select-command): job-minutes and wall time of shard plans for the
// Vitest unit projects of each replayed PR, from the export's per-file durations.
//   node shard-model.mjs <replay.jsonl> <work dir with exp-*.json> [tc-mode.json]
// Model (fitted on Squawk PR runs 48545714181 and 48395488926, finding Q3):
//   shard test step = RATIO * sum of the shard's file durations (4 workers, coverage on);
//   each job adds BOOT seconds (checkout, Node, pnpm install from cache, upload).
import { readFileSync } from 'node:fs';
const RATIO = 0.245, BOOT = 34, PLAN = 15, TARGET = 240, MAX = 8;
const UNIT = /^packages\/(cezar|web|contract|api-client)\/src\//;
const [replay, work] = process.argv.slice(2);
const lpt = (durs, n) => { const bins = Array(n).fill(0); for (const d of [...durs].sort((a, b) => b - a)) { let i = 0; for (let j = 1; j < n; j++) if (bins[j] < bins[i]) i = j; bins[i] += d; } return bins; };
const plan = (durs, n) => { if (!n) return { jobs: 0, jobMin: 0, wall: 0 }; const bins = lpt(durs, n).map(s => RATIO * s / 1000); return { jobs: n, jobMin: bins.reduce((a, b) => a + b + BOOT, 0) / 60, wall: Math.max(...bins) + BOOT }; };
const rows = []; const tot = { a: 0, b: 0, c: 0, wa: 0, wb: 0, wc: 0 };
for (const line of readFileSync(replay, 'utf8').trim().split('\n')) {
  const o = JSON.parse(line);
  const exp = JSON.parse(readFileSync(`${work}/exp-${o.exportCommit}.json`, 'utf8'));
  const dur = new Map(exp.results.filter(r => r.kind === 'file').map(r => [r.testPath, r.durationMs]));
  const known = [...dur].filter(([p]) => UNIT.test(p)).map(([, d]) => d).sort((a, b) => a - b);
  const p75 = known[Math.ceil(known.length * 0.75) - 1];
  const sel = o.selected.filter(p => UNIT.test(p)).map(p => dur.get(p) ?? p75); // unknown: the 75th percentile, as Squawk's sequencer does
  const all = known;
  const full = plan(all, MAX);                        // today on 8 of 11 PRs: full suite, 8 shards
  const fixed = plan(sel, sel.length ? MAX : 0);      // selection, still 8 shards
  const n = Math.min(MAX, Math.ceil(RATIO * sel.reduce((a, b) => a + b, 0) / 1000 / TARGET)) || (sel.length ? 1 : 0);
  const dyn = plan(sel, n); dyn.jobMin += PLAN / 60; dyn.wall += PLAN; // plus one plan job
  rows.push([o.pr, sel.length, full.jobMin.toFixed(1), fixed.jobMin.toFixed(1), `${dyn.jobs}:${dyn.jobMin.toFixed(1)}`, full.wall.toFixed(0), fixed.wall.toFixed(0), dyn.wall.toFixed(0)].join('\t'));
  tot.a += full.jobMin; tot.b += fixed.jobMin; tot.c += dyn.jobMin; tot.wa += full.wall; tot.wb += fixed.wall; tot.wc += dyn.wall;
}
console.log(['pr', 'selected', 'full 8 job-min', 'select 8 job-min', 'select dynamic n:job-min', 'full wall s', 'select 8 wall s', 'dynamic wall s'].join('\t'));
console.log(rows.join('\n'));
console.log(['total', '', tot.a.toFixed(0), tot.b.toFixed(0), tot.c.toFixed(0), (tot.wa / rows.length).toFixed(0), (tot.wb / rows.length).toFixed(0), (tot.wc / rows.length).toFixed(0)].join('\t'));
