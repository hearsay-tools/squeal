// Throwaway probe for row 026-63 (see README.md): median and worst per kind of run in a series.jsonl.
import { readFileSync } from "node:fs";
const lines = readFileSync(process.argv[2], "utf8").trim().split("\n").map((l) => JSON.parse(l));
const groups = new Map();
for (const l of lines) {
  if (l.label === undefined) continue;
  const kind = l.label.replace(/^r\d+ /, "");
  if (!groups.has(kind)) groups.set(kind, []);
  groups.get(kind).push(l);
}
const med = (xs) => { const s = [...xs].sort((a, b) => a - b); return s.length === 0 ? null : s[Math.floor((s.length - 1) / 2)]; };
const max = (xs) => (xs.length === 0 ? null : Math.max(...xs));
const f = (xs) => `${med(xs)} / ${max(xs)}`;
console.log("| run | n | start ms | environment ms | testFiles ms | closure ms | closed ms | wall ms | peak private MB | peak PSS MB | load1 range | files |");
console.log("|---|---|---|---|---|---|---|---|---|---|---|---|");
for (const [kind, ls] of groups) {
  const v = (k) => ls.map((l) => l[k]).filter((x) => typeof x === "number");
  const pk = (k) => ls.map((l) => (l.peak === undefined ? NaN : Math.max(0, ...Object.values(l.peak).map((p) => p[k])))).filter((x) => !Number.isNaN(x));
  const loads = v("load1");
  console.log(`| ${kind} | ${ls.length} | ${v("startMs").length ? f(v("startMs")) : ""} | ${v("environmentMs").length ? f(v("environmentMs")) : ""} | ${v("testFilesMs").length ? f(v("testFilesMs")) : ""} | ${v("closureMs").length ? f(v("closureMs")) : ""} | ${v("closedMs").length ? f(v("closedMs")) : ""} | ${v("wallMs").length ? f(v("wallMs")) : ""} | ${pk("privMb").length ? f(pk("privMb")) : ""} | ${pk("pssMb").length ? f(pk("pssMb")) : ""} | ${Math.min(...loads).toFixed(1)}-${Math.max(...loads).toFixed(1)} | ${v("files").length ? [...new Set(v("files"))].join(",") : ""} |`);
}
