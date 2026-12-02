// Throwaway: one counting life's wasted work (the waste layer's snapshots). For each SQL statement:
// calls, ms, writes that changed no row, writes whose parameters (timestamps left out) repeat an
// earlier write of the statement, reads whose result equals the last read with the same
// parameters; for each deflate/inflate/hash site (bundle line mapped to its source module): calls,
// bytes, ms and inputs seen before at that site. "wasteMs" is the statement's or site's mean time
// times its wasted calls: only the call itself, not what the caller computed for it.
// Usage: node waste-summary.mjs <bundle.mjs> <waste.json> [<waste-before.json>] [--top N] [--json]
import { readFileSync } from "node:fs";
const args = process.argv.slice(2);
const top = Number(args.includes("--top") ? args[args.indexOf("--top") + 1] : 30);
const files = args.filter((a, i) => !a.startsWith("--") && args[i - 1] !== "--top");
const [bundle, endFile, startFile] = files;
const lines = readFileSync(bundle, "utf8").split("\n");
const starts = [];
lines.forEach((l, i) => { const m = /^\/\/ ((?:src|node_modules)\/\S+)$/.exec(l); if (m) starts.push([i + 1, m[1]]); });
const moduleOf = (line) => { let r = "?"; for (const [s, m] of starts) { if (s <= line) r = m; else break; } return r; };
const end = JSON.parse(readFileSync(endFile, "utf8"));
const start = startFile ? JSON.parse(readFileSync(startFile, "utf8")) : { sql: {}, site: {} };
const minus = (a, b) => { const o = {}; for (const k of Object.keys(a)) o[k] = +(a[k] - (b?.[k] ?? 0)).toFixed(2); return o; };
const sql = Object.entries(end.sql).map(([q, v]) => ({ q: q.replace(/\s+/g, " ").slice(0, 160), ...minus(v, start.sql[q]) })).filter((r) => r.n > 0);
for (const r of sql) { const wasted = /^\s*(INSERT|UPDATE|DELETE|REPLACE)/i.test(r.q) ? Math.max(r.zero, r.repeat) : r.sameRead; r.wasted = wasted; r.wasteMs = +(r.n ? r.ms * wasted / r.n : 0).toFixed(1); r.ms = +r.ms.toFixed(1); }
const site = Object.entries(end.site).map(([k, v]) => { const [kind, line] = k.split("@"); return { kind, line: Number(line), module: moduleOf(Number(line)), ...minus(v, start.site[k]) }; }).filter((r) => r.n > 0);
for (const r of site) { r.wasteMs = +(r.n ? r.ms * r.repeat / r.n : 0).toFixed(1); r.ms = +r.ms.toFixed(1); r.mb = +(r.bytes / 1048576).toFixed(1); delete r.bytes; }
const totals = { sqlCalls: sql.reduce((a, r) => a + r.n, 0), sqlMs: +sql.reduce((a, r) => a + r.ms, 0).toFixed(0), sqlWasteMs: +sql.reduce((a, r) => a + r.wasteMs, 0).toFixed(0), siteMs: +site.reduce((a, r) => a + r.ms, 0).toFixed(0), siteWasteMs: +site.reduce((a, r) => a + r.wasteMs, 0).toFixed(0) };
const out = { totals, sqlByWaste: sql.sort((a, b) => b.wasteMs - a.wasteMs).slice(0, top), sqlByCalls: [...sql].sort((a, b) => b.n - a.n).slice(0, top), sites: site.sort((a, b) => b.ms - a.ms).slice(0, top) };
if (args.includes("--json")) console.log(JSON.stringify(out));
else {
  console.log(JSON.stringify(totals));
  console.log("\n== SQL by wasted ms (n, ms, zero-change writes, repeated writes, same reads)");
  for (const r of out.sqlByWaste) console.log(`${String(r.wasteMs).padStart(8)} ms of ${String(r.ms).padStart(8)}  n=${r.n} zero=${r.zero} repeat=${r.repeat} sameRead=${r.sameRead} rows=${r.rows}  ${r.q}`);
  console.log("\n== SQL by calls");
  for (const r of out.sqlByCalls.slice(0, 15)) console.log(`${String(r.n).padStart(8)} calls ${String(r.ms).padStart(8)} ms zero=${r.zero} repeat=${r.repeat} sameRead=${r.sameRead}  ${r.q}`);
  console.log("\n== deflate/inflate/hash sites");
  for (const r of out.sites) console.log(`${String(r.ms).padStart(8)} ms n=${r.n} repeat=${r.repeat} (${r.wasteMs} ms) ${r.mb} MB ${r.kind} ${r.module}:${r.line}`);
}
