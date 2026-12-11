#!/usr/bin/env node
// How often the bench's rule (3 runs per version, ranges not overlapping) marks two
// equal versions as different, at the spread the probe measured: draws 3 + 3 values
// from one version's pooled samples (A0 for size-l, the per-cycle max Amax for wt-3)
// and counts draws whose ranges do not overlap. Also the standard deviation per sample
// and a bootstrap 95% interval of the difference of means.
// Usage: node null-rate.mjs <out dir>
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
const out = process.argv[2];
const rows = readdirSync(join(out, "runs")).flatMap((r) =>
  readFileSync(join(out, "runs", r, "samples.jsonl"), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)),
);
let seed = 7;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) / 2 ** 31);
const pick = (xs, n) => Array.from({ length: n }, () => xs[Math.floor(rand() * xs.length)]);
const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length;
const sd = (xs) => Math.sqrt(xs.reduce((a, x) => a + (x - mean(xs)) ** 2, 0) / (xs.length - 1));
function sample(shape, version) {
  const a = rows.filter((r) => r.shape === shape && r.version === version && r.kind === "A" && r.code === 0);
  if (shape === "size-l") return a.filter((r) => r.wt === 0).map((r) => r.ms);
  const by = new Map();
  for (const r of a) by.set(`${r.run}#${r.cycle}`, Math.max(by.get(`${r.run}#${r.cycle}`) ?? 0, r.ms));
  return [...by.values()];
}
for (const shape of ["size-l", "wt-3"]) {
  const a = sample(shape, "0.1.786");
  const b = sample(shape, "0.1.789");
  const pooled = [...a, ...b];
  let apart = 0;
  const N = 20000;
  for (let i = 0; i < N; i++) {
    const x = pick(pooled, 3);
    const y = pick(pooled, 3);
    if (Math.max(...x) < Math.min(...y) || Math.max(...y) < Math.min(...x)) apart++;
  }
  const d = [];
  for (let i = 0; i < 4000; i++) d.push(mean(pick(b, b.length)) - mean(pick(a, a.length)));
  d.sort((p, q) => p - q);
  console.log(
    `${shape}: n ${a.length}/${b.length}, mean ${mean(a).toFixed(1)} / ${mean(b).toFixed(1)} ms, sd ${sd(a).toFixed(1)} / ${sd(b).toFixed(1)} ms, ` +
      `Δ mean ${(mean(b) - mean(a)).toFixed(1)} ms (95% ${d[100].toFixed(1)} to ${d[3899].toFixed(1)}), ` +
      `3-vs-3 ranges apart with equal versions: ${((100 * apart) / N).toFixed(1)}%`,
  );
}
