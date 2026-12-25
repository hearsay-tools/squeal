// Throwaway probe for spec 032 `research/runner-branches.md`.
// Usage: node check.mjs <commit> [--table]
// Lists every line of the engine's assembly, outside assembly/host, that asks which
// runner or host it has, and compares the lines with branches.tsv by file and text,
// so that a moved line still matches. Exit 1 when a line has no class or is gone.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const [commit, mode] = process.argv.slice(2);
if (!commit) throw new Error("usage: node check.mjs <commit> [--table]");
const ROOT = "rust/crates/squeal-engine/src/assembly/";
// A is the pattern behind the first count of 95 lines in 24 files. B is what A misses.
const PATTERNS = {
  A: String.raw`(Host|Spec)::(Js|Routed|Pytest|Container|Process)|HostRunner::|\.routed\b|if routed`,
  B: String.raw`Host::Failed|native\.is_(none|some)|RemoteRunner::|remote\.python|\["nodeTest"`,
};
const PROTECTED = /^(confirm|standing|status|drive|rest|quiet)\.rs$/;

function hits(pattern) {
  const out = execFileSync("git", ["grep", "-nE", pattern, commit, "--", `:(top)${ROOT}`], {
    encoding: "utf8",
    maxBuffer: 1 << 26,
  });
  return out
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [, file, number, text] = line.match(/^[^:]+:([^:]+):(\d+):(.*)$/);
      return { file: file.slice(ROOT.length), line: Number(number), text: text.trim() };
    })
    .filter((h) => !h.file.startsWith("host/") && !h.text.startsWith("//"));
}

const at = (h) => `${h.file}:${h.line}`;
const a = hits(PATTERNS.A).map((h) => ({ ...h, set: "A" }));
const inA = new Set(a.map(at));
const found = [...a, ...hits(PATTERNS.B).filter((h) => !inA.has(at(h))).map((h) => ({ ...h, set: "B" }))];

const rows = readFileSync(new URL("branches.tsv", import.meta.url), "utf8")
  .split("\n")
  .slice(1)
  .filter(Boolean)
  .map((line) => {
    const [set, file, number, kind, name, text] = line.split("\t");
    return { set, file, line: Number(number), kind, name, text };
  });

const key = (h) => `${h.set}\t${h.file}\t${h.text}`;
const open = new Map();
for (const row of rows) open.set(key(row), [...(open.get(key(row)) ?? []), row]);
const missing = found.filter((h) => !open.get(key(h))?.shift());
const gone = [...open.values()].flat();

const count = (list, by) => {
  const n = new Map();
  for (const x of list) n.set(by(x), (n.get(by(x)) ?? 0) + 1);
  return [...n].sort((x, y) => y[1] - x[1]);
};
for (const set of ["A", "B"]) {
  const of = found.filter((h) => h.set === set);
  console.log(`${set}: ${of.length} lines in ${new Set(of.map((h) => h.file)).size} files`);
  const mine = rows.filter((r) => r.set === set);
  console.log(`   ${count(mine, (r) => r.kind).map(([k, n]) => `${k} ${n}`).join(", ")}`);
  console.log(`   in protected files: ${mine.filter((r) => PROTECTED.test(r.file)).length}`);
}
if (mode === "--table") {
  for (const kind of ["runner-fact", "place-fact", "operation", "exception"]) {
    const of = rows.filter((r) => r.kind === kind);
    console.log(`\n| ${kind} | Lines | Where |\n| --- | --- | --- |`);
    for (const [name, n] of count(of, (r) => r.name)) {
      const files = new Map();
      for (const r of of.filter((x) => x.name === name))
        files.set(r.file, [...(files.get(r.file) ?? []), r.line]);
      const where = [...files].map(([f, l]) => `\`${f}\` ${l.join(", ")}`).join("; ");
      console.log(`| \`${name}\` | ${n} | ${where} |`);
    }
  }
}
for (const h of missing) console.log(`NOT CLASSIFIED ${h.set} ${at(h)}: ${h.text}`);
for (const r of gone) console.log(`GONE ${r.set} ${at(r)} (${r.kind} ${r.name}): ${r.text}`);
process.exitCode = missing.length + gone.length > 0 ? 1 : 0;
