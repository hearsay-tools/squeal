// node compare.mjs <folder>: per runner and variant, both sides: edit to message, and the first pass of all files.
import { readFileSync, existsSync } from "node:fs";
const dir = process.argv[2], mid = (l) => (l.length ? Math.round([...l].sort((a, b) => a - b)[l.length >> 1]) : NaN);
for (const r of ["vitest", "node-test", "jest", "pytest"]) for (const v of ["covon", "covoff", "covonnone", "covoffnone"]) {
  const s = {};
  for (const side of ["beta", "stable"]) { const o = (s[side] = { t: [], rounds: [], run: [], un: 0, late: 0, err: 0 });
    for (let i = 1; i < 9; i++) { const f = `${dir}/edits-${r}/edits-${r}-${v}-${side}-r${i}.json`; if (!existsSync(f)) continue; const j = JSON.parse(readFileSync(f)); const t = j.edits.filter((e) => e.told).map((e) => e.told); o.un += j.edits.length - t.length; o.t.push(...t); o.rounds.push(mid(t)); o.run.push(j.all?.[0]); o.late += (j.ready ?? []).filter((x) => x.late).length; o.err += j.error ? 1 : 0; } }
  const { beta: b, stable: a } = s;
  console.log(r.padEnd(10), v.padEnd(11), `edit ${mid(b.t)} / ${mid(a.t)} = ${(mid(b.t) / mid(a.t)).toFixed(2)}  rounds ${b.rounds.join(",")} / ${a.rounds.join(",")}  first pass ${b.run.map(Math.round).join(",")} / ${a.run.map(Math.round).join(",")}  n ${b.t.length}/${a.t.length} untold ${b.un}/${a.un} late ${b.late}/${a.late} err ${b.err}/${a.err}`);
}
