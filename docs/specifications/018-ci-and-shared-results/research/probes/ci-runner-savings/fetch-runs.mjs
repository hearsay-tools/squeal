#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): read-only fetch of GitHub Actions runs and
// their jobs (all attempts) for one repository over a time window.
// Usage: node fetch-runs.mjs <owner/repo> <fromISO> <toISO> <outDir> [jobsWorkflowId,...]
// Lists every run of every workflow (per workflow, one-day slices, under the 1000-result cap of a
// filtered query), then fetches jobs only for runs of the named workflow ids (all when none named).
// Writes <outDir>/<repo>-runs.json and <outDir>/<repo>-jobs.jsonl. Uses `gh api` (GET only).
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { writeFileSync, appendFileSync, existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const run = promisify(execFile);
const [repo, from, to, outDir, jobsFor] = process.argv.slice(2);
const jobsWorkflows = jobsFor ? new Set(jobsFor.split(",").map(Number)) : null;
const name = repo.split("/")[1];

async function gh(path) {
  for (let i = 0; i < 4; i++) {
    try {
      const { stdout } = await run("gh", ["api", path], { maxBuffer: 256 << 20 });
      return JSON.parse(stdout);
    } catch (e) {
      if (i === 3) throw e;
      await new Promise((r) => setTimeout(r, 2000 * (i + 1)));
    }
  }
}

async function listRuns() {
  const runs = new Map();
  const step = 24 * 3600 * 1000; // per workflow, one-day slices stay under the 1000-result cap
  const wf = await gh(`repos/${repo}/actions/workflows?per_page=100`);
  for (const w of wf.workflows)
  for (let t = Date.parse(from); t < Date.parse(to); t += step) {
    const a = new Date(t).toISOString().replace(".000", "");
    const b = new Date(Math.min(t + step, Date.parse(to)) - 1000).toISOString().replace(".000", "");
    for (let page = 1; page <= 10; page++) {
      const r = await gh(`repos/${repo}/actions/workflows/${w.id}/runs?created=${a}..${b}&per_page=100&page=${page}`);
      for (const x of r.workflow_runs) runs.set(x.id, x);
      if (r.workflow_runs.length < 100) break;
      if (page === 10) console.error(`slice ${a} hit 1000 runs`);
    }
  }
  return [...runs.values()];
}

const runsFile = join(outDir, `${name}-runs.json`);
let runs;
if (existsSync(runsFile)) runs = JSON.parse(readFileSync(runsFile, "utf8"));
else {
  runs = (await listRuns()).map((x) => ({
    id: x.id, workflow_id: x.workflow_id, name: x.name, path: x.path, event: x.event, head_branch: x.head_branch,
    head_sha: x.head_sha, status: x.status, conclusion: x.conclusion, run_attempt: x.run_attempt,
    created_at: x.created_at, run_started_at: x.run_started_at, updated_at: x.updated_at,
    pull_requests: (x.pull_requests || []).map((p) => p.number),
  }));
  writeFileSync(runsFile, JSON.stringify(runs));
}
console.error(`${repo}: ${runs.length} runs`);

const jobsFile = join(outDir, `${name}-jobs.jsonl`);
const done = new Set(existsSync(jobsFile)
  ? readFileSync(jobsFile, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l).run_id) : []);
const todo = runs.filter((r) => !done.has(r.id) && r.status === "completed" && (!jobsWorkflows || jobsWorkflows.has(r.workflow_id)));
let i = 0;
async function worker() {
  while (i < todo.length) {
    const r = todo[i++];
    let jobs = null;
    // A large job list can answer 502 at 100 per page: retry with smaller pages, then skip the run.
    for (const per of [100, 30]) {
      try {
        jobs = [];
        for (let page = 1; page <= 40; page++) {
          const j = await gh(`repos/${repo}/actions/runs/${r.id}/jobs?filter=all&per_page=${per}&page=${page}`);
          jobs.push(...j.jobs);
          if (j.jobs.length < per) break;
        }
        break;
      } catch { jobs = null; }
    }
    if (!jobs) { console.error(`run ${r.id}: jobs not fetched`); appendFileSync(jobsFile + ".failed", `${r.id}\n`); continue; }
    const slim = jobs.map((j) => ({
      id: j.id, name: j.name, run_attempt: j.run_attempt, status: j.status, conclusion: j.conclusion,
      created_at: j.created_at, started_at: j.started_at, completed_at: j.completed_at,
      labels: j.labels, runner_name: j.runner_name, runner_group_name: j.runner_group_name,
      steps: (j.steps || []).map((s) => ({ name: s.name, conclusion: s.conclusion, started_at: s.started_at, completed_at: s.completed_at })),
    }));
    appendFileSync(jobsFile, JSON.stringify({ run_id: r.id, jobs: slim }) + "\n");
  }
}
await Promise.all(Array.from({ length: 6 }, worker));
console.error(`${repo}: jobs fetched for ${todo.length} runs`);
