// Throwaway (sandbox only): per-walk cost of each encoding option of question 5, on real walks.
// Reads up to N stored walks from a probe store (read-only), rebuilds each walk's imports list as a
// runner part delivers it, then times on the main thread, R rounds each:
//   encode   JSON + deflateRawSync, as encodeImports does today;
//   json     JSON.stringify only (what a reuse hit still pays);
//   exists   the SELECT a skip-when-stored check adds, on the same store;
//   async    deflateRaw on libuv's pool: the main thread pays JSON + the call, not the deflate.
// Usage: node bench-encode.mjs <store.sqlite> [N] [R]
import { DatabaseSync } from "node:sqlite";
import { deflateRaw, deflateRawSync, inflateRawSync } from "node:zlib";
import { promisify } from "node:util";
const [store, nArg = "800", rArg = "5"] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true, timeout: 5000 });
const rows = db.prepare("SELECT project, path, key, imports FROM test_file_imports LIMIT ?").all(Number(nArg));
const walks = rows.map((r) => ({
  ...r,
  imports: JSON.parse(inflateRawSync(r.imports).toString("utf8")).map(([path, s, d]) => ({ path, static: s, dynamic: d })),
}));
const entriesOf = (imports) => [...new Map(imports.map((f) => [f.path, [f.path, f.static, f.dynamic]])).values()];
const cpu = () => { const u = process.cpuUsage(); return (u.user + u.system) / 1e3; };
const time = (f) => { const c = cpu(); const t = performance.now(); f(); return { wallMs: performance.now() - t, cpuMs: cpu() - c }; };
const per = (x) => +(x / walks.length).toFixed(3);
const out = { walks: walks.length, meanEntries: Math.round(walks.reduce((a, w) => a + w.imports.length, 0) / walks.length), meanBytes: Math.round(rows.reduce((a, r) => a + r.imports.length, 0) / rows.length), rounds: [] };
const sel = db.prepare("SELECT 1 AS found FROM test_file_imports WHERE project = ? AND path = ? AND key = ?");
const z = promisify(deflateRaw);
for (let r = 0; r < Number(rArg); r++) {
  const encode = time(() => { for (const w of walks) deflateRawSync(JSON.stringify(entriesOf(w.imports))); });
  const json = time(() => { for (const w of walks) JSON.stringify(entriesOf(w.imports)); });
  const exists = time(() => { for (const w of walks) sel.get(w.project, w.path, w.key); });
  // Main-thread time of the async variant: the synchronous part of issuing each call (JSON and the
  // call), measured as wall time of the loop that issues them; the deflates then run on the pool.
  let pending;
  const asyncIssue = time(() => { pending = walks.map((w) => z(JSON.stringify(entriesOf(w.imports)))); });
  const t = performance.now(); await Promise.all(pending); const asyncDoneMs = performance.now() - t;
  out.rounds.push({ encodeMs: per(encode.wallMs), jsonMs: per(json.wallMs), existsMs: per(exists.wallMs), asyncIssueMs: per(asyncIssue.wallMs), asyncSettleMs: per(asyncDoneMs) });
}
const med = (k) => { const s = out.rounds.map((r) => r[k]).sort((a, b) => a - b); return s[s.length >> 1]; };
out.median = Object.fromEntries(["encodeMs", "jsonMs", "existsMs", "asyncIssueMs", "asyncSettleMs"].map((k) => [k, med(k)]));
console.log(JSON.stringify(out));
