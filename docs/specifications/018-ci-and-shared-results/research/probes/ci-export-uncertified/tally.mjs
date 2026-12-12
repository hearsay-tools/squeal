// Throwaway probe (research ci-export-uncertified.md): tallies the NDJSON
// that certifier-instrument.patch writes to $PROBE_OUT during `ci export`.
// Usage: node tally.mjs <probe.ndjson>
import { readFileSync } from "node:fs";
const lines = readFileSync(process.argv[2], "utf8").trim().split("\n").map((l) => JSON.parse(l));
const count = (key) => {
  const m = {};
  for (const x of lines) m[key(x)] = (m[key(x)] ?? 0) + 1;
  return m;
};
console.log("files certified by the instrumented certifier:", lines.length);
console.log("holder:", count((x) => x.holder ?? "found"));
console.log("part touched:", count((x) => String(x.touched)));
console.log("part evidence size:", count((x) => String(x.evidenceSize)));
console.log("files by reasons:", count((x) => [...new Set((x.differ ?? []).map((d) => d[1]))].sort().join("+") || "certified"));
const why = {};
const paths = {};
for (const x of lines)
  for (const [p, w] of x.differ ?? []) {
    why[w] = (why[w] ?? 0) + 1;
    paths[p] = (paths[p] ?? 0) + 1;
  }
console.log("uncertified inputs by reason:", why);
console.log("most common uncertified inputs:", Object.entries(paths).sort((a, b) => b[1] - a[1]).slice(0, 10));
const loc = lines.find((x) => x.file === "test/checkout/location.test.ts");
if (loc) console.log("test/checkout/location.test.ts:", JSON.stringify({ ...loc, part: loc.part.split("/").pop() }));
