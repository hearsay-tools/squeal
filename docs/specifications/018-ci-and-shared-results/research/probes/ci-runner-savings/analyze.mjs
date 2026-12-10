#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): break down job-minutes and wall time of one repository's
// CI from fetch-runs.mjs output. Usage: node analyze.mjs <dir> <repo-name> [ciWorkflowName=CI]
// Prints JSON to stdout. Job-minutes are unrounded (completed_at - started_at of each job).
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { jobCategory, stepCategory, dropCopies } from "./categories.mjs";

const [dir, name, ciName = "CI"] = process.argv.slice(2);
const runs = JSON.parse(readFileSync(join(dir, `${name}-runs.json`), "utf8"));
const runById = new Map(runs.map((r) => [r.id, r]));
const jobLines = readFileSync(join(dir, `${name}-jobs.jsonl`), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));

const sec = (a, b) => (a && b ? Math.max(0, (Date.parse(b) - Date.parse(a)) / 1000) : 0);
const q = (xs, p) => { if (!xs.length) return null; const s = [...xs].sort((a, b) => a - b); return s[Math.min(s.length - 1, Math.floor(p * s.length))]; };
const r1 = (x) => Math.round(x * 10) / 10;
const min = (s) => r1(s / 60);

const out = { repo: name, window: { runs: runs.length } };

// 1. All workflows: runs and run-span seconds (attempt shown by the run; wall, not job-minutes).
const wf = {};
for (const r of runs) {
  const k = `${r.name} | ${r.event}`;
  wf[k] ??= { runs: 0, spanMin: 0 };
  wf[k].runs++;
  wf[k].spanMin += sec(r.run_started_at, r.updated_at) / 60;
}
out.workflows = Object.fromEntries(Object.entries(wf).sort((a, b) => b[1].spanMin - a[1].spanMin).map(([k, v]) => [k, { runs: v.runs, runSpanMin: r1(v.spanMin) }]));

// 2. Workflows with jobs fetched: job-minutes by workflow and event.
const jm = {};
const all = [];
for (const l of jobLines) {
  const r = runById.get(l.run_id);
  for (const j of dropCopies(l.jobs)) {
    const s = sec(j.started_at, j.completed_at);
    all.push({ r, j, s });
    const k = `${r.name} | ${r.event}`;
    jm[k] = (jm[k] || 0) + s;
  }
}
out.jobMinutesByWorkflowEvent = Object.fromEntries(Object.entries(jm).sort((a, b) => b[1] - a[1]).map(([k, v]) => [k, min(v)]));

// 3. CI workflow: by event x category, setup/work/post split, attempts > 1, failed/cancelled runs.
const ci = all.filter((x) => x.r.name === ciName);
const evKey = (r) => (r.event === "push" ? `push:${/^cand\//.test(r.head_branch) ? "cand/*" : r.head_branch}` : r.event);
const cat = {};
for (const { r, j, s } of ci) {
  const k = `${evKey(r)} | ${jobCategory(j.name)}`;
  cat[k] ??= { jobs: 0, min: 0, setup: 0, work: 0, rerunInJob: 0, artifacts: 0, post: 0, queueSec: [], laterAttemptMin: 0, inFailedRun: 0, inCancelledRun: 0 };
  const c = cat[k];
  c.jobs++; c.min += s / 60;
  for (const st of j.steps) {
    const d = sec(st.started_at, st.completed_at);
    const sc = stepCategory(st);
    if (sc === "setup") c.setup += d; else if (sc === "post") c.post += d; else if (sc === "artifacts") c.artifacts += d; else if (sc === "in-job-rerun") c.rerunInJob += d; else c.work += d;
  }
  if (j.started_at) c.queueSec.push(sec(j.created_at, j.started_at));
  if (j.run_attempt > 1) c.laterAttemptMin += s / 60;
  if (r.conclusion === "failure") c.inFailedRun += s / 60;
  if (r.conclusion === "cancelled") c.inCancelledRun += s / 60;
}
out.ciByEventCategory = Object.fromEntries(Object.entries(cat).sort().map(([k, c]) => [k, {
  jobs: c.jobs, jobMin: min(c.min * 60), setupMin: min(c.setup), workMin: min(c.work), inJobRerunMin: min(c.rerunInJob),
  artifactsMin: min(c.artifacts), postMin: min(c.post), queueP50s: q(c.queueSec, 0.5), queueP90s: q(c.queueSec, 0.9),
  laterAttemptMin: r1(c.laterAttemptMin), inFailedRunMin: r1(c.inFailedRun), inCancelledRunMin: r1(c.inCancelledRun),
}]));

// 4. CI wall time per run attempt (first job created to last job completed), by event and outcome.
const att = new Map();
for (const { r, j } of ci) {
  const k = `${r.id}#${j.run_attempt}`;
  if (!att.has(k)) att.set(k, { r, attempt: j.run_attempt, jobs: [] });
  att.get(k).jobs.push(j);
}
const wall = {};
for (const a of att.values()) {
  const created = a.jobs.map((j) => Date.parse(j.created_at)).filter(Boolean);
  const done = a.jobs.map((j) => Date.parse(j.completed_at)).filter(Boolean);
  if (!created.length || !done.length) continue;
  const failed = a.jobs.some((j) => j.conclusion === "failure");
  const cancelled = a.jobs.some((j) => j.conclusion === "cancelled");
  const outcome = failed ? "failure" : cancelled ? "cancelled" : "success";
  const k = `${evKey(a.r)} | attempt ${a.attempt > 1 ? ">1" : "1"} | ${outcome}`;
  (wall[k] ??= { s: [], jobMin: [] });
  wall[k].s.push((Math.max(...done) - Math.min(...created)) / 1000);
  wall[k].jobMin.push(a.jobs.reduce((t, j) => t + sec(j.started_at, j.completed_at), 0) / 60);
}
out.ciWallByEventAttemptOutcome = Object.fromEntries(Object.entries(wall).sort().map(([k, v]) => [k, {
  n: v.s.length, wallP50Min: min(q(v.s, 0.5)), wallP90Min: min(q(v.s, 0.9)), jobMinP50: r1(q(v.jobMin, 0.5)), jobMinSum: r1(v.jobMin.reduce((a, b) => a + b, 0)),
}]));
out._attempts = [...att.values()].map((a) => ({ run: a.r.id, event: evKey(a.r), branch: a.r.head_branch, sha: a.r.head_sha, prs: a.r.pull_requests, conclusion: a.r.conclusion, attempt: a.attempt, jobs: a.jobs }));
console.log(JSON.stringify(out, (k, v) => (k === "_attempts" ? undefined : v), 1));
