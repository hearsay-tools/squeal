// Throwaway: summarizes watcher-pass-bench windows (no patch.mjs WCPU lines required).
// Usage: node analyze.mjs <out dir> [--json]
import { existsSync, readFileSync } from "node:fs";

const dir = process.argv[2];
const json = process.argv.includes("--json");

const windows = readFileSync(`${dir}/windows.jsonl`, "utf8")
  .split("\n")
  .filter((l) => l.startsWith("{"))
  .map((l) => JSON.parse(l));
const read = (f) =>
  readFileSync(f, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((l) => JSON.parse(l));

const LSTAT_ASYNC = ["p.lstat", "cb.lstat"];
const LSTAT_SYNC = ["s.lstatSync"];
const LSTAT = [...LSTAT_ASYNC, ...LSTAT_SYNC];
const STAT = ["p.stat", "cb.stat", "s.statSync"];
const EXISTS = ["s.existsSync"];
const READDIR = ["p.readdir", "cb.readdir", "s.readdirSync", "s.opendirSync"];

const rows = [];
for (const w of windows) {
  if (!existsSync(`${dir}/${w.tag}.before`) || !existsSync(`${dir}/${w.tag}.after`)) continue;
  const b = read(`${dir}/${w.tag}.before`);
  const a = read(`${dir}/${w.tag}.after`);
  b.forEach((bb, i) => {
    const aa = a[i];
    const d = (k) => (aa.c?.counts?.[k] ?? 0) - (bb.c?.counts?.[k] ?? 0);
    const dsum = (ks) => ks.reduce((x, k) => x + d(k), 0);
    const sp = {};
    for (const [k, v] of Object.entries(aa.c?.spawns ?? {})) {
      const n = v - (bb.c?.spawns?.[k] ?? 0);
      if (n) sp[k] = n;
    }
    const kind = w.tag.replace(/-\d+$/, "");
    const isPass10 = kind.endsWith("-pass10");
    const mainS = (aa.m - bb.m) / 100;
    const procS = (aa.p - bb.p) / 100;
    const lstat = dsum(LSTAT);
    rows.push({
      tag: w.tag,
      kind,
      root: bb.root,
      pid: bb.pid,
      pidMatch: bb.pid === aa.pid,
      countsPresent: Boolean(bb.c && aa.c),
      spanS: +((aa.t - bb.t) / 1000).toFixed(2),
      actionS: +((w.actionEnd - w.start) / 1000).toFixed(2),
      mainS: +mainS.toFixed(2),
      procS: +procS.toFixed(2),
      mainPerPassS: isPass10 ? +(mainS / 10).toFixed(4) : null,
      procPerPassS: isPass10 ? +(procS / 10).toFixed(4) : null,
      lstat,
      lstatAsync: dsum(LSTAT_ASYNC),
      lstatSync: dsum(LSTAT_SYNC),
      lstatPerPass: isPass10 ? +(lstat / 10).toFixed(1) : null,
      stat: dsum(STAT),
      exists: dsum(EXISTS),
      readdir: dsum(READDIR),
      copyFile: d("p.copyFile"),
      gitSpawns: Object.entries(sp)
        .filter(([k]) => k.startsWith("git"))
        .reduce((x, [, v]) => x + v, 0),
      spawns: sp,
      quiet: w.quiet,
    });
  });
}

const med = (xs) => {
  const s = xs.filter((x) => x !== null).sort((x, y) => x - y);
  if (!s.length) return null;
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : +((s[m - 1] + s[m]) / 2).toFixed(4);
};
const rng = (xs) => {
  const s = xs.filter((x) => x !== null);
  return s.length ? `${Math.min(...s)}–${Math.max(...s)}` : "-";
};

if (json) {
  console.log(JSON.stringify(rows, null, 2));
  process.exit(0);
}
for (const r of rows) console.log(JSON.stringify(r));
console.log("\nper kind: median (range)");
const kinds = [...new Set(rows.map((r) => r.kind))];
for (const k of kinds) {
  const rs = rows.filter((r) => r.kind === k);
  const f = (key) => `${med(rs.map((r) => r[key]))} (${rng(rs.map((r) => r[key]))})`;
  const perPass = k.endsWith("-pass10")
    ? ` | per-pass: main ${f("mainPerPassS")} s, proc ${f("procPerPassS")} s, lstat ${f("lstatPerPass")}`
    : "";
  console.log(
    `${k}: n=${rs.length} main ${f("mainS")} s, proc ${f("procS")} s, action ${f("actionS")} s, span ${f("spanS")} s, lstat ${f("lstat")} (async ${f("lstatAsync")}, sync ${f("lstatSync")}), exists ${f("exists")}, stat ${f("stat")}, readdir ${f("readdir")}, git ${f("gitSpawns")}${perPass}`,
  );
}
