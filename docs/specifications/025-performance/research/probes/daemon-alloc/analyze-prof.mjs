// Throwaway (../daemon-busy/analyze-prof.mjs with variant bundle names that hold "+"; from ../watcher-cpu/analyze-prof.mjs, plus a time window: --from/--to in ms after the profile's start): splits a daemon main-thread .cpuprofile by step. Each sample goes to the step of
// its leaf-most frame in a non-generic source module (modules from the bundle's "// src/..." markers).
// Usage: node analyze-prof.mjs <profile.cpuprofile> <bundle squeal.mjs> [--json] [--from <ms>] [--to <ms>]
import { readFileSync } from "node:fs";
const argv = process.argv.slice(2);
const opt = (name) => { const i = argv.indexOf(name); return i < 0 ? null : Number(argv[i + 1]); };
const [file, bundle] = argv; const flag = argv.includes("--json") ? "--json" : null;
const from = opt("--from") ?? -Infinity, to = opt("--to") ?? Infinity;
const prof = JSON.parse(readFileSync(file, "utf8"));
const marks = [];
readFileSync(bundle, "utf8").split("\n").forEach((l, i) => { const m = /^\/\/ ((?:src|node_modules)\/\S+)$/.exec(l); if (m) marks.push([i, m[1]]); });
const moduleAt = (line) => { let lo = 0, hi = marks.length - 1, best = null; while (lo <= hi) { const mid = (lo + hi) >> 1; if (marks[mid][0] <= line) { best = marks[mid][1]; lo = mid + 1; } else hi = mid - 1; } return best; };
const STEPS = [
  [/^src\/core\/watcher\//, "watcher (change feed, candidates, git calls)"],
  [/^src\/core\/status\/git-head/, "watcher (change feed, candidates, git calls)"],
  [/^src\/core\/(hash|revision)\//, "stat cache and revision (diff, hash)"],
  [/^src\/core\/(keys|run-evidence)\/|^src\/core\/scheduler\/(keying|observed|daemon-keying)/, "keying"],
  [/^src\/core\/code\/(crap|coverage)\//, "coverage step (records, CRAP judging)"],
  [/^src\/core\/code\//, "code pass (complexity count, code store)"],
  [/^src\/core\/lint\//, "lint"],
  [/^src\/core\/(store|store-process)\//, "store reads and writes"],
  [/^src\/core\/(delivery|status|waiter-lock|presence)\/|^src\/harness\/|^src\/core\/notes\.ts/, "delivery and status"],
  [/^src\/core\/runner-host\/remote\//, "remote lane bookkeeping"],
  [/^src\/core\/runner-host\/|^src\/runners\//, "runner protocol and reports"],
  [/^src\/core\/scheduler\//, "scheduler (tiers, store decisions)"],
  [/^src\/core\/(daemon|daemon-loop|capacity)\//, "daemon loop, requests, capacity"],
];
const GENERIC = /^src\/core\/(fs|types|shared|env|text\.ts)|^node_modules\//;
const byId = new Map(prof.nodes.map((n) => [n.id, n]));
const parent = new Map();
for (const n of prof.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
const stepOf = new Map(), modOf = new Map();
const frameModule = (n) => { const cf = n.callFrame; if (!/squeal[-a-z0-9+]*\.mjs$/.test(cf.url)) return null; return moduleAt(cf.lineNumber); };
function classify(id) {
  if (stepOf.has(id)) return stepOf.get(id);
  const n = byId.get(id), name = n.callFrame.functionName;
  let step = null;
  if (name === "(idle)") step = "(idle)";
  else if (name === "(garbage collector)") step = "(garbage collector)";
  else if (name === "(program)") step = "(program: V8, not JS)";
  else {
    let cur = id, firstSrc = null;
    while (cur !== undefined) {
      const m = frameModule(byId.get(cur));
      if (m && !GENERIC.test(m)) { firstSrc ??= m; const hit = STEPS.find(([re]) => re.test(m)); if (hit) { step = hit[1]; break; } }
      cur = parent.get(cur);
    }
    step ??= firstSrc ? "other source" : "Node internals with no Squeal frame";
  }
  stepOf.set(id, step); return step;
}
const ms = {}, selfFn = {}, incl = {};
let total = 0;
let at = 0;
prof.samples.forEach((id, i) => {
  const d = (prof.timeDeltas[i] ?? 0) / 1000; at += d;
  if (at < from || at >= to) return;
  total += d;
  const s = classify(id); ms[s] = (ms[s] ?? 0) + d;
  const n = byId.get(id); const m = frameModule(n);
  const key = `${n.callFrame.functionName || "(anon)"} ${m ?? n.callFrame.url.split("/").pop()}`;
  selfFn[key] = (selfFn[key] ?? 0) + d;
  const seen = new Set(); let cur = id;
  while (cur !== undefined) { const fm = frameModule(byId.get(cur)); const fn = byId.get(cur).callFrame.functionName; if (fm && fn && !seen.has(fn + fm)) { seen.add(fn + fm); const k = `${fn} ${fm}`; incl[k] = (incl[k] ?? 0) + d; } cur = parent.get(cur); }
});
const idle = ms["(idle)"] ?? 0, busy = total - idle;
const rows = Object.entries(ms).sort((a, b) => b[1] - a[1]).map(([s, v]) => ({ step: s, cpuS: +(v / 1000).toFixed(2), pctSpan: +(100 * v / total).toFixed(1), pctBusy: s === "(idle)" ? null : +(100 * v / busy).toFixed(1) }));
const top = (o, n) => Object.entries(o).sort((a, b) => b[1] - a[1]).slice(0, n).map(([k, v]) => ({ fn: k, s: +(v / 1000).toFixed(2), pctBusy: +(100 * v / busy).toFixed(1) }));
const out = { spanS: +(total / 1000).toFixed(1), samples: prof.samples.length, busyS: +(busy / 1000).toFixed(2), rows, topSelf: top(selfFn, 15), topInclusive: top(incl, 25) };
if (flag === "--json") console.log(JSON.stringify(out, null, 1));
else { console.log(`span ${out.spanS} s, ${out.samples} samples, main thread busy ${out.busyS} s`); for (const r of rows) console.log(`${String(r.cpuS).padStart(7)} s ${String(r.pctSpan).padStart(5)}% of span ${r.pctBusy === null ? "" : String(r.pctBusy).padStart(5) + "% of busy"}  ${r.step}`); console.log("top self:"); for (const t of out.topSelf) console.log(`  ${t.s} s ${t.pctBusy}% ${t.fn}`); console.log("top inclusive:"); for (const t of out.topInclusive) console.log(`  ${t.s} s ${t.pctBusy}% ${t.fn}`); }
