// Throwaway: per-run numbers for question 1 from samples.jsonl, events.jsonl and edits.jsonl.
// Usage: node summarize-q1.mjs <run dir>...   prints one JSON line per run, then medians per arm.
import { readFileSync } from "node:fs";
import { basename } from "node:path";
const lines = (f) => readFileSync(f, "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l));
const median = (a) => { const s = [...a].sort((x, y) => x - y); const m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const runs = [];
for (const dir of process.argv.slice(2)) {
  const ev = Object.fromEntries(lines(`${dir}/events.jsonl`).map((e) => [e.ev, e.t]));
  const samples = lines(`${dir}/samples.jsonl`);
  const at = (t) => samples.filter((s) => s.t <= t).at(-1) ?? samples[0];
  const after = samples.filter((s) => s.t >= ev["clean-start"]);
  const wt0 = new Set(), all = new Set();
  for (const s of samples) for (const [pid, d] of Object.entries(s.daemons)) { all.add(pid); if (d.root.endsWith("/wt0")) wt0.add(pid); }
  const delta = (pids, a, b, f) => {
    const sa = at(a), sb = at(b); let sum = 0;
    for (const pid of pids) { const v1 = f(sb, pid); if (v1 === undefined) continue; sum += v1 - (f(sa, pid) ?? 0); }
    return +sum.toFixed(2);
  };
  const proc = (s, pid) => s.daemons[pid]?.cpu, main = (s, pid) => s.daemons[pid]?.main;
  const loc = (s, pid) => s.local[pid], rem = (s, pid) => s.remote[pid];
  const sharedPids = new Set(after.flatMap((s) => Object.keys(s.shared)));
  const shared = (s, pid) => s.shared[pid]?.cpu;
  const win = (a, b) => ({
    s: +((ev[b] - ev[a]) / 1000).toFixed(1),
    wt0Main: delta(wt0, ev[a], ev[b], main), wt0Proc: delta(wt0, ev[a], ev[b], proc), wt0LocalKids: delta(wt0, ev[a], ev[b], loc),
    allMain: delta(all, ev[a], ev[b], main), allProc: delta(all, ev[a], ev[b], proc), allLocalKids: delta(all, ev[a], ev[b], loc),
    storeProcs: delta(sharedPids, ev[a], ev[b], shared), remote: delta(all, ev[a], ev[b], rem),
  });
  const rssWt0 = after.filter((s) => s.t <= ev.end).map((s) => Object.entries(s.daemons).filter(([p]) => wt0.has(p)).reduce((n, [, d]) => n + d.rss, 0) / 1024).filter((x) => x > 0);
  const rssEdits = samples.filter((s) => s.t >= ev.edits && s.t <= ev.end).map((s) => Object.entries(s.daemons).filter(([p]) => wt0.has(p)).reduce((n, [, d]) => n + d.rss, 0) / 1024).filter((x) => x > 0);
  const edits = lines(`${dir}/edits.jsonl`);
  runs.push({
    run: basename(dir), arm: basename(dir).split("-")[0],
    start: win("clean-start", "settled"), edits: win("edits", "end"), all: win("clean-start", "end"),
    fill: win("fill", "clean-start"),
    rssPeakMiB: +Math.max(...rssWt0).toFixed(0), rssSteadyMiB: +median(rssEdits).toFixed(0),
    resultMs: Object.fromEntries(edits.map((e) => [e.edit, e.resultMs])), quietMs: Object.fromEntries(edits.map((e) => [e.edit, e.quietMs])),
    resultMedianMs: median(edits.map((e) => e.resultMs)), resultSumMs: edits.reduce((n, e) => n + e.resultMs, 0),
  });
}
for (const r of runs) console.log(JSON.stringify(r));
const flat = (o, p = "") => Object.entries(o).flatMap(([k, v]) => typeof v === "object" && v !== null ? flat(v, `${p}${k}.`) : typeof v === "number" ? [[`${p}${k}`, v]] : []);
for (const arm of [...new Set(runs.map((r) => r.arm))]) {
  const rs = runs.filter((r) => r.arm === arm && !r.run.endsWith("-p"));
  const keys = flat(rs[0]).map(([k]) => k);
  const out = {};
  for (const k of keys) { const v = rs.map((r) => Object.fromEntries(flat(r))[k]); out[k] = `${median(v)} (${Math.min(...v)}–${Math.max(...v)})`; }
  console.log(JSON.stringify({ arm, n: rs.length, ...out }, null, 1));
}
