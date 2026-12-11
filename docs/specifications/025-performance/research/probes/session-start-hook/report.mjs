#!/usr/bin/env node
// Summarises probe.mjs's samples: per shape, sample kind and version, the
// session-start hook times, and each later version's difference from the first
// with a bootstrap 95% interval of the difference of medians.
//
// Usage: node report.mjs <out dir>
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const out = process.argv[2];
const meta = JSON.parse(readFileSync(join(out, "meta.json"), "utf8"));
const rows = [];
const runsDir = join(out, "runs");
for (const r of existsSync(runsDir) ? readdirSync(runsDir).sort() : []) {
  const f = join(runsDir, r, "samples.jsonl");
  if (!existsSync(f)) continue;
  for (const line of readFileSync(f, "utf8").split("\n")) if (line) rows.push(JSON.parse(line));
}
const q = (xs, p) => {
  const s = [...xs].sort((a, b) => a - b);
  if (!s.length) return NaN;
  const i = (s.length - 1) * p;
  const lo = Math.floor(i);
  return s[lo] + (s[Math.ceil(i)] - s[lo]) * (i - lo);
};
const med = (xs) => q(xs, 0.5);
const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length;
let seed = 1;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) / 2 ** 31);
const pick = (xs) => Array.from(xs, () => xs[Math.floor(rand() * xs.length)]);
function bootDiff(a, b, n = 4000) {
  const d = [];
  for (let i = 0; i < n; i++) d.push(med(pick(b)) - med(pick(a)));
  return [q(d, 0.025), q(d, 0.975)];
}
const f = (x) => (Number.isFinite(x) ? x.toFixed(1) : "n/a");

// Sample kinds: A0 is the bench's SessionStart in wt0; Amax the slowest of a cycle's A starts.
const KINDS = [
  ["A0", "cold cache, 1 to 4 s after the idle GC, wt0 (the bench's SessionStart)", (r) => r.kind === "A" && r.wt === 0],
  ["Amax", "slowest A of the cycle over all worktrees (the bench's max)", null],
  ["C", "cold cache, idle, before the idle GC", (r) => r.kind === "C"],
  ["K", "cold cache, about 10 s after the idle GC", (r) => r.kind === "K"],
  ["W", "warm cache, 5 to 7 s after the idle GC", (r) => r.kind === "W"],
  ["E", "hook bundle outside Squeal (Node start, bundle load)", (r) => r.kind === "E"],
  ["N", "bare node -e 0 through hooks/run", (r) => r.kind === "N"],
];
function values(shape, version, kind, from = rows) {
  const of = from.filter((r) => r.shape === shape && r.version === version && r.code === 0);
  if (kind === "Amax") {
    const by = new Map();
    for (const r of of.filter((r) => r.kind === "A")) {
      const k = `${r.run}#${r.cycle}`;
      by.set(k, Math.max(by.get(k) ?? 0, r.ms));
    }
    return [...by.values()];
  }
  const test = KINDS.find((k) => k[0] === kind)[2];
  return of.filter(test).map((r) => r.ms);
}
function perRun(shape, version, kind) {
  const runs = [...new Set(rows.filter((r) => r.shape === shape && r.version === version).map((r) => r.run))].sort();
  return runs.map((run) => med(values(shape, version, kind, rows.filter((r) => r.run === run))));
}

const versions = meta.plugins.map((p) => p.label);
const lines = [];
lines.push(`# Session-start hook probe`);
lines.push("");
lines.push(
  `${versions.join(" vs ")} · Node ${meta.node} · ${meta.cpuModel} · BogoMIPS ${meta.bogomips} (family ${meta.family} model ${meta.model}) · ${meta.vcpus} vCPU · SHA-256 ${meta.sha256MiBPerS.map((x) => x.toFixed(0)).join("/")} MiB/s · ${meta.repeat} runs per version and shape, ${meta.cycles} cycles each · ${meta.startedAt} to ${meta.endedAt ?? "?"}`,
);
lines.push("");
const failed = rows.filter((r) => r.code !== undefined && r.code !== 0);
const missing = rows.filter((r) => r.kind === "gc-missing" || r.kind === "end-failed");
lines.push(`Failed hook calls: ${failed.length}; missing idle GC or failed session end: ${missing.length}.`);
lines.push("");
for (const shape of meta.shapes) {
  lines.push(`## ${shape}`);
  lines.push("");
  lines.push(`| Sample | Version | n | median ms | mean | p25 to p75 | min to max | median per run | Δ median vs ${versions[0]} (95% CI) |`);
  lines.push("|---|---|---:|---:|---:|---|---|---|---|");
  for (const [kind, what] of KINDS) {
    const base = values(shape, versions[0], kind);
    for (const v of versions) {
      const xs = values(shape, v, kind);
      if (!xs.length) continue;
      const pr = perRun(shape, v, kind).map((x) => x.toFixed(0)).join(", ");
      let delta = "";
      if (v !== versions[0] && base.length) {
        const [lo, hi] = bootDiff(base, xs);
        delta = `${f(med(xs) - med(base))} (${f(lo)} to ${f(hi)})`;
      }
      lines.push(
        `| ${kind}: ${what} | ${v} | ${xs.length} | ${f(med(xs))} | ${f(mean(xs))} | ${f(q(xs, 0.25))} to ${f(q(xs, 0.75))} | ${f(Math.min(...xs))} to ${f(Math.max(...xs))} | ${pr} | ${delta} |`,
      );
    }
  }
  lines.push("");
}
// Hook write waits the daemons logged (spec 025 D9), per run.
lines.push("## Daemon lines during the probe");
lines.push("");
for (const r of readdirSync(runsDir).sort()) {
  const logs = join(runsDir, r, "logs");
  if (!existsSync(logs)) continue;
  const text = readdirSync(logs).map((f2) => readFileSync(join(logs, f2), "utf8")).join("\n");
  const waits = [...text.matchAll(/hook writes: (\d+) taken, queue wait p95 (\d+) ms max (\d+) ms/g)].map((m) => Number(m[3]));
  const releases = (text.match(/idle: gave back/g) ?? []).length;
  const gcs = (text.match(/no tier for \d+ s/g) ?? []).length;
  lines.push(`- ${r}: ${gcs} idle GC lines, ${releases} idle release lines, hook write wait max per minute: ${waits.length ? `${Math.min(...waits)} to ${Math.max(...waits)} ms` : "none logged"}`);
}
console.log(lines.join("\n"));
