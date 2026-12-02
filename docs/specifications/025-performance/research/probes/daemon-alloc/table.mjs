// Throwaway: one row per collected life (collect2.sh's sum/<id>/ folders): CPU class, variant,
// daemon main-thread CPU (whole life, and the edits only: edit1..committed, which every life has,
// or to the end in a short life; also the remote forks whose start is not comparable), GC pauses (perf_hooks), mark-compacts,
// longest pause, heap and RSS peaks and settled values, last-resort GC pauses, and test files with a
// result per edit (from the status files), so CPU per result.
// Usage: node table.mjs <sum-dir>... [--json]
import { existsSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
const dirs = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const cls = { 8583: "9950X", 7586: "9700X", 6290: "EPYC-Zen5", 5100: "Zen4c", 6500: "c6500", 7100: "c7100" };
const out = [];
for (const d of dirs) {
  if (!existsSync(join(d, "gc.json"))) continue;
  const g = JSON.parse(readFileSync(join(d, "gc.json"), "utf8"));
  const bogo = Math.round(Number(/:\s*([\d.]+)/.exec(readFileSync(join(d, "cpu.txt"), "utf8"))?.[1] ?? 0));
  const near = Object.keys(cls).map(Number).sort((a, b) => Math.abs(a - bogo) - Math.abs(b - bogo))[0];
  const rows = g.rows; const i0 = rows.findIndex((r) => r.phase.startsWith("edit1..")); const i1 = rows.findIndex((r) => r.phase.startsWith("commit.."));
  const edits = rows.slice(i0, i1 < 0 ? rows.length : i1 + 1); // a short life (SHORT=1) has no commit: its edits run to the end
  const sum = (k) => +edits.reduce((a, r) => a + (r[k] ?? 0), 0).toFixed(2);
  const mc = edits.reduce((a, r) => a + (r.by?.markCompact?.n ?? 0), 0);
  const maxP = Math.max(...edits.map((r) => r.gcMax ?? 0));
  let files = 0;
  for (const s of ["edit1", "edit2", "edit3"]) { const f = join(d, `status-${s}.txt`); if (existsSync(f)) files += Number(/(\d+) test files, each with a current result/.exec(readFileSync(f, "utf8"))?.[1] ?? 0); }
  const forced = existsSync(join(d, "forced-gc.txt")) ? readFileSync(join(d, "forced-gc.txt"), "utf8").match(/in a (\d+) ms pause/g)?.map((x) => Number(/\d+/.exec(x)[0])) ?? [] : [];
  const L = g.life;
  const row = {
    life: basename(d), cpu: `${cls[near]} (${bogo})`, variant: existsSync(join(d, "variant")) ? readFileSync(join(d, "variant"), "utf8").trim() : "?",
    lifeCpuS: L.mainCpuS, lifeGcS: +(L.gcMs / 1000).toFixed(2), gcShare: L.gcShareOfMain,
    startCpuS: rows[0].mainCpuS, editCpuS: sum("mainCpuS"), editGcS: +(sum("gcMs") / 1000).toFixed(2), editMC: mc, editMaxPauseMs: maxP,
    heapPeakMB: L.heapUsedMaxMB, heapSettledMB: L.settledHeapUsedMB, rssPeakMB: L.peakRssMB ?? L.rssMaxMB, rssEndMB: L.rssEndMB,
    forcedGcMs: forced, files, editCpuMsPerFile: files ? Math.round((sum("mainCpuS") * 1000) / files) : null,
  };
  out.push(row);
}
if (process.argv.includes("--json")) console.log(JSON.stringify(out, null, 1));
else {
  const cols = Object.keys(out[0] ?? {});
  console.log(cols.join("\t"));
  for (const r of out) console.log(cols.map((c) => (Array.isArray(r[c]) ? r[c].join("/") : r[c])).join("\t"));
}
