// Throwaway: how many stored closures name each path (read-only). Usage: node fanout.mjs <store> <path>...
import { DatabaseSync } from "node:sqlite";
const [store, ...paths] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true, timeout: 2000 });
const rows = db.prepare("SELECT closure_paths FROM test_files").all();
const counts = new Map();
let total = 0;
for (const r of rows) { const ps = JSON.parse(r.closure_paths); total += ps.length; for (const p of ps) counts.set(p, (counts.get(p) ?? 0) + 1); }
console.log(JSON.stringify({ testFiles: rows.length, meanClosurePaths: Math.round(total / rows.length) }));
for (const p of paths) console.log(p, counts.get(p) ?? 0);
const src = [...counts].filter(([p]) => p.startsWith("src/") && p.endsWith(".ts")).sort((a, b) => a[1] - b[1]);
const pick = (q) => src[Math.floor(q * (src.length - 1))];
console.log("src .ts files in closures:", src.length, "p10", pick(0.1), "p50", pick(0.5), "p90", pick(0.9), "max", pick(1));
