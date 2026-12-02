// Throwaway: Markdown tables from this probe's output directory (the sandbox's /home/user/p/wc, copied
// to out/), as ../watch-count/summary.mjs for the tags bef, aft, bef22, aft22. Medians, ranges in brackets.
// Usage: node summary.mjs <dir>
import { existsSync, readFileSync } from "node:fs";
const dir = process.argv[2];
const lines = (f) => existsSync(f) ? readFileSync(f, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l.replace(/^WCPU /, ""))) : [];
const sorted = (xs) => xs.filter((x) => x !== null && x !== undefined).sort((a, b) => a - b);
const med = (xs) => { const s = sorted(xs); return s.length ? s[(s.length - 1) >> 1] : null; };
const rng = (xs) => { const s = sorted(xs); return s.length ? `${med(s)} (${s[0]}–${s.at(-1)})` : "–"; };
const TAGS = ["bef", "aft", "bef22", "aft22", "rep"];

// Starts on /home/user/q1: watches by kind, the watch line, the first pass. q1: all.sh's rounds;
// q1rep: rep.sh's rounds (aft and rep alternating, later the same day).
for (const sub of ["q1", "q1rep"]) {
const q1 = lines(`${dir}/${sub}/q1.jsonl`); if (!q1.length) continue;
console.log(`\n${sub}:\n`);
console.log("| tag | starts | watches | instances | by kind | file watches covered by their directory's | start: main-thread CPU ms (around watch) | start: scan's own CPU ms | start: wall ms | first pass candMs | RSS MiB 30 s after |\n|---|---|---|---|---|---|---|---|---|---|---|");
for (const t of TAGS) {
  const r = q1.filter((x) => x.tag === t); if (!r.length) continue;
  const k = r.at(-1).w.byKind;
  console.log(`| ${t} | ${r.length} | ${rng(r.map((x) => x.w.watches))} | ${r.at(-1).w.instances} | ${Object.entries(k).map(([a, b]) => `${a} ${b}`).join(", ")} | ${r.at(-1).w.filesCoveredByDirWatch} | ${rng(r.map((x) => Math.round(x.start.cpuMs)))} | ${t.startsWith("aft") || t === "rep" ? rng(r.map((x) => Math.round(x.start.scanCpuMs))) : "–"} | ${rng(r.map((x) => Math.round(x.start.ms)))} | ${rng(r.map((x) => Math.round(x.pass?.candMs)))} | ${rng(r.map((x) => Math.round(x.w.rssKiB / 1024)))} |`);
}
}

// Every edit case: kept by a watch batch, and when the revision held each path.
const cases = {};
for (const t of TAGS) for (const c of lines(`${dir}/${t}/cases.jsonl`)) ((cases[c.case] ??= {})[t] ??= []).push(c);
const cell = (rs) => {
  if (!rs) return "–";
  const absent = rs.every((x) => x.r.each && Object.values(x.r.each).every((e) => e.rev === "missing" && e.keptMs === null));
  const parts = rs.map((x) => {
    const r = x.r; const n = r.paths; const kept = r.watch?.kept ?? 0;
    const trig = r.each ? [...new Set(Object.values(r.each).map((e) => e.trigger).filter(Boolean))].join("+") : Object.keys(r.triggers ?? {}).join("+");
    const lastRev = r.each ? Math.max(...Object.values(r.each).map((e) => e.delayMs ?? -1)) : r.delayMs?.last ?? -1;
    return { kept, n, keptLast: r.watch?.lastMs ?? null, noticed: r.noticed, trig, lastRev };
  });
  const allKept = parts.every((p) => p.kept === p.n);
  const s = `${parts.map((p) => `${p.kept}/${p.n}`).join(" ")} watch; ${allKept ? `batch ${rng(parts.map((p) => p.keptLast))} ms` : "missed"}; rev ${parts.map((p) => p.noticed === p.n ? `${p.trig} ${(p.lastRev / 1000).toFixed(1)} s` : `${p.noticed}/${p.n}`).join(", ")}`;
  return absent ? `none (correct when absent): ${s}` : s;
};
const caseTags = TAGS.filter((t) => existsSync(`${dir}/${t}/cases.jsonl`));
console.log("\n| case | " + caseTags.join(" | ") + " |\n|---|" + caseTags.map(() => "---").join("|") + "|");
for (const [name, by] of Object.entries(cases)) console.log(`| ${name} | ${caseTags.map((t) => cell(by[t])).join(" | ")} |`);

// One new exclusion: update() lines that add an exclusion, and the rescan windows (a new ignored directory).
console.log("\n| tag | update() adding an exclusion: main-thread CPU ms | update() wall ms | n | rescan window: main-thread CPU s | rescan window: wall s to quiet |\n|---|---|---|---|---|---|");
for (const t of TAGS) {
  const o = `${dir}/${t}/rescan`; if (!existsSync(o)) continue;
  const cpu = [], wall = [];
  for (const n of [1, 2, 3]) {
    const b = lines(`${o}/ignored-${n}.before`)[0], a = lines(`${o}/ignored-${n}.after`)[0];
    if (a && b) cpu.push(+((a.m - b.m) / 100).toFixed(2));
  }
  for (const w of lines(`${o}/windows.jsonl`)) wall.push(+((w.end - w.start) / 1000).toFixed(1));
  const u = lines(`${dir}/${t}/updates.jsonl`).filter((x) => x.excluded > x.was);
  console.log(`| ${t} | ${rng(u.map((x) => +x.cpuMs.toFixed(1)))} | ${rng(u.map((x) => +x.ms.toFixed(1)))} | ${u.length} | ${rng(cpu)} | ${rng(wall)} |`);
}

// The limit run.
const lim = Object.fromEntries(TAGS.map((t) => [t, lines(`${dir}/limit-${t}/watches.jsonl`)]).filter(([, v]) => v.length));
for (const [t, rows] of Object.entries(lim)) {
  console.log(`\nLimit run, ${t}: ${rows.length} daemons; totals ${readFileSync(`${dir}/limit-${t}/totals.json`, "utf8").trim()}`);
  console.log("\n| root | watches | instances | refused note logged | start CPU ms |\n|---|---|---|---|---|");
  for (const r of rows) console.log(`| ${r.root} | ${r.w.watches} | ${r.w.instances} | ${r.refusedLogged} | ${Math.round(r.start?.cpuMs ?? NaN)} |`);
  const ed = lines(`${dir}/limit-${t}/edits.jsonl`);
  if (ed.length) {
    console.log("\n| root | write | trigger | write to revision s | kept by a watch batch ms |\n|---|---|---|---|---|");
    for (const e of ed) { const x = e.r.each["docs/probe/w.md"]; console.log(`| ${e.root} | ${e.n} | ${x.trigger ?? "missing"} | ${x.delayMs === undefined ? "–" : (x.delayMs / 1000).toFixed(2)} | ${x.keptMs ?? "–"} |`); }
  }
}
