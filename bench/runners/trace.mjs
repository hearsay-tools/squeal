// node trace.mjs <res json> <trace log>: the median ms of each step after an edit, in the order of the median.
import { readFileSync } from "node:fs";
const [res, log] = process.argv.slice(2);
const lines = readFileSync(log, "utf8").trim().split("\n").map((l) => [Number(l.slice(0, l.indexOf(" "))), l.slice(l.indexOf(" ") + 1)]);
const at = new Map(), edits = JSON.parse(readFileSync(res, "utf8")).edits.filter((e) => e.told);
for (const e of edits) {
  const seen = new Map();
  for (const [t, name] of lines) {
    if (t < e.at || t > e.at + e.told) continue;
    const n = (seen.get(name) ?? 0) + 1; seen.set(name, n);
    const key = n > 1 ? `${name} #${n}` : name;
    at.set(key, [...(at.get(key) ?? []), t - e.at]);
  }
}
const mid = (l) => [...l].sort((a, b) => a - b)[l.length >> 1];
let last = 0;
for (const [name, l] of [...at].filter(([, l]) => l.length * 2 > edits.length).sort((a, b) => mid(a[1]) - mid(b[1]))) {
  console.log(String(Math.round(mid(l))).padStart(7), String(Math.round(mid(l) - last)).padStart(5), `${l.length}/${edits.length}`.padStart(6), name);
  last = mid(l);
}
