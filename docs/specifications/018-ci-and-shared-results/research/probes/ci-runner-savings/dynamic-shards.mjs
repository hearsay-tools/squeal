#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): what a dynamic shard count would save on sharded test jobs.
// Per attempt with all N shards present: fixed cost per shard F = job seconds minus the test
// step's work, work = test-step seconds minus c (the test step of an empty shard: runner start and
// coverage), W = summed work. Dynamic count k = clamp(ceil(W / target), 1, N). Saved = (N - k) * mean F.
// Wall check: W / k + c against today's longest test step (k never raises the per-shard work above
// target, and target is at or under today's mean shard work, so wall does not grow when shards balance).
// Usage: node dynamic-shards.mjs <dir> <repo-name> <event> <jobNameRegex> <testStepRegex> <N> <c> <targetSec>
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { dropCopies } from "./categories.mjs";

const [dir, name, event, jobRe, testRe, nArg, cArg, targetArg] = process.argv.slice(2);
const N = +nArg, c = +cArg, target = +targetArg;
const runs = new Map(JSON.parse(readFileSync(join(dir, `${name}-runs.json`), "utf8")).map((r) => [r.id, r]));
const sec = (a, b) => (a && b ? Math.max(0, (Date.parse(b) - Date.parse(a)) / 1000) : 0);
const q = (xs, p) => { if (!xs.length) return null; const s = [...xs].sort((a, b) => a - b); return Math.round(s[Math.min(s.length - 1, Math.floor(p * s.length))]); };
let attempts = 0, savedSec = 0, totalSec = 0;
const ks = [], fixed = [], small = [];
for (const l of readFileSync(join(dir, `${name}-jobs.jsonl`), "utf8").split("\n").filter(Boolean).map((x) => JSON.parse(x))) {
  if (runs.get(l.run_id).event !== event) continue;
  const by = {};
  for (const j of dropCopies(l.jobs)) if (new RegExp(jobRe).test(j.name) && j.started_at && j.conclusion !== "skipped") (by[j.run_attempt] ??= []).push(j);
  for (const jobs of Object.values(by)) {
    if (jobs.length !== N) continue;
    attempts++;
    const sh = jobs.map((j) => { const t = j.steps.filter((s) => new RegExp(testRe).test(s.name)).reduce((a, s) => a + sec(s.started_at, s.completed_at), 0); const tot = sec(j.started_at, j.completed_at); return { tot, work: Math.max(0, t - c), F: tot - Math.max(0, t - c) }; });
    const W = sh.reduce((a, s) => a + s.work, 0);
    const Fm = sh.reduce((a, s) => a + s.F, 0) / N;
    const k = Math.min(N, Math.max(1, Math.ceil(W / target)));
    ks.push(k); fixed.push(Fm); if (k <= 2) small.push(W);
    savedSec += (N - k) * Fm; totalSec += sh.reduce((a, s) => a + s.tot, 0);
  }
}
const hist = {}; for (const k of ks) hist[k] = (hist[k] || 0) + 1;
console.log(JSON.stringify({ event, jobRe, attempts, fixedPerShardP50s: q(fixed, 0.5), shardCountHistogram: hist,
  jobMinToday: Math.round(totalSec / 60), jobMinSaved: Math.round(savedSec / 60), pctSaved: Math.round((1000 * savedSec) / totalSec) / 10 }, null, 1));
