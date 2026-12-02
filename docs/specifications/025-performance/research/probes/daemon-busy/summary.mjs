// Throwaway: medians and ranges over lives. Each argument is a phases.mjs --json output file
// (one life). Groups phases by name (edit phases also pooled as "edit*-answered" and
// "edit*-caughtup"), and gives per-phase main-thread CPU, the instrumented sections, the profile's
// busy time, and costs per closure stored and per test-file result recorded.
// Usage: node summary.mjs <life.json>...
import { readFileSync } from "node:fs";
const lives = process.argv.slice(2).map((f) => ({ f, rows: JSON.parse(readFileSync(f, "utf8")) }));
const med = (xs) => { const s = xs.filter((x) => x !== null && x !== undefined && !Number.isNaN(x)).sort((a, b) => a - b); if (!s.length) return null; const m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const r2 = (x) => (x === null ? null : Math.round(x * 100) / 100);
const fmt = (xs) => { const s = xs.filter((x) => x !== null && x !== undefined); return s.length ? `${r2(med(s))} (${r2(Math.min(...s))}–${r2(Math.max(...s))})` : "-"; };
const pool = (name) => name.replace(/^edit\d/, "edit*");
const groups = new Map();
for (const { rows } of lives) {
  const byPool = new Map();
  for (const r of rows) {
    for (const key of new Set([r.phase, pool(r.phase)])) {
      const a = byPool.get(key) ?? { mainCpuS: 0, procCpuS: 0, wallS: 0, applyMs: 0, setClosureMs: 0, storeMs: 0, encMs: 0, walks: 0, refs: 0, recordMs: 0, files: 0, closures: 0, busyS: 0, sameBlob: 0, scN: 0, scSame: 0, encAllMs: 0, encAllN: 0, settleMs: 0, editMs: 0, rows: 0 };
      a.mainCpuS += r.mainCpuS; a.procCpuS += r.procCpuS; a.wallS += r.wallS;
      a.applyMs += r.apply.ms; a.setClosureMs += r.setClosure?.ms ?? 0; a.scN += r.setClosure?.n ?? 0; a.scSame += r.setClosure?.same ?? 0;
      a.storeMs += r.store.ms; a.encMs += r.store.encMs; a.walks += r.store.walks; a.refs += r.store.refs; a.sameBlob += r.store.sameBlob; a.rows += r.store.rowsInserted;
      a.encAllMs += r.encodeAll?.ms ?? 0; a.encAllN += r.encodeAll?.n ?? 0;
      a.recordMs += r.record.ms; a.files += r.record.files; a.closures += r.apply.closures; a.busyS += r.prof?.busyS ?? 0;
      a.settleMs += r.apply.settleMs; a.editMs += r.apply.editMs;
      byPool.set(key, a);
    }
  }
  for (const [k, a] of byPool) { if (!groups.has(k)) groups.set(k, []); groups.get(k).push(a); }
}
const order = ["started", "edit*", "edit*-answered", "edit*-caughtup", "commit", "committed", "idle", "life"];
const keys = [...groups.keys()].sort((a, b) => (order.indexOf(a) + 1 || 99) - (order.indexOf(b) + 1 || 99) || a.localeCompare(b));
for (const k of keys) {
  const g = groups.get(k);
  const col = (f) => fmt(g.map(f));
  console.log(`${k} (n=${g.length})`);
  console.log(`  wall s ${col((a) => a.wallS)}; main CPU s ${col((a) => a.mainCpuS)}; process CPU s ${col((a) => a.procCpuS)}; profile busy s ${col((a) => a.busyS)}`);
  console.log(`  applyRunnerPart s ${col((a) => a.applyMs / 1e3)} (closures ${col((a) => a.closures)}); setClosure s ${col((a) => a.setClosureMs / 1e3)} (calls ${col((a) => a.scN)}, paths unchanged ${col((a) => a.scSame)}); settle s ${col((a) => a.settleMs / 1e3)}; edit cut s ${col((a) => a.editMs / 1e3)}`);
  console.log(`  storeClosures s ${col((a) => a.storeMs / 1e3)} (refs ${col((a) => a.refs)}, walks ${col((a) => a.walks)}, new rows ${col((a) => a.rows)}, same bytes as last ${col((a) => a.sameBlob)}); encode s ${col((a) => a.encMs / 1e3)}; all encodes s ${col((a) => a.encAllMs / 1e3)} (${col((a) => a.encAllN)})`);
  console.log(`  tier records s ${col((a) => a.recordMs / 1e3)} (test files ${col((a) => a.files)})`);
  console.log(`  per closure stored, ms: storeClosures ${col((a) => (a.refs ? a.storeMs / a.refs : null))}, encode ${col((a) => (a.walks ? a.encMs / a.walks : null))}, setClosure ${col((a) => (a.scN ? a.setClosureMs / a.scN : null))}`);
  console.log(`  per test-file result recorded, ms: record ${col((a) => (a.files ? a.recordMs / a.files : null))}, main CPU ${col((a) => (a.files ? (1e3 * a.mainCpuS) / a.files : null))}`);
}
