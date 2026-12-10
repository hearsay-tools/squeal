#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): CI push runs whose test-relevant tree (test-tree-ids.sh)
// equals that of an earlier run that passed: a full run on content CI had already passed.
// Usage: node same-tree-runs.mjs <dir> <repo-name> <tree-ids.txt>
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { dropCopies } from "./categories.mjs";

const [dir, name, idsFile] = process.argv.slice(2);
const ids = new Map(readFileSync(idsFile, "utf8").split("\n").filter(Boolean).map((l) => l.split(" ")));
const runs = JSON.parse(readFileSync(join(dir, `${name}-runs.json`), "utf8")).filter((r) => r.name === "CI" && r.event === "push").sort((a, b) => Date.parse(a.created_at) - Date.parse(b.created_at));
const jobs = new Map(readFileSync(join(dir, `${name}-jobs.jsonl`), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)).map((l) => [l.run_id, dropCopies(l.jobs)]));
const sec = (a, b) => (a && b ? Math.max(0, (Date.parse(b) - Date.parse(a)) / 1000) : 0);
const green = new Map(); // tree id -> first time a run on it completed green
const out = {};
for (const r of runs) {
  const id = ids.get(r.head_sha);
  const kind = r.head_branch === "main" ? "main" : "cand/*";
  const o = (out[kind] ??= { runs: 0, jobMin: 0, sameTreeAsEarlierGreen: 0, sameTreeJobMin: 0, exactShaAsEarlierGreen: 0 });
  const m = (jobs.get(r.id) || []).reduce((a, j) => a + sec(j.started_at, j.completed_at), 0) / 60;
  o.runs++; o.jobMin += m;
  const g = green.get(id);
  if (g && g.t < Date.parse(r.created_at)) { o.sameTreeAsEarlierGreen++; o.sameTreeJobMin += m; if (g.shas.has(r.head_sha)) o.exactShaAsEarlierGreen++; }
  if (r.conclusion === "success") { const e = green.get(id) || { t: Date.parse(r.updated_at), shas: new Set() }; e.shas.add(r.head_sha); green.set(id, e); }
}
for (const o of Object.values(out)) { o.jobMin = Math.round(o.jobMin); o.sameTreeJobMin = Math.round(o.sameTreeJobMin); }
console.log(JSON.stringify(out, null, 1));
