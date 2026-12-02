// Throwaway: sums allocation-sampling profiles (hprof.mjs) of one or more phases.
// Usage: node analyze-heap.mjs <bundle.mjs> <heap-*.json>... [--top N] [--json]
// Prints total sampled bytes and three views: by allocating function (self), by the nearest
// Squeal source frame up the stack (which of Squeal's functions caused it, node_modules and
// Node internals folded into their nearest Squeal caller), by source module, and by the module
// of the nearest bundle frame (Squeal's or a bundled package's) up the stack.
// The bundle's "// src/..." and "// node_modules/..." comments map a bundle line to its module.
import { readFileSync } from "node:fs";
const args = process.argv.slice(2);
const top = Number(args.includes("--top") ? args[args.indexOf("--top") + 1] : 25);
const asJson = args.includes("--json");
const files = args.filter((a, i) => !a.startsWith("--") && args[i - 1] !== "--top");
const [bundle, ...profiles] = files;
const lines = readFileSync(bundle, "utf8").split("\n");
const starts = [];
lines.forEach((l, i) => { const m = /^\/\/ ((?:src|node_modules)\/\S+)$/.exec(l); if (m) starts.push([i, m[1].replace(/^node_modules\/\.pnpm\/([^/]+)\/node_modules\//, "nm:")]); });
const moduleOf = (line) => { let lo = 0, hi = starts.length - 1, r = "?"; while (lo <= hi) { const mid = (lo + hi) >> 1; if (starts[mid][0] <= line) { r = starts[mid][1]; lo = mid + 1; } else hi = mid - 1; } return r; };
const isBundle = (u) => /squeal-[^/]*\.mjs$|squeal\.mjs$/.test(u);
const label = (cf) => isBundle(cf.url) ? `${cf.functionName || "(anon)"} ${moduleOf(cf.lineNumber)}:${cf.lineNumber + 1}` : `${cf.functionName || "(anon)"} ${cf.url ? cf.url.replace(/^.*\/node_modules\//, "nm/").replace(/^node:/, "node:") : "(native)"}${cf.url ? ":" + (cf.lineNumber + 1) : ""}`;
const own = (cf) => isBundle(cf.url) && moduleOf(cf.lineNumber).startsWith("src/");
const self = new Map(), bySq = new Map(), byMod = new Map(), byNear = new Map(); let total = 0;
const add = (m, k, v) => m.set(k, (m.get(k) ?? 0) + v);
for (const f of profiles) {
  const p = JSON.parse(readFileSync(f, "utf8"));
  const walk = (n, sq, near) => {
    const here = own(n.callFrame) ? label(n.callFrame) : sq;
    const nearHere = isBundle(n.callFrame.url) ? moduleOf(n.callFrame.lineNumber) : near;
    if (n.selfSize > 0) {
      total += n.selfSize;
      add(self, label(n.callFrame), n.selfSize);
      add(bySq, here ?? "(no Squeal frame) " + label(n.callFrame), n.selfSize);
      add(byMod, isBundle(n.callFrame.url) ? moduleOf(n.callFrame.lineNumber) : (n.callFrame.url || "(native)"), n.selfSize);
      add(byNear, nearHere ?? "(no bundle frame)", n.selfSize);
    }
    for (const c of n.children) walk(c, here, nearHere);
  };
  walk(p.head, null, null);
}
const rows = (m) => [...m].sort((a, b) => b[1] - a[1]).slice(0, top).map(([k, v]) => ({ k, mb: +(v / 1048576).toFixed(1), pct: +(100 * v / total).toFixed(1) }));
const out = { totalMB: +(total / 1048576).toFixed(1), self: rows(self), bySquealFrame: rows(bySq), byModule: rows(byMod), byNearestBundleModule: rows(byNear) };
if (asJson) console.log(JSON.stringify(out));
else {
  console.log(`total sampled ${out.totalMB} MB`);
  for (const s of ["self", "bySquealFrame", "byModule", "byNearestBundleModule"]) { console.log(`\n== ${s}`); for (const r of out[s]) console.log(`${String(r.mb).padStart(9)} MB ${String(r.pct).padStart(5)}%  ${r.k}`); }
}
