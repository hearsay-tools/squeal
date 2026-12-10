#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): per merged commit, the share of non-E2E CI test seconds
// whose closure (one export's closures, taken as the closure at every commit) holds a changed path,
// and the changed path that alone reaches the most seconds (the "hub"). Approximation: closures of
// the newest export, no new files, no config or environment changes.
// Usage: node merge-blast.mjs <export.json> <commits.txt> <changes-dir>
import { readFileSync } from "node:fs";
import { join } from "node:path";

const [exp, commitsFile, changesDir] = process.argv.slice(2);
const d = JSON.parse(readFileSync(exp, "utf8"));
const dur = new Map();
for (const r of d.results) if (r.kind === "file") dur.set(`${r.project}\0${r.testPath}`, (r.durationMs || 0) / 1000);
const files = d.testFiles.filter((t) => t.project !== "e2e").map((t) => ({ s: dur.get(`${t.project}\0${t.path}`) || 0, paths: new Set([t.path, ...t.closure.paths]) }));
const total = files.reduce((a, f) => a + f.s, 0);
const reach = new Map();
for (const f of files) for (const p of f.paths) reach.set(p, (reach.get(p) || 0) + f.s);
const rows = [];
for (const [sha] of readFileSync(commitsFile, "utf8").split("\n").filter(Boolean).map((l) => l.split(" "))) {
  const ch = readFileSync(join(changesDir, `${sha}.txt`), "utf8").split("\n").filter(Boolean);
  const hit = files.filter((f) => ch.some((p) => f.paths.has(p))).reduce((a, f) => a + f.s, 0);
  const hub = ch.map((p) => [p, reach.get(p) || 0]).sort((a, b) => b[1] - a[1])[0] || [null, 0];
  rows.push({ sha: sha.slice(0, 8), pct: Math.round((100 * hit) / total), hub: hub[0], hubPct: Math.round((100 * hub[1]) / total) });
}
const buckets = { "0": 0, "1-10": 0, "11-50": 0, "51-90": 0, "91-100": 0 };
for (const r of rows) buckets[r.pct === 0 ? "0" : r.pct <= 10 ? "1-10" : r.pct <= 50 ? "11-50" : r.pct <= 90 ? "51-90" : "91-100"]++;
const big = rows.filter((r) => r.pct > 50);
const hubDirs = {};
for (const r of big) { const k = r.hub.replace(/\/[^/]+$/, "/*"); hubDirs[k] = (hubDirs[k] || 0) + 1; }
console.log(JSON.stringify({ commit: d.header.commit, ciSecondsNonE2e: Math.round(total), merges: rows.length,
  meanPctRekeyed: Math.round(rows.reduce((a, r) => a + r.pct, 0) / rows.length), buckets,
  over50pctHubFolders: Object.fromEntries(Object.entries(hubDirs).sort((a, b) => b[1] - a[1])),
  over50pctWhereHubAloneOver50: big.filter((r) => r.hubPct > 50).length }, null, 1));
