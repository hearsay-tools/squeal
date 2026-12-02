// Throwaway: one compact line per life (or per daemon of a multi run) from phases.mjs --json files:
// main-thread CPU (/proc) and profile busy time of the life and of its start, results recorded,
// the instrumented closure and walk steps, and the profile's six largest steps of the life.
// Usage: node table.mjs <phases.json>...
import { readFileSync } from "node:fs";
for (const f of process.argv.slice(2)) {
  const rows = JSON.parse(readFileSync(f, "utf8"));
  const life = rows.find((r) => r.phase === "life");
  const start = rows.find((r) => r.phase === "started");
  const r1 = (x) => Math.round(x * 10) / 10;
  const files = life.record.files;
  console.log(JSON.stringify({
    life: f.replace(/^.*out\//, "").replace(/\/phases(-?\w*)\.json$/, "$1"),
    wallMin: r1(life.wallS / 60), mainS: r1(life.mainCpuS), busyS: r1(life.prof.busyS),
    startMainS: start ? r1(start.mainCpuS) : null, startBusyS: start ? r1(start.prof.busyS) : null,
    results: files, busyMsPerResult: files ? Math.round((1e3 * life.prof.busyS) / files) : null,
    applyS: r1(life.apply.ms / 1e3), closuresApplied: life.apply.closures,
    setClosureS: r1((life.setClosure?.ms ?? 0) / 1e3), setClosureCalls: life.setClosure?.n, setClosureUnchanged: life.setClosure?.same,
    storeClosuresS: r1(life.store.ms / 1e3), walks: life.store.walks, newRows: life.store.rowsInserted,
    encodeAllS: r1((life.encodeAll?.ms ?? 0) / 1e3), encodes: life.encodeAll?.n, recordS: r1(life.record.ms / 1e3),
    steps: life.prof.steps,
  }));
}
