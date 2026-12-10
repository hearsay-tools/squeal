#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): per CI run attempt of one event, which job categories
// failed, and the E2E minutes spent in attempts where a cheaper job (Vitest, node:test, build,
// typecheck/lint gates) failed. "After" = E2E job seconds past the first cheaper job's failure
// time, what cancelling E2E on that failure would have saved (no wait added to green runs).
// "Gated" = all E2E minutes of those attempts, what running E2E only after the cheaper jobs passed
// would have saved; its cost is the wait it adds to every green attempt (cheaper jobs' span).
// Usage: node fail-fast.mjs <dir> <repo-name> <event> [ciName=CI]
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { jobCategory, dropCopies } from "./categories.mjs";

const [dir, name, event, ciName = "CI"] = process.argv.slice(2);
const runs = new Map(JSON.parse(readFileSync(join(dir, `${name}-runs.json`), "utf8")).map((r) => [r.id, r]));
const sec = (a, b) => (a && b ? Math.max(0, (Date.parse(b) - Date.parse(a)) / 1000) : 0);
const q = (xs, p) => { if (!xs.length) return null; const s = [...xs].sort((a, b) => a - b); return Math.round(s[Math.min(s.length - 1, Math.floor(p * s.length))]); };
const cheap = new Set(["vitest", "node-test", "build", "typecheck-lint-gates"]);
const failCombos = {};
let attempts = 0, failedCheap = 0, e2eMin = 0, e2eAfterMin = 0, e2eMinAll = 0, e2ePassedInFailedCheap = 0;
const greenExtraWait = [];
for (const l of readFileSync(join(dir, `${name}-jobs.jsonl`), "utf8").split("\n").filter(Boolean).map((x) => JSON.parse(x))) {
  const r = runs.get(l.run_id);
  if (r.name !== ciName || r.event !== event) continue;
  const by = {};
  for (const j of dropCopies(l.jobs)) (by[j.run_attempt] ??= []).push(j);
  for (const jobs of Object.values(by)) {
    attempts++;
    const e2e = jobs.filter((j) => jobCategory(j.name) === "e2e-browser" && j.started_at);
    const e2eSec = e2e.reduce((a, j) => a + sec(j.started_at, j.completed_at), 0);
    e2eMinAll += e2eSec / 60;
    const failed = jobs.filter((j) => j.conclusion === "failure");
    const cats = [...new Set(failed.map((j) => jobCategory(j.name)))].sort();
    failCombos[cats.join("+") || "(none)"] = (failCombos[cats.join("+") || "(none)"] || 0) + 1;
    const cheapFails = failed.filter((j) => cheap.has(jobCategory(j.name)));
    const cheapJobs = jobs.filter((j) => cheap.has(jobCategory(j.name)) && j.started_at);
    if (cheapFails.length) {
      failedCheap++;
      e2eMin += e2eSec / 60;
      const t = Math.min(...cheapFails.map((j) => Date.parse(j.completed_at)));
      e2eAfterMin += e2e.reduce((a, j) => a + Math.max(0, (Date.parse(j.completed_at) - Math.max(t, Date.parse(j.started_at))) / 1000), 0) / 60;
      if (e2e.length && e2e.every((j) => j.conclusion === "success")) e2ePassedInFailedCheap++;
    } else if (e2e.length && !failed.length) {
      // Green attempt: gating E2E behind the cheaper jobs delays it by their span past E2E's start.
      const cheapEnd = Math.max(...cheapJobs.filter((j) => jobCategory(j.name) !== "typecheck-lint-gates" || true).map((j) => Date.parse(j.completed_at)));
      const e2eStart = Math.min(...e2e.map((j) => Date.parse(j.started_at)));
      greenExtraWait.push((cheapEnd - e2eStart) / 1000);
    }
  }
}
console.log(JSON.stringify({
  event, attempts, failedCombos: Object.fromEntries(Object.entries(failCombos).sort((a, b) => b[1] - a[1])),
  attemptsWithCheaperJobFailed: failedCheap, e2eMinAllAttempts: Math.round(e2eMinAll),
  e2eMinInThoseAttempts: Math.round(e2eMin), e2eMinAfterFirstCheaperFailure: Math.round(e2eAfterMin),
  e2eAllPassedInThoseAttempts: e2ePassedInFailedCheap,
  gatingAddsToGreenAttemptsP50s: q(greenExtraWait, 0.5), gatingAddsP90s: q(greenExtraWait, 0.9), greenAttempts: greenExtraWait.length,
}, null, 1));
