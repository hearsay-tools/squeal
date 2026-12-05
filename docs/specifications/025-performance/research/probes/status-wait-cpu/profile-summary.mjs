// Throwaway probe (row 025-47): summarise a V8 .cpuprofile.
// Usage: node profile-summary.mjs <file.cpuprofile> [fn1,fn2,...]
// Prints total sampled ms, top self-time functions, and inclusive ms of the
// named functions (a sample counts once per function even if it recurses).
import { readFileSync } from "node:fs";

const [file, names = ""] = process.argv.slice(2);
const prof = JSON.parse(readFileSync(file, "utf8"));
const byId = new Map(prof.nodes.map((n) => [n.id, n]));
const parent = new Map();
for (const n of prof.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
const dt = new Map();
for (let i = 0; i < prof.samples.length; i++) {
  const id = prof.samples[i];
  dt.set(id, (dt.get(id) ?? 0) + (prof.timeDeltas[i + 1] ?? 0) / 1000);
}
const label = (n) => `${n.callFrame.functionName || "(anon)"} ${n.callFrame.url.split("/").pop()}:${n.callFrame.lineNumber + 1}`;
const self = new Map();
let total = 0;
let idle = 0;
for (const [id, ms] of dt) {
  const n = byId.get(id);
  const name = n.callFrame.functionName;
  if (name === "(idle)") { idle += ms; continue; }
  total += ms;
  self.set(label(n), (self.get(label(n)) ?? 0) + ms);
}
const wall = (prof.endTime - prof.startTime) / 1000;
console.log(`wall ${wall.toFixed(0)} ms, busy ${total.toFixed(0)} ms (${((100 * total) / wall).toFixed(1)}%), idle ${idle.toFixed(0)} ms`);
console.log("\nTop self time:");
for (const [k, v] of [...self].sort((a, b) => b[1] - a[1]).slice(0, 25)) console.log(`${v.toFixed(0).padStart(7)} ms  ${k}`);
const wanted = names.split(",").filter(Boolean);
if (wanted.length > 0) {
  const incl = new Map(wanted.map((w) => [w, 0]));
  for (const [id, ms] of dt) {
    const seen = new Set();
    for (let cur = id; cur !== undefined; cur = parent.get(cur)) {
      const fn = byId.get(cur).callFrame.functionName;
      if (incl.has(fn) && !seen.has(fn)) { seen.add(fn); incl.set(fn, incl.get(fn) + ms); }
    }
  }
  console.log("\nInclusive time of named functions:");
  for (const [k, v] of incl) console.log(`${v.toFixed(0).padStart(7)} ms  ${k}`);
}
