// Throwaway probe (row 015-133): self time of a V8 .cpuprofile by function and by file, top 25.
import { readFileSync } from "node:fs";
const p = JSON.parse(readFileSync(process.argv[2], "utf8"));
const self = new Map(); const byFile = new Map();
const dt = new Map();
for (let i = 0; i < p.samples.length; i++) dt.set(p.samples[i], (dt.get(p.samples[i]) ?? 0) + (p.timeDeltas[i] ?? 0));
let total = 0;
for (const n of p.nodes) {
  const us = dt.get(n.id) ?? 0; total += us;
  const f = n.callFrame; const file = (f.url || "(native)").replace(/^.*\/src\//, "src/").replace(/^file:\/\/.*node_modules\//, "nm/");
  const k = `${f.functionName || "(anon)"} ${file}:${f.lineNumber + 1}`;
  self.set(k, (self.get(k) ?? 0) + us); byFile.set(file, (byFile.get(file) ?? 0) + us);
}
const top = (m) => [...m].sort((a, b) => b[1] - a[1]).slice(0, 25).map(([k, us]) => `${(us / 1e3).toFixed(0).padStart(7)} ms ${(100 * us / total).toFixed(1).padStart(5)}%  ${k}`).join("\n");
console.log(`total ${(total / 1e3).toFixed(0)} ms\n-- by function (self)\n${top(self)}\n-- by file (self)\n${top(byFile)}`);
