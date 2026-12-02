// Throwaway: one life's garbage collection and memory per phase, from the gc layer's DGC and DMEM
// lines in daemon.log and the phase boundaries (phases.jsonl: wall ms, main-thread ticks, RSS kB).
// Usage: node gc-phases.mjs <life-dir> [--json]
// Kinds (V8 GCType): 1 scavenge, 2 minor mark-sweep, 4 mark-compact, 8 incremental marking step
// (finalization), 16 weak callbacks. The pause is perf_hooks' duration: main-thread time inside the
// collection; marking done on helper threads and incremental steps inside allocation are not in it.
import { readFileSync } from "node:fs";
const [dir] = process.argv.slice(2);
const asJson = process.argv.includes("--json");
const phases = readFileSync(`${dir}/phases.jsonl`, "utf8").trim().split("\n").map((l) => JSON.parse(l));
const gc = [], mem = [];
for (const l of readFileSync(`${dir}/daemon.log`, "utf8").split("\n")) {
  if (l.startsWith("DGC ")) for (const e of JSON.parse(l.slice(4))) gc.push(e);
  else if (l.startsWith("DMEM ")) mem.push(JSON.parse(l.slice(5)));
}
const KIND = { 1: "scavenge", 2: "minorMS", 4: "markCompact", 8: "incremental", 16: "weakcb" };
const span = (from, to) => {
  const g = gc.filter(([t]) => t >= from && t < to), m = mem.filter((x) => x.t >= from && x.t < to);
  const by = {};
  for (const [, k, ms] of g) { const b = by[KIND[k] ?? k] ??= { n: 0, ms: 0, max: 0 }; b.n++; b.ms += ms; b.max = Math.max(b.max, ms); }
  for (const b of Object.values(by)) { b.ms = +b.ms.toFixed(1); b.max = +b.max.toFixed(1); }
  const ms = g.reduce((a, [, , d]) => a + d, 0);
  const pause = g.map(([, , d]) => d).sort((a, b) => a - b);
  return { gcN: g.length, gcMs: +ms.toFixed(1), gcMax: +(pause.at(-1) ?? 0).toFixed(1), gcP99: +(pause[Math.floor(pause.length * 0.99)] ?? 0).toFixed(2), by,
    heapUsedMaxMB: m.length ? +(Math.max(...m.map((x) => x.hu)) / 1048576).toFixed(1) : null,
    heapTotalMaxMB: m.length ? +(Math.max(...m.map((x) => x.ht)) / 1048576).toFixed(1) : null,
    rssMaxMB: m.length ? +(Math.max(...m.map((x) => x.rss)) / 1048576).toFixed(1) : null,
    extMaxMB: m.length ? +(Math.max(...m.map((x) => x.ext)) / 1048576).toFixed(1) : null };
};
const rows = [];
for (let i = 1; i < phases.length; i++) {
  const a = phases[i - 1], b = phases[i];
  rows.push({ phase: `${a.phase}..${b.phase}`, wallS: +((b.t - a.t) / 1000).toFixed(1), mainCpuS: +((b.m - a.m) / 100).toFixed(2), ...span(a.t, b.t), rssEndMB: b.rss ? +(b.rss / 1024).toFixed(1) : null });
}
const first = phases[0], last = phases.at(-1);
const life = { phase: "life", wallS: +((last.t - first.t) / 1000).toFixed(1), mainCpuS: +((last.m - first.m) / 100).toFixed(2), ...span(first.t, last.t), rssEndMB: +(last.rss / 1024).toFixed(1), peakRssMB: +(last.hwm / 1024).toFixed(1) };
life.gcShareOfMain = +(life.gcMs / 1000 / life.mainCpuS).toFixed(3);
const memEnd = mem.filter((x) => x.t <= last.t).at(-1);
life.settledHeapUsedMB = memEnd ? +(memEnd.hu / 1048576).toFixed(1) : null;
life.settledHeapTotalMB = memEnd ? +(memEnd.ht / 1048576).toFixed(1) : null;
if (asJson) console.log(JSON.stringify({ rows, life }));
else { for (const r of [...rows, life]) console.log(JSON.stringify(r)); }
