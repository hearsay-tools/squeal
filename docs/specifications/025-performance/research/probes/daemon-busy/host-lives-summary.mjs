// Throwaway: summarises host-lives.mjs output. Usage: node host-lives-summary.mjs <lives.jsonl>
import { readFileSync } from "node:fs";
const lives = readFileSync(process.argv[2], "utf8").trim().split("\n").map((l) => JSON.parse(l));
const q = (xs, p) => { const s = [...xs].sort((a, b) => a - b); return s.length ? s[Math.min(s.length - 1, Math.floor(p * s.length))] : null; };
const spread = (xs) => ({ n: xs.length, p10: q(xs, 0.1), p25: q(xs, 0.25), med: q(xs, 0.5), p75: q(xs, 0.75), p90: q(xs, 0.9), max: q(xs, 1) });
const r1 = (x) => Math.round(x * 10) / 10;
const day = (t) => new Date(t).toISOString().slice(0, 10);
const byDay = {};
for (const l of lives) {
  const d = (byDay[day(l.start)] ??= { starts: 0, hours: 0, files: 0, runs: 0, withRuns: 0, closureLongS: 0, recordLongS: 0 });
  d.starts++; d.hours += l.minutes / 60; d.files += l.files; d.runs += l.runs; d.withRuns += l.runs > 0 ? 1 : 0;
  d.closureLongS += l.closureLongMs / 1e3; d.recordLongS += l.recordLongMs / 1e3;
}
for (const [d, v] of Object.entries(byDay)) console.log(d, JSON.stringify({ ...v, hours: r1(v.hours), closureLongS: r1(v.closureLongS), recordLongS: r1(v.recordLongS), filesPerHour: Math.round(v.files / v.hours) }));
console.log("life minutes", JSON.stringify(spread(lives.map((l) => r1(l.minutes)))));
const busy = lives.filter((l) => l.files > 0);
console.log("lives that ran tests:", busy.length, "of", lives.length);
console.log("files per life (running lives)", JSON.stringify(spread(busy.map((l) => l.files))));
console.log("runs per life (running lives)", JSON.stringify(spread(busy.map((l) => l.runs))));
console.log("files per run", JSON.stringify(spread(busy.map((l) => l.files / l.runs).map(Math.round))));
console.log("life minutes (running lives)", JSON.stringify(spread(busy.map((l) => r1(l.minutes)))));
console.log("files in first 5 min (running lives)", JSON.stringify(spread(busy.map((l) => l.files5))));
console.log("share of files in first 5 min", r1((100 * busy.reduce((a, l) => a + l.files5, 0)) / busy.reduce((a, l) => a + l.files, 0)), "%");
console.log("files per daemon-hour (running lives over 10 min)", JSON.stringify(spread(busy.filter((l) => l.minutes >= 10).map((l) => Math.round(l.files / (l.minutes / 60))))));
const stops = {}; for (const l of lives) { const k = l.stop ?? "(no stop line)"; stops[k] = (stops[k] ?? 0) + 1; }
console.log("stops", JSON.stringify(stops));
// Alive at once: sample every minute per day.
const perDay = {};
const t0 = Math.min(...lives.map((l) => l.start)), t1 = Math.max(...lives.map((l) => l.end));
for (let t = t0; t <= t1; t += 60e3) {
  const n = lives.filter((l) => l.start <= t && l.end >= t).length;
  (perDay[day(t)] ??= []).push(n);
}
for (const [d, xs] of Object.entries(perDay)) console.log("alive at once", d, JSON.stringify(spread(xs)));
const tot = (k) => lives.reduce((a, l) => a + l[k], 0);
console.log("totals", JSON.stringify({ files: tot("files"), runs: tot("runs"), closureLong: tot("closureLong"), closureLongS: r1(tot("closureLongMs") / 1e3), recordLong: tot("recordLong"), recordLongS: r1(tot("recordLongMs") / 1e3), proven: tot("proven") }));
