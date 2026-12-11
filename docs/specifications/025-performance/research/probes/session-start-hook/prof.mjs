#!/usr/bin/env node
// Summarises the P samples' CPU profiles (probe.mjs, --cpu-prof): per version,
// the median profile length and the median self time of the heaviest functions,
// so the hook's own timeline compares between versions.
//
// Usage: node prof.mjs <out dir> [--top 25]
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";

const out = process.argv[2];
const top = Number(process.argv[process.argv.indexOf("--top") + 1]) || 25;
const runsDir = join(out, "runs");
const byVersion = new Map();
for (const run of readdirSync(runsDir).sort()) {
  const dir = join(runsDir, run, "prof");
  if (!existsSync(dir)) continue;
  const m = /^(.+)@(.+)-r\d+$/.exec(run);
  const key = `${m[1]} ${m[2]}`;
  for (const f of readdirSync(dir).filter((x) => x.endsWith(".cpuprofile"))) {
    const p = JSON.parse(readFileSync(join(dir, f), "utf8"));
    const self = new Map();
    const nodes = new Map(p.nodes.map((n) => [n.id, n]));
    const counts = new Map();
    for (const s of p.samples) counts.set(s, (counts.get(s) ?? 0) + 1);
    const dt = (p.endTime - p.startTime) / 1000 / Math.max(1, p.samples.length);
    for (const [id, c] of counts) {
      const n = nodes.get(id);
      const cf = n.callFrame;
      const name = `${cf.functionName || "(anonymous)"} ${basename(cf.url || "")}${cf.url ? `:${cf.lineNumber + 1}` : ""}`;
      self.set(name, (self.get(name) ?? 0) + c * dt);
    }
    if (!byVersion.has(key)) byVersion.set(key, []);
    byVersion.get(key).push({ file: f, ms: (p.endTime - p.startTime) / 1000, self });
  }
}
const med = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length ? s[Math.floor((s.length - 1) / 2)] : NaN;
};
for (const [key, profs] of byVersion) {
  console.log(`## ${key}: ${profs.length} profiles, median length ${med(profs.map((p) => p.ms)).toFixed(1)} ms`);
  const names = new Set(profs.flatMap((p) => [...p.self.keys()]));
  const rows = [...names].map((n) => [n, med(profs.map((p) => p.self.get(n) ?? 0)), profs.reduce((a, p) => a + (p.self.get(n) ?? 0), 0) / profs.length]);
  rows.sort((a, b) => b[2] - a[2]);
  for (const [n, m, mean] of rows.slice(0, top)) console.log(`  ${mean.toFixed(2).padStart(7)} ms mean  ${m.toFixed(2).padStart(7)} median  ${n}`);
  console.log("");
}
