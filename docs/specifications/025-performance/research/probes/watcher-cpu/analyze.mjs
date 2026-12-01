// Throwaway: one line per measured window, then per-kind medians and ranges.
// Usage: node analyze.mjs <out dir> <daemon .out log> <bundle> [store.sqlite] [--json]
import { existsSync, readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
const [dir, dlog, bundle, storeFile] = process.argv.slice(2);
const json = process.argv.includes("--json");
const marks = [];
readFileSync(bundle, "utf8").split("\n").forEach((l, i) => { const m = /^\/\/ ((?:src|node_modules)\/\S+)$/.exec(l); if (m) marks.push([i + 1, m[1]]); });
const moduleAt = (line) => { let best = "?"; for (const [n, m] of marks) { if (n <= line) best = m; else break; } return best; };
const wcpu = readFileSync(dlog, "utf8").split("\n").filter((l) => l.startsWith("WCPU ")).map((l) => JSON.parse(l.slice(5)));
const db = storeFile && existsSync(storeFile) ? new DatabaseSync(storeFile, { readOnly: true }) : null;
const firstRun = (from, to) => db?.prepare("select min(started_at) t from runs where started_at >= ? and started_at <= ?").get(from, to)?.t ?? null;
const windows = readFileSync(`${dir}/windows.jsonl`, "utf8").split("\n").filter((l) => l.startsWith("{")).map((l) => JSON.parse(l));
const read = (f) => readFileSync(f, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));
const sum = (o, keys) => keys.reduce((a, k) => a + (o?.[k] ?? 0), 0);
const LSTAT = ["p.lstat", "cb.lstat", "s.lstatSync"], STAT = ["p.stat", "cb.stat", "s.statSync"], EXISTS = ["s.existsSync"], READDIR = ["p.readdir", "cb.readdir", "s.readdirSync", "s.opendirSync"];
const rows = [];
for (const w of windows) {
  if (!existsSync(`${dir}/${w.tag}.before`)) continue; // a tag the probe spoiled (q3's checkback, a shell variable clash)
  const b = read(`${dir}/${w.tag}.before`), a = read(`${dir}/${w.tag}.after`);
  b.forEach((bb, i) => {
    const aa = a[i]; const d = (k) => (aa.c?.counts?.[k] ?? 0) - (bb.c?.counts?.[k] ?? 0);
    const dsum = (ks) => ks.reduce((x, k) => x + d(k), 0);
    const sp = {}; for (const [k, v] of Object.entries(aa.c?.spawns ?? {})) { const n = v - (bb.c?.spawns?.[k] ?? 0); if (n) sp[k] = n; }
    const sites = {}; for (const [k, v] of Object.entries(aa.c?.sites ?? {})) { const n = v - (bb.c?.sites?.[k] ?? 0); if (!n) continue; const [fn, line] = k.split(" ").length > 2 ? [k.split(" ").slice(0, -1).join(" "), k.split(" ").at(-1)] : k.split(" "); const key = `${fn} ${line === "?" ? "?" : moduleAt(+line)}`; sites[key] = (sites[key] ?? 0) + n; }
    const inW = wcpu.filter((e) => e.at >= w.start && e.at <= w.end);
    const passes = inW.filter((e) => e.k === "pass"), batches = inW.filter((e) => e.k === "batch");
    const fr = i === 0 ? firstRun(w.start, w.end) : null;
    rows.push({ tag: w.tag, kind: w.tag.replace(/-\d+$/, ""), root: bb.root, spanS: +((aa.t - bb.t) / 1000).toFixed(1), mainS: (aa.m - bb.m) / 100, procS: (aa.p - bb.p) / 100,
      lstat: dsum(LSTAT), stat: dsum(STAT), exists: dsum(EXISTS), readdir: dsum(READDIR), copyFile: d("p.copyFile"), gitSpawns: Object.entries(sp).filter(([k]) => k.startsWith("git")).reduce((x, [, v]) => x + v, 0), spawns: sp,
      passes: passes.length, passTriggers: passes.map((p) => p.trigger).join(","), passCandidates: passes.map((p) => p.candidates), batches: batches.length, batchKept: batches.reduce((x, e) => x + e.kept, 0), batchHints: batches.reduce((x, e) => x + e.hints, 0),
      passWallMs: passes.map((p) => Math.round(p.gitMs + p.candMs + p.emitMs)), firstTestMs: fr === null ? null : fr - w.start, quiet: w.quiet, sites });
  });
}
const med = (xs) => { const s = xs.filter((x) => x !== null).sort((x, y) => x - y); if (!s.length) return null; const m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const rng = (xs) => { const s = xs.filter((x) => x !== null); return s.length ? `${Math.min(...s)}–${Math.max(...s)}` : "-"; };
if (json) { console.log(JSON.stringify(rows)); process.exit(0); }
for (const r of rows) console.log(JSON.stringify({ ...r, sites: undefined }));
console.log("\nper kind (changed daemon first root): median (range)");
const kinds = [...new Set(rows.map((r) => `${r.kind}|${r.root}`))];
for (const k of kinds) {
  const rs = rows.filter((r) => `${r.kind}|${r.root}` === k);
  const f = (key) => `${med(rs.map((r) => r[key]))} (${rng(rs.map((r) => r[key]))})`;
  console.log(`${k}: n=${rs.length} main ${f("mainS")} s, proc ${f("procS")} s, span ${f("spanS")} s, lstat ${f("lstat")}, exists ${f("exists")}, stat ${f("stat")}, readdir ${f("readdir")}, git ${f("gitSpawns")}, passes ${f("passes")}, batches ${f("batches")} kept ${f("batchKept")}, firstTest ${f("firstTestMs")} ms`);
}
