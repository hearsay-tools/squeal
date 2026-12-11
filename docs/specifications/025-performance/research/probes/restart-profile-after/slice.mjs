// Throwaway (restart-profile-after probe): self and total time per function of a --cpu-prof profile inside one
// window of its clock (the marks' hr= values). usage: node slice.mjs <file.cpuprofile> <from hr> <to hr> [top]
import { readFileSync } from "node:fs";
const [file, from, to, topN] = process.argv.slice(2);
const p = JSON.parse(readFileSync(file, "utf8"));
const byId = new Map(p.nodes.map((n) => [n.id, n]));
const parent = new Map(); for (const n of p.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
const name = (n) => { const f = n.callFrame; const u = f.url.split("/").slice(-2).join("/"); return `${f.functionName || "(anon)"} ${u}:${f.lineNumber + 1}`; };
let t = p.startTime; const self = new Map(), total = new Map(); let busy = 0, idle = 0;
for (let i = 0; i < p.samples.length; i++) { t += p.timeDeltas[i]; if (t < +from || t > +to) continue; const dt = p.timeDeltas[i + 1] ?? 0;
  const n = byId.get(p.samples[i]); const nm = name(n);
  if (/\(idle\)|\(program\)|\(garbage/.test(nm)) { if (/idle/.test(nm)) { idle += dt; continue; } }
  busy += dt; self.set(nm, (self.get(nm) ?? 0) + dt);
  const seen = new Set(); let id = n.id; while (id !== undefined) { const m = name(byId.get(id)); if (!seen.has(m)) { seen.add(m); total.set(m, (total.get(m) ?? 0) + dt); } id = parent.get(id); } }
console.log(`window ${((to - from) / 1000).toFixed(0)} ms: busy ${(busy / 1000).toFixed(0)} ms, idle ${(idle / 1000).toFixed(0)} ms`);
const top = (m) => [...m.entries()].sort((a, b) => b[1] - a[1]).slice(0, +(topN ?? 12)).map(([k, v]) => `  ${(v / 1000).toFixed(0).padStart(6)} ms  ${k}`).join("\n");
console.log("self:\n" + top(self)); console.log("total:\n" + top(total));
