#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): per run attempt, the sharded test jobs of one category:
// setup seconds per shard, test-step seconds per shard (first run only, in-job reruns apart),
// imbalance (longest shard's test step minus the mean) and in-job rerun seconds.
// Usage: node shards.mjs <dir> <repo-name> <jobNameRegex> <testStepRegex> [rerunStepRegex]
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { stepCategory, dropCopies } from "./categories.mjs";

const [dir, name, jobRe, testRe, rerunRe = "^$"] = process.argv.slice(2);
const runs = new Map(JSON.parse(readFileSync(join(dir, `${name}-runs.json`), "utf8")).map((r) => [r.id, r]));
const sec = (a, b) => (a && b ? Math.max(0, (Date.parse(b) - Date.parse(a)) / 1000) : 0);
const q = (xs, p) => { if (!xs.length) return null; const s = [...xs].sort((a, b) => a - b); return Math.round(s[Math.min(s.length - 1, Math.floor(p * s.length))]); };
const evKey = (r) => (r.event === "push" ? `push:${/^cand\//.test(r.head_branch) ? "cand/*" : r.head_branch}` : r.event);

const groups = {};
for (const l of readFileSync(join(dir, `${name}-jobs.jsonl`), "utf8").split("\n").filter(Boolean).map((x) => JSON.parse(x))) {
  const r = runs.get(l.run_id);
  const byAttempt = {};
  for (const j of dropCopies(l.jobs)) if (new RegExp(jobRe).test(j.name) && j.started_at && j.conclusion !== "skipped") (byAttempt[j.run_attempt] ??= []).push(j);
  for (const [a, jobs] of Object.entries(byAttempt)) {
    const shards = jobs.map((j) => {
      let setup = 0, test = 0, rerun = 0, rerunRan = false, rerunConclusion = null;
      for (const s of j.steps) {
        const d = sec(s.started_at, s.completed_at);
        if (new RegExp(rerunRe).test(s.name)) { rerun += d; if (s.conclusion && s.conclusion !== "skipped") { rerunRan = true; rerunConclusion = s.conclusion; } }
        else if (new RegExp(testRe).test(s.name)) test += d;
        else if (stepCategory(s) === "setup") setup += d;
      }
      return { setup, test, rerun, rerunRan, rerunConclusion, total: sec(j.started_at, j.completed_at), conclusion: j.conclusion };
    });
    const k = evKey(r);
    (groups[k] ??= []).push({ run: r.id, attempt: +a, conclusion: r.conclusion, shards });
  }
}
const out = {};
for (const [k, list] of Object.entries(groups)) {
  const full = list.filter((x) => x.shards.length >= 2 && x.shards.every((s) => s.conclusion === "success"));
  const imb = full.map((x) => { const t = x.shards.map((s) => s.test); const mean = t.reduce((a, b) => a + b, 0) / t.length; return Math.max(...t) - mean; });
  const maxT = full.map((x) => Math.max(...x.shards.map((s) => s.test)));
  const meanT = full.map((x) => x.shards.reduce((a, s) => a + s.test, 0) / x.shards.length);
  const setups = list.flatMap((x) => x.shards.map((s) => s.setup));
  const tests = list.flatMap((x) => x.shards.map((s) => s.test));
  const reruns = list.flatMap((x) => x.shards.filter((s) => s.rerunRan).map((s) => ({ run: x.run, s })));
  out[k] = {
    attempts: list.length, shardJobs: setups.length,
    setupP50s: q(setups, 0.5), setupP90s: q(setups, 0.9), setupSumMin: Math.round(setups.reduce((a, b) => a + b, 0) / 60),
    testStepP50s: q(tests, 0.5), testStepP10s: q(tests, 0.1), testStepSumMin: Math.round(tests.reduce((a, b) => a + b, 0) / 60),
    shardJobsWithTestStepUnder60s: tests.filter((t) => t < 60).length,
    allGreenAttempts: full.length, longestShardP50s: q(maxT, 0.5), meanShardP50s: q(meanT, 0.5), imbalanceP50s: q(imb, 0.5), imbalanceP90s: q(imb, 0.9),
    inJobReruns: reruns.length, inJobRerunsPassed: reruns.filter((x) => x.s.rerunConclusion === "success").length,
    inJobRerunSumMin: Math.round(reruns.reduce((a, x) => a + x.s.rerun, 0) / 60), inJobRerunP50s: q(reruns.map((x) => x.s.rerun), 0.5),
    runsWithInJobRerun: new Set(reruns.map((x) => x.run)).size,
  };
}
console.log(JSON.stringify(out, null, 1));
