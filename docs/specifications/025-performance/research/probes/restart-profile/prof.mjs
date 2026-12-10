// Throwaway (restart-profile probe): slices a --cpu-prof profile by the start marks of the same
// process (the marks' hr= is the profile's monotonic microsecond clock) and prints per phase the top
// self-time and total-time functions.
// usage: node prof.mjs <file.cpuprofile> <run.log> [top=12]
import { readFileSync } from "node:fs";
const [file, logFile, topArg] = process.argv.slice(2);
const top = Number(topArg ?? 12);
const p = JSON.parse(readFileSync(file, "utf8"));
const byId = new Map(p.nodes.map((n) => [n.id, n]));
const parent = new Map();
for (const n of p.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
const name = (n) => { const f = n.callFrame; const url = f.url.split("/").pop() || ""; return `${f.functionName || "(anonymous)"} ${url}${url ? ":" + (f.lineNumber + 1) : ""}`; };
const marks = [...readFileSync(logFile, "utf8").matchAll(/^start-mark (\S+) t=([\d.]+) .* hr=(\d+)/gm)].map((m) => ({ label: m[1], hr: Number(m[3]) }));
const bounds = [{ label: "profile-start", hr: p.startTime }, ...marks, { label: "profile-end", hr: p.endTime }];
let t = p.startTime;
const samples = p.samples.map((id, i) => { t += p.timeDeltas[i]; return { id, t }; });
const phaseOf = (ts) => { let k = 0; while (k + 1 < bounds.length && bounds[k + 1].hr <= ts) k++; return k; };
const per = new Map();
for (let i = 0; i < samples.length; i++) {
  const s = samples[i];
  const dt = (i + 1 < samples.length ? samples[i + 1].t : p.endTime) - s.t;
  const k = phaseOf(s.t);
  const ph = per.get(k) ?? { self: new Map(), total: new Map(), ms: 0 };
  ph.ms += dt / 1000;
  const n = byId.get(s.id);
  ph.self.set(name(n), (ph.self.get(name(n)) ?? 0) + dt / 1000);
  const seen = new Set();
  for (let id = s.id; id !== undefined; id = parent.get(id)) { const nm = name(byId.get(id)); if (seen.has(nm)) continue; seen.add(nm); ph.total.set(nm, (ph.total.get(nm) ?? 0) + dt / 1000); }
  per.set(k, ph);
}
const wanted = process.env.PHASES ? process.env.PHASES.split(",") : null;
for (const [k, ph] of [...per.entries()].sort((a, b) => a[0] - b[0])) {
  const label = `${bounds[k].label} -> ${bounds[k + 1]?.label}`;
  if (ph.ms < Number(process.env.MIN_MS ?? 150)) continue;
  if (wanted && !wanted.some((w) => label.includes(w))) continue;
  const idle = ph.self.get("(idle) ") ?? 0;
  console.log(`\n### ${label}: ${ph.ms.toFixed(0)} ms sampled, idle ${idle.toFixed(0)} ms`);
  const fmt = (m) => [...m.entries()].filter(([n]) => !n.startsWith("(idle)") && !n.startsWith("(root)")).sort((a, b) => b[1] - a[1]).slice(0, top).map(([n, ms]) => `    ${ms.toFixed(0).padStart(6)} ms  ${n}`).join("\n");
  console.log("  self:\n" + fmt(ph.self));
  console.log("  total:\n" + fmt(ph.total));
}
