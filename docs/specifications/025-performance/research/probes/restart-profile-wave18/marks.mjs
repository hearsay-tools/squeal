// Throwaway (restart-profile-wave18 probe, copied from ../restart-profile-after): reads restart logs (run-*.log) and prints, per phase between
// consecutive start marks, the median and range of wall ms, process CPU ms and main-thread ELU.
// usage: node marks.mjs <dir>...   (each dir holds run-<i>.log; run-1 is printed but left out of medians with --skip-first)
import { readFileSync, readdirSync } from "node:fs";
const args = process.argv.slice(2);
const skipFirst = args.includes("--skip-first");
const dirs = args.filter((a) => !a.startsWith("--"));
const med = (xs) => { const s = [...xs].sort((a, b) => a - b); const n = s.length; return n === 0 ? NaN : n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2; };
for (const dir of dirs) {
  const runs = readdirSync(dir).filter((f) => /^run-\d+\.log$/.test(f)).sort((a, b) => parseInt(a.slice(4)) - parseInt(b.slice(4)));
  const phases = new Map(); // key -> {wall:[], cpu:[], elu:[]}
  const extras = new Map();
  console.log(`\n## ${dir}`);
  for (const [k, f] of runs.entries()) {
    const text = readFileSync(`${dir}/${f}`, "utf8");
    const marks = [...text.matchAll(/^start-mark (\S+) t=([\d.]+) cpu=([\d.]+) elu=([\d.]+)(?: hr=(\d+))?(.*)$/gm)].map((m) => ({ label: m[1], t: +m[2], cpu: +m[3], elu: +m[4], extra: m[6].trim() }));
    const serving = marks.find((m) => m.label === "run.serving");
    const line = [`${f}: serving at ${serving?.t.toFixed(0)} ms, cpu ${serving?.cpu.toFixed(0)} ms`];
    const seen = new Map();
    let prev = { label: "process-start", t: 0, cpu: 0 };
    for (const m of marks) {
      const n = (seen.get(m.label) ?? 0) + 1; seen.set(m.label, n);
      const key = `${prev.label} -> ${m.label}${n > 1 ? `#${n}` : ""}`;
      if (!(skipFirst && k === 0)) {
        const p = phases.get(key) ?? { wall: [], cpu: [], elu: [], order: phases.size };
        p.wall.push(m.t - prev.t); p.cpu.push(m.cpu - prev.cpu); p.elu.push(m.elu); phases.set(key, p);
        if (m.extra) extras.set(key, [...(extras.get(key) ?? []), m.extra]);
      }
      prev = { ...m, label: m.label + (n > 1 ? `#${n}` : "") };
    }
    const logs = text.split("\n").filter((l) => /long write|dormant listing|dormant|integrity|stack \(|remote/.test(l) && !l.startsWith("start-mark")).map((l) => "    " + l.slice(0, 220));
    console.log(line.join(" ")); if (logs.length) console.log(logs.join("\n"));
  }
  console.log(`\n| phase (from -> to) | wall ms median (range) | CPU ms median | main ELU median | n |\n|---|---:|---:|---:|---:|`);
  for (const [key, p] of [...phases.entries()].sort((a, b) => a[1].order - b[1].order)) {
    const r = (xs) => `${med(xs).toFixed(0)} (${Math.min(...xs).toFixed(0)}-${Math.max(...xs).toFixed(0)})`;
    console.log(`| ${key} | ${r(p.wall)} | ${med(p.cpu).toFixed(0)} | ${med(p.elu).toFixed(2)} | ${p.wall.length} |`);
  }
  for (const [key, xs] of extras) console.log(`  ${key}: ${[...new Set(xs)].slice(0, 6).join(" | ")}`);
}
