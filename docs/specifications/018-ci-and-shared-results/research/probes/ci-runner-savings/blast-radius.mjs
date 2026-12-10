#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): "CI blast radius" of each source path from one
// `refs/squeal/<sha>` export (squeal-results/1, decompressed JSON): for every path in any test
// file's closure (static closure plus declared inputs plus observed reads), the CI seconds of the
// test files that would re-key when only that path changes, per project.
// Usage: node blast-radius.mjs <export.json> [top=25]
import { readFileSync } from "node:fs";

const [file, topArg = "25"] = process.argv.slice(2);
const d = JSON.parse(readFileSync(file, "utf8"));
const dur = new Map();
for (const r of d.results) if (r.kind === "file") dur.set(`${r.project}\0${r.testPath}`, (dur.get(`${r.project}\0${r.testPath}`) || 0) + (r.durationMs || 0));
const totals = {};
const reach = new Map(); // path -> {sec, files, byProject}
for (const t of d.testFiles) {
  const s = (dur.get(`${t.project}\0${t.path}`) || 0) / 1000;
  totals[t.project] = (totals[t.project] || 0) + s;
  const paths = new Set([...(t.closure?.paths || []), ...Object.values(t.observed || {}).flat().filter((x) => typeof x === "string")]);
  for (const p of paths) {
    const e = reach.get(p) || { sec: 0, files: 0, byProject: {} };
    e.sec += s; e.files++; e.byProject[t.project] = (e.byProject[t.project] || 0) + s;
    reach.set(p, e);
  }
}
const all = Object.values(totals).reduce((a, b) => a + b, 0);
const isTest = (p) => /\.(test|spec|e2e)\.[cm]?[jt]sx?$/.test(p) || /__snapshots__/.test(p);
const rows = [...reach.entries()].filter(([p]) => !isTest(p)).sort((a, b) => b[1].sec - a[1].sec);
const pct = (x, t) => Math.round((1000 * x) / t) / 10;
console.log(JSON.stringify({
  commit: d.header.commit, squealVersion: d.header.squealVersion, testFiles: d.testFiles.length,
  ciSecondsByProject: Object.fromEntries(Object.entries(totals).map(([k, v]) => [k, Math.round(v)])), ciSecondsAll: Math.round(all),
  closureSizeP50ByProject: Object.fromEntries(Object.keys(totals).map((p) => { const s = d.testFiles.filter((t) => t.project === p).map((t) => (t.closure?.paths || []).length).sort((a, b) => a - b); return [p, s[Math.floor(s.length / 2)]]; })),
  top: rows.slice(0, +topArg).map(([p, e]) => ({ path: p, files: e.files, sec: Math.round(e.sec), pctAll: pct(e.sec, all),
    pctByProject: Object.fromEntries(Object.entries(e.byProject).map(([k, v]) => [k, pct(v, totals[k])])) })),
  // How many non-test paths re-key more than half of a project's CI seconds.
  hubsOverHalf: Object.fromEntries(Object.keys(totals).map((k) => [k, rows.filter(([, e]) => (e.byProject[k] || 0) > totals[k] / 2).length])),
}, null, 1));
