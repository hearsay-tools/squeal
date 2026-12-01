// Throwaway probe (row gate-run-place, addendum "which squeal code"): sums a
// code store process's log (`logs/store-code.log` under a clone's `squeal`
// folder) per UTC day since <since-iso>. Per write kind (`edit`: the daemon's
// code pass; `record`: coverage records; `prune`): minutes with a line,
// batches written, and the writer's busy seconds; plus long writes (the write
// lock held over the log's threshold) and their seconds. Reads the file only.
// Usage: node store-code-log.mjs <since-iso> <store-code.log>
import { readFileSync } from "node:fs";
const since = Date.parse(process.argv[2]);
const days = {};
const day = (d) => (days[d] ??= { edit: { min: 0, written: 0, busyS: 0 }, record: { min: 0, written: 0, busyS: 0 }, prune: { min: 0, written: 0, busyS: 0 }, longWrites: 0, longS: 0, starts: 0, busiestMinS: 0 });
for (const line of readFileSync(process.argv[3], "utf8").split("\n")) {
  const at = Date.parse(line.slice(0, 24));
  if (!(at >= since)) continue;
  const d = day(line.slice(0, 10));
  if (line.includes("store process: serving")) d.starts++;
  const long = /write lock held (\d+) ms/.exec(line);
  if (long) { d.longWrites++; d.longS += +long[1] / 1000; }
  if (!line.includes("last minute:") && !line.includes("stopping (")) continue;
  let minute = 0;
  for (const m of line.matchAll(/(edit|record|prune): (\d+) written, \d+ failed, [^;]*?busy (\d+) ms/g)) {
    const k = d[m[1]]; k.min++; k.written += +m[2]; k.busyS += +m[3] / 1000; minute += +m[3] / 1000;
  }
  d.busiestMinS = Math.max(d.busiestMinS, minute);
}
const round = (o) => JSON.parse(JSON.stringify(o, (_, v) => (typeof v === "number" ? Math.round(v * 10) / 10 : v)));
console.log(JSON.stringify(round(days), null, 0).replace(/\},"/g, '},\n"'));
