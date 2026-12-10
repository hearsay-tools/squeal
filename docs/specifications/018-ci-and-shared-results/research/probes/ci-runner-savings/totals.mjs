#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): CI job-minutes by job category (all events), setup share,
// runner labels, and the peak number of jobs running at once (1-minute buckets, all fetched workflows).
// Usage: node totals.mjs <dir> <repo-name>
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { jobCategory, stepCategory, dropCopies } from "./categories.mjs";

const [dir, name] = process.argv.slice(2);
const runs = new Map(JSON.parse(readFileSync(join(dir, `${name}-runs.json`), "utf8")).map((r) => [r.id, r]));
const sec = (a, b) => (a && b ? Math.max(0, (Date.parse(b) - Date.parse(a)) / 1000) : 0);
const cat = {}, labels = {}, buckets = new Map();
let total = 0, setup = 0;
for (const l of readFileSync(join(dir, `${name}-jobs.jsonl`), "utf8").split("\n").filter(Boolean).map((x) => JSON.parse(x))) {
  const r = runs.get(l.run_id);
  for (const j of dropCopies(l.jobs)) {
    const s = sec(j.started_at, j.completed_at);
    if (!s) continue;
    if (r.name === "CI") { cat[jobCategory(j.name)] = (cat[jobCategory(j.name)] || 0) + s / 60; total += s / 60; setup += j.steps.filter((x) => stepCategory(x) === "setup").reduce((a, x) => a + sec(x.started_at, x.completed_at), 0) / 60; }
    const lb = (j.labels || []).join(","); labels[lb] = (labels[lb] || 0) + s / 60;
    for (let t = Math.floor(Date.parse(j.started_at) / 60000); t <= Math.floor(Date.parse(j.completed_at) / 60000); t++) buckets.set(t, (buckets.get(t) || 0) + 1);
  }
}
const conc = [...buckets.values()].sort((a, b) => a - b);
console.log(JSON.stringify({ ciJobMin: Math.round(total), ciSetupMin: Math.round(setup),
  ciByCategory: Object.fromEntries(Object.entries(cat).sort((a, b) => b[1] - a[1]).map(([k, v]) => [k, `${Math.round(v)} (${Math.round((1000 * v) / total) / 10}%)`])),
  jobMinByLabels: Object.fromEntries(Object.entries(labels).map(([k, v]) => [k, Math.round(v)])),
  concurrentJobsP50: conc[Math.floor(conc.length / 2)], concurrentJobsP99: conc[Math.floor(conc.length * 0.99)], concurrentJobsMax: conc[conc.length - 1] }, null, 1));
