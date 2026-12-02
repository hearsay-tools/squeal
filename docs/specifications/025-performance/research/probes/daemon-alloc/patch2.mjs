// Throwaway (sandbox only): writes patched copies of the 0.1.735 plugin bundle next to it,
// squeal-<variant>.mjs. Unlike ../daemon-busy/patch.mjs, no layer is on by default, so a life
// measures the release's own allocations. Layers, joined with "+":
//   gc     one `DGC [[epochMs,kind,ms],...]` line per batch of perf_hooks gc entries and one
//          `DMEM {...}` line every 5 s (rss, heapTotal, heapUsed, external, arrayBuffers); both on
//          stderr, which the probe's daemon log holds. Active only in the daemon process.
//   waste  counts for question 4, written every 10 s to $DALLOC_WASTE (JSON): per SQL statement
//          calls, ms, rows changed 0, writes whose parameters (epoch-ms numbers left out) repeat an
//          earlier write of the same statement, reads whose parameters and result repeat the last
//          read of the same parameters; per bundle line, deflate/inflate/createHash calls, bytes,
//          ms and inputs seen before at that line. Costs CPU: counting lives only.
//   Options of question 2 and 3 (prototypes) are added below as they are written.
// Usage: node patch2.mjs <dist/cli/squeal.mjs> <variant>...
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
const [bundle, ...variants] = process.argv.slice(2);
const src = readFileSync(bundle, "utf8");
import { OPTIONS as extra } from "./options.mjs";
const GUARD = `(process.argv[2] === "daemon")`;
const GC = `
if (${GUARD}) {
  const { PerformanceObserver, performance: __p } = process.getBuiltinModule("node:perf_hooks");
  const __o = new PerformanceObserver((list) => {
    const e = list.getEntries().map((x) => [Math.round(__p.timeOrigin + x.startTime), x.detail?.kind ?? x.kind, +x.duration.toFixed(3)]);
    process.stderr.write("DGC " + JSON.stringify(e) + "\\n");
  });
  __o.observe({ entryTypes: ["gc"] });
  const __mem = () => { const m = process.memoryUsage(); process.stderr.write("DMEM " + JSON.stringify({ t: Date.now(), rss: m.rss, ht: m.heapTotal, hu: m.heapUsed, ext: m.external, ab: m.arrayBuffers, km: globalThis.__kmHits ?? 0 }) + "\\n"); };
  __mem(); setInterval(__mem, 5000).unref();
}
`;
const WASTE = `
if (${GUARD} && process.env.DALLOC_WASTE) {
  const __PRE_LINES = new Error().stack.split("\\n").map((l) => /squeal-[^/]*\\.mjs:(\\d+)/.exec(l)?.[1]).find(Boolean) * 1 + 60;
  const __c = process.getBuiltinModule("node:crypto"), __z = process.getBuiltinModule("node:zlib"), __sq = process.getBuiltinModule("node:sqlite"), __fs = process.getBuiltinModule("node:fs");
  const __ph = __c.createHash.bind(__c);
  const W = globalThis.__waste = { sql: {}, site: {} };
  const seen = new Map(), lastRead = new Map(), siteSeen = new Map();
  const h = (s) => __ph("sha1").update(s).digest("base64");
  const pkey = (args) => h(args.map((a) => a instanceof Uint8Array ? "b" + h(a) : typeof a === "number" && a > 1e12 && a < 1e13 ? "T" : typeof a === "object" && a !== null ? JSON.stringify(a, (k, v) => typeof v === "number" && v > 1e12 && v < 1e13 ? "T" : v) : String(a)).join("\\u0001"));
  const rkey = (r) => h(JSON.stringify(r, (k, v) => v instanceof Uint8Array ? "b" + h(v) : typeof v === "bigint" ? String(v) : v) ?? "u");
  const S = (sql) => W.sql[sql] ??= { n: 0, ms: 0, zero: 0, repeat: 0, sameRead: 0, rows: 0 };
  const P = __sq.StatementSync.prototype;
  for (const m of ["run", "get", "all"]) {
    const orig = P[m];
    P[m] = function (...args) {
      const t = performance.now(); const r = orig.apply(this, args); const ms = performance.now() - t;
      const s = S(this.sourceSQL); s.n++; s.ms += ms;
      if (m === "run") {
        if (Number(r.changes) === 0) s.zero++; s.rows += Number(r.changes);
        let set = seen.get(this.sourceSQL); if (set === undefined) seen.set(this.sourceSQL, set = new Set());
        const k = pkey(args); if (set.has(k)) s.repeat++; else set.add(k);
      } else {
        if (m === "all") s.rows += r.length; else if (r !== undefined) s.rows++;
        const k = this.sourceSQL + "\\u0002" + pkey(args); const rk = rkey(r);
        if (lastRead.get(k) === rk) s.sameRead++; lastRead.set(k, rk);
      }
      return r;
    };
  }
  // The first bundle frame below this preamble (the wrappers' own frames are in it).
  const site = () => { for (const l of new Error().stack.split("\\n").slice(2, 12)) { const m = /squeal-[^/]*\\.mjs:(\\d+):\\d+\\)?$/.exec(l); if (m && Number(m[1]) > __PRE_LINES) return m[1]; } return "?"; };
  const tally = (kind, bytes, ms, inputKey) => {
    const k = kind + "@" + site(); const s = W.site[k] ??= { n: 0, bytes: 0, ms: 0, repeat: 0 };
    s.n++; s.bytes += bytes; s.ms += ms;
    let set = siteSeen.get(k); if (set === undefined) siteSeen.set(k, set = new Set());
    if (set.has(inputKey)) s.repeat++; else set.add(inputKey);
  };
  for (const name of ["deflateRawSync", "inflateRawSync"]) {
    const orig = __z[name];
    __z[name] = function (buf, ...rest) { const t = performance.now(); const r = orig.call(this, buf, ...rest); tally(name, buf.length, performance.now() - t, h(buf)); return r; };
  }
  __c.createHash = function (alg, ...rest) {
    const hh = __ph(alg, ...rest); const od = hh.digest.bind(hh), ou = hh.update.bind(hh); let bytes = 0; const t0 = performance.now();
    hh.update = (d, enc) => { bytes += typeof d === "string" ? Buffer.byteLength(d, enc) : d.length; ou(d, enc); return hh; };
    hh.digest = (enc) => { const r = od(enc); tally("hash", bytes, performance.now() - t0, Buffer.isBuffer(r) ? r.toString("hex") : String(r)); return r; };
    return hh;
  };
  process.getBuiltinModule("node:module").syncBuiltinESMExports();
  let last = "";
  setInterval(() => { const j = JSON.stringify({ t: Date.now(), ...W }); if (j !== last) { __fs.writeFileSync(process.env.DALLOC_WASTE, j); last = j; } }, 10000).unref();
}
`;
export const LAYERS = {
  gc: (t) => t.replace("#!/usr/bin/env node\n", "#!/usr/bin/env node\n" + GC),
  waste: (t) => t.replace("#!/usr/bin/env node\n", "#!/usr/bin/env node\n" + WASTE),
};
for (const v of variants) {
  let t = src;
  for (const part of v.split("+").filter((p) => p !== "base")) {
    const f = LAYERS[part] ?? extra[part];
    if (!f) throw new Error(`unknown layer ${part}`);
    t = f(t);
  }
  writeFileSync(join(dirname(bundle), `squeal-${v}.mjs`), t);
  console.log(`wrote squeal-${v}.mjs`);
}
