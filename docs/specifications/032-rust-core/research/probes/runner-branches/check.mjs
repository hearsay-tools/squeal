// Throwaway probe for spec 032 `research/runner-branches.md`.
// Usage: node check.mjs <commit> [--table]
// Lists every line of the engine's assembly, outside assembly/host, that asks which
// runner or host it has, and compares the lines with branches.tsv by file and text,
// so that a moved line still matches. The second tranche, set C, does the same for the
// other crates and crates.tsv. Exit 1 when a line has no class or is gone.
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
// The second tranche: every crate's src, without the first tranche's root.
const CRATES = "rust/crates/";
const NAMES = String.raw`HostRunner::|RemoteRunner::|REMOTE_RUNNERS|\bKind::(Vitest|NodeTest|Pytest|Jest)|runners::|"(vitest|jest|node-test|pytest|nodeTest)"`;
const PROTECTED_CRATES = /^squeal-(hooks|store|scheduler|wire)\//;

const git = (...args) => execFileSync("git", args, { encoding: "utf8", maxBuffer: 1 << 26 });

function hits(pattern, root = ROOT) {
  const out = git("grep", "--full-name", "-nE", pattern, commit, "--", `:(top)${root}`);
  return out
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [, file, number, text] = line.match(/^[^:]+:([^:]+):(\d+):(.*)$/);
      return { file: file.slice(root.length), line: Number(number), text: text.trim() };
    })
    .filter((h) => !h.file.startsWith("host/") && !h.text.startsWith("//"));
}

// Whether a line is in a `#[cfg(test)]` item or a `#[test]` function. rustfmt closes an
// item at the indentation it opened with, so no brace is counted.
const sources = new Map();
function source(file) {
  if (!sources.has(file)) sources.set(file, git("show", `${commit}:${CRATES}${file}`).split("\n"));
  return sources.get(file);
}
function inTest(h) {
  const lines = source(h.file);
  for (let i = 0; i < h.line; i++) {
    const indent = lines[i].match(/^(\s*)#\[(?:cfg\(test\)|test)\]/)?.[1];
    if (indent === undefined) continue;
    let open = i + 1;
    while (/^\s*#\[/.test(lines[open])) open++;
    let end = open;
    if (!/[;}]\s*$/.test(lines[open]))
      while (end < lines.length && !new RegExp(`^${indent}[}\\])]+[;,]?\\s*$`).test(lines[end])) end++;
    if (h.line - 1 <= end) return true;
  }
  return false;
}
// A whole file is a test when its parent declares it `#[cfg(test)] mod name;`.
const testFiles = new Set();
let attribute = false;
for (const line of git("grep", "--full-name", "-nE", "-A3", String.raw`#\[cfg\(test\)\]`, commit, "--", `:(top)${CRATES}`).split("\n")) {
  const m = line.match(/^[^:]+:rust\/crates\/(.+\.rs)[-:]\d+[-:]\s*(.*)$/);
  if (m?.[2].startsWith("#[")) {
    attribute ||= m[2].startsWith("#[cfg(test)]");
    continue;
  }
  const name = attribute && m?.[2].match(/^(?:pub(?:\([^)]*\))? )?mod (\w+);/)?.[1];
  attribute = false;
  if (!name) continue;
  const own = /(^|\/)(lib|main|mod)\.rs$/.test(m[1]);
  testFiles.add(`${own ? m[1].replace(/\/[^/]+$/, "") : m[1].replace(/\.rs$/, "")}/${name}`);
}
const isTestFile = (file) =>
  /\/tests?(\.rs|\/)/.test(file) || [...testFiles].some((t) => file === `${t}.rs` || file.startsWith(`${t}/`));

const at = (h) => `${h.file}:${h.line}`;
const a = hits(PATTERNS.A).map((h) => ({ ...h, set: "A" }));
const inA = new Set(a.map(at));
const found = [...a, ...hits(PATTERNS.B).filter((h) => !inA.has(at(h))).map((h) => ({ ...h, set: "B" }))];

const crates = hits(NAMES, CRATES)
  .filter((h) => /^[^/]+\/src\/.*\.rs$/.test(h.file) && !`${CRATES}${h.file}`.startsWith(ROOT))
  .filter((h) => !/\/tests?(\.rs|\/)/.test(h.file));
const named = new RegExp(NAMES.replace("runners::", String.raw`(?<!failed_)runners::`));
const why = { tests: 0, failed_runners: 0, imports: 0 };
for (const h of crates) {
  if (!named.test(h.text)) why.failed_runners++;
  else if (isTestFile(h.file) || inTest(h)) why.tests++;
  else if (/^(pub )?use /.test(h.text)) why.imports++;
  else found.push({ ...h, file: h.file.replace("/src/", "/"), set: "C" });
}

const read = (name) =>
  readFileSync(new URL(name, import.meta.url), "utf8")
    .split("\n")
    .slice(1)
    .filter(Boolean)
    .map((line) => {
      const [set, file, number, kind, name, text] = line.split("\t");
      return { set, file, line: Number(number), kind, name, text };
    });
const rows = [...read("branches.tsv"), ...read("crates.tsv")];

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
for (const set of ["A", "B", "C"]) {
  const of = found.filter((h) => h.set === set);
  console.log(`${set}: ${of.length} lines in ${new Set(of.map((h) => h.file)).size} files`);
  const mine = rows.filter((r) => r.set === set);
  console.log(`   ${count(mine, (r) => r.kind).map(([k, n]) => `${k} ${n}`).join(", ")}`);
  console.log(`   in protected files: ${mine.filter((r) => (set === "C" ? PROTECTED_CRATES : PROTECTED).test(r.file)).length}`);
}
console.log(`   left out of C: ${Object.entries(why).map(([k, n]) => `${k} ${n}`).join(", ")}`);
const crate = (r) => r.file.split("/")[0];
const tranche = (r) => (r.set === "C" ? 2 : 1);
const KINDS = ["runner-fact", "place-fact", "operation", "exception"];
if (mode === "--table") {
  const c = rows.filter((r) => r.set === "C");
  console.log(`\n| Crate | ${KINDS.join(" | ")} | All |\n| --- | --- | --- | --- | --- | --- |`);
  for (const [name, n] of count(c, crate)) {
    const each = KINDS.map((k) => c.filter((r) => crate(r) === name && r.kind === k).length);
    console.log(`| \`${name}\` | ${each.join(" | ")} | ${n} |`);
  }
}
if (mode === "--table") for (const t of [1, 2]) {
  for (const kind of KINDS) {
    const of = rows.filter((r) => tranche(r) === t && r.kind === kind);
    if (of.length > 0) console.log(`\nTranche ${t}\n\n| ${kind} | Lines | Where |\n| --- | --- | --- |`);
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
