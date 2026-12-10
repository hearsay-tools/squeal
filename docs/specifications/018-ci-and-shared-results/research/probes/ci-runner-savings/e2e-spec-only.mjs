#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): for merged commits whose only test-relevant changes are
// under the E2E folder, which specs would a per-spec rule select? Per spec: a relative-import
// walk inside the E2E folder (regex over `from "..."`, `import("...")`, `require("...")`). A changed
// path that no spec reaches (config, setup, fixtures, README) selects every spec (fail closed).
// Usage: node e2e-spec-only.mjs <repo-checkout> <e2eDir> <export.json> <commits.txt> <changes-dir>
import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { join, dirname, normalize, relative } from "node:path";

const [repo, e2eDir, exp, commitsFile, changesDir] = process.argv.slice(2);
const d = JSON.parse(readFileSync(exp, "utf8"));
const dur = {};
for (const r of d.results) if (r.kind === "file" && r.project === "e2e") dur[r.testPath] = (r.durationMs || 0) / 1000;
const total = Object.values(dur).reduce((a, b) => a + b, 0);

const files = [];
(function walk(dir) { for (const n of readdirSync(join(repo, dir))) { const p = join(dir, n); if (statSync(join(repo, p)).isDirectory()) { if (n !== "node_modules") walk(p); } else files.push(p); } })(e2eDir);
const resolve = (from, spec) => {
  if (!spec.startsWith(".")) return null;
  const base = normalize(join(dirname(from), spec));
  for (const c of [base, base.replace(/\.js$/, ".ts"), base.replace(/\.mjs$/, ".mts"), `${base}.ts`, `${base}.mjs`, `${base}/index.ts`]) if (existsSync(join(repo, c)) && statSync(join(repo, c)).isFile()) return c;
  return null;
};
const deps = new Map();
for (const f of files.filter((f) => /\.[cm]?[jt]sx?$/.test(f))) {
  const src = readFileSync(join(repo, f), "utf8");
  const specs = [...src.matchAll(/(?:from\s*|import\s*\(\s*|require\s*\(\s*)["']([^"']+)["']/g)].map((m) => m[1]);
  deps.set(f, specs.map((s) => resolve(f, s)).filter(Boolean));
}
const closure = (f) => { const seen = new Set([f]); const st = [f]; while (st.length) for (const x of deps.get(st.pop()) || []) if (!seen.has(x)) { seen.add(x); st.push(x); } return seen; };
const specs = files.filter((f) => /\.e2e\.ts$/.test(f));
const cl = new Map(specs.map((s) => [s, closure(s)]));
const reached = new Set([...cl.values()].flatMap((s) => [...s]));

const isUT = (p) => /\.test\.[cm]?[jt]sx?$/.test(p) || /\/__snapshots__\//.test(p);
const out = [];
for (const [sha] of readFileSync(commitsFile, "utf8").split("\n").filter(Boolean).map((l) => l.split(" "))) {
  const ch = readFileSync(join(changesDir, `${sha}.txt`), "utf8").split("\n").filter(Boolean).filter((p) => !isUT(p) && !/\.md$/.test(p) && !/^docs\//.test(p));
  if (!ch.length || !ch.every((p) => p.startsWith(`${e2eDir}/`))) continue;
  const unreached = ch.filter((p) => !reached.has(p) && existsSync(join(repo, p)));
  const sel = unreached.length ? specs : specs.filter((s) => ch.some((p) => cl.get(s).has(p)));
  const sec = sel.reduce((a, s) => a + (dur[s] || 0), 0);
  out.push({ sha: sha.slice(0, 8), changed: ch.length, selectedSpecs: sel.length, selectedSec: Math.round(sec), failClosed: unreached });
}
const n = out.length;
console.log(JSON.stringify({ specs: specs.length, e2eCiSeconds: Math.round(total), specOnlyCommits: n,
  meanSelectedPct: Math.round((100 * out.reduce((a, r) => a + r.selectedSec, 0)) / n / total), failClosedCommits: out.filter((r) => r.failClosed.length).length, rows: out }, null, 1));
