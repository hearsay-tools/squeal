// Throwaway: tables from the probe's output directory (the sandbox's /home/user/p/wc, copied to out/).
// Usage: node summary.mjs <dir>   (prints Markdown)
import { existsSync, readdirSync, readFileSync } from "node:fs";
const dir = process.argv[2];
const lines = (f) => existsSync(f) ? readFileSync(f, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l.replace(/^WCPU /, ""))) : [];
const med = (xs) => { const s = xs.filter((x) => x !== null && x !== undefined).sort((a, b) => a - b); return s.length ? s[(s.length - 1) >> 1] : null; };
const rng = (xs) => { const s = xs.filter((x) => x !== null && x !== undefined).sort((a, b) => a - b); return s.length ? `${med(s)} (${s[0]}–${s.at(-1)})` : "–"; };
const TAGS = ["rel", "fsdir", "chokdir", "parcel", "fsdir22"];

// Question 1 and 2: starts.
const q1 = lines(`${dir}/q1/q1.jsonl`);
console.log("| variant | watches | instances | by kind | files covered by a watched dir | start: main-thread CPU ms | start: wall ms | RSS MiB |\n|---|---|---|---|---|---|---|---|");
for (const t of TAGS) {
  const r = q1.filter((x) => x.tag === t); if (!r.length) continue;
  const k = r.at(-1).w.byKind;
  console.log(`| ${t} | ${rng(r.map((x) => x.w.watches))} | ${r.at(-1).w.instances} | ${Object.entries(k).map(([a, b]) => `${a} ${b}`).join(", ")} | ${r.at(-1).w.filesCoveredByDirWatch} | ${rng(r.map((x) => Math.round(x.start.cpuMs)))} | ${rng(r.map((x) => Math.round(x.start.ms)))} | ${rng(r.map((x) => Math.round(x.w.rssKiB / 1024)))} |`);
}

// Question 3: per case. A "kept" line lists at most 150 paths, so for the 2,000-file overflow case
// the revisions' triggers are the measure, not the kept count.
// Question 3: per case, per variant: watcher kept every path? time until the last path was kept; revision trigger.
const cases = {};
for (const t of TAGS) for (const c of lines(`${dir}/${t}/cases.jsonl`)) ((cases[c.case] ??= {})[t] ??= []).push(c);
const cell = (rs) => {
  if (!rs) return "–";
  const absent = rs[0].r.noticed !== undefined && rs.every((x) => x.r.each && Object.values(x.r.each).every((e) => e.rev === "missing" && e.keptMs === null));
  const parts = rs.map((x) => {
    const r = x.r; const n = r.paths;
    const kept = r.watch?.kept ?? 0;
    const trig = r.each ? [...new Set(Object.values(r.each).map((e) => e.trigger).filter(Boolean))].join("+") : Object.keys(r.triggers ?? {}).join("+");
    const lastRev = r.each ? Math.max(...Object.values(r.each).map((e) => e.delayMs ?? -1)) : r.delayMs?.last ?? -1;
    return { kept, n, keptLast: r.watch?.lastMs ?? null, noticed: r.noticed, trig, lastRev };
  });
  const allKept = parts.every((p) => p.kept === p.n);
  const s = `${parts.map((p) => `${p.kept}/${p.n}`).join(" ")} watch; ${allKept ? `batch ${rng(parts.map((p) => p.keptLast))} ms` : "missed"}; rev ${parts.map((p) => p.noticed === p.n ? `${p.trig} ${(p.lastRev / 1000).toFixed(1)} s` : `${p.noticed}/${p.n}`).join(", ")}`;
  return absent ? `none (correct when absent): ${s}` : s;
};
console.log("\n| case | " + TAGS.join(" | ") + " |\n|---|" + TAGS.map(() => "---").join("|") + "|");
for (const [name, by] of Object.entries(cases)) console.log(`| ${name} | ${TAGS.map((t) => cell(by[t])).join(" | ")} |`);

// Question 5: rescan windows (main-thread CPU s from the new ignored directory to quiet) and update lines.
console.log("\n| variant | rescan window main-thread CPU s | update() main-thread CPU ms | update() wall ms |\n|---|---|---|---|");
for (const t of TAGS) {
  const o = `${dir}/${t}/rescan`; if (!existsSync(o)) continue;
  const w = [];
  for (const n of [1, 2, 3]) {
    const b = lines(`${o}/ignored-${n}.before`)[0], a = lines(`${o}/ignored-${n}.after`)[0];
    if (a && b) w.push(+((a.m - b.m) / 100).toFixed(2));
  }
  // Exclusions added (the rescan) only; an exclusion removed costs under 20 ms everywhere.
  const u = lines(`${dir}/${t}/updates.jsonl`).filter((x) => x.excluded > x.was);
  console.log(`| ${t} | ${rng(w)} | ${rng(u.map((x) => Math.round(x.cpuMs)))} | ${rng(u.map((x) => Math.round(x.ms)))} |`);
}
for (const f of ["recursive.jsonl"]) if (existsSync(`${dir}/${f}`)) { console.log("\n```"); console.log(readFileSync(`${dir}/${f}`, "utf8").trim()); console.log("```"); }
