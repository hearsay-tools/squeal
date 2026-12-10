#!/usr/bin/env node
// Throwaway probe (ci-runner-savings): for each merged commit (first parent of main), does the
// browser E2E project re-key? Today's rule: a changed path is in an e2e file's closure or matches
// the e2e entry of `inputs`. Narrowed rule: the same, but input globs no longer match unit-test
// files (`*.test.*`, `__snapshots__/`). Paths reached by static imports (closure paths that no
// input glob matches) count in both rules.
// Usage: node e2e-inputs.mjs <export.json> <squeal.config.json> <commits.txt> <changes-dir>
//   commits.txt: "<sha> <parent>" per line; changes-dir/<sha>.txt: `git diff --name-only parent sha`.
import { readFileSync } from "node:fs";
import { matchesGlob } from "node:path";
import { join } from "node:path";

const [exp, cfgFile, commitsFile, changesDir] = process.argv.slice(2);
const d = JSON.parse(readFileSync(exp, "utf8"));
const cfg = JSON.parse(readFileSync(cfgFile, "utf8"));
const globs = Object.entries(cfg.inputs).filter(([k]) => /e2e\/\*\.e2e\.ts$/.test(k)).flatMap(([, v]) => v);
const expand = (g) => { const m = g.match(/^(.*)\{([^{}]+)\}(.*)$/); return m ? m[2].split(",").flatMap((x) => expand(m[1] + x + m[3])) : [g]; };
const flat = globs.flatMap(expand);
const byGlob = (p) => flat.some((g) => matchesGlob(p, g));
const isUnitTest = (p) => /\.test\.[cm]?[jt]sx?$/.test(p) || /\.test-d\.ts$/.test(p) || /\/__snapshots__\//.test(p);
const e2e = d.testFiles.filter((t) => t.project === "e2e");
const staticOnly = new Set();
for (const t of e2e) for (const p of t.closure.paths) if (!byGlob(p)) staticOnly.add(p);
const e2eSec = d.results.filter((r) => r.kind === "file" && r.project === "e2e").reduce((a, r) => a + (r.durationMs || 0) / 1000, 0);

const commits = readFileSync(commitsFile, "utf8").split("\n").filter(Boolean).map((l) => l.split(" "));
const rows = [];
for (const [sha] of commits) {
  const files = readFileSync(join(changesDir, `${sha}.txt`), "utf8").split("\n").filter(Boolean);
  const today = files.filter((p) => staticOnly.has(p) || byGlob(p));
  const narrowed = today.filter((p) => staticOnly.has(p) || !isUnitTest(p));
  rows.push({ sha: sha.slice(0, 10), files: files.length, hitsToday: today.length, hitsNarrowed: narrowed.length, firstHit: narrowed[0] || today[0] || null });
}
const n = rows.length;
const today = rows.filter((r) => r.hitsToday > 0).length;
const narrowed = rows.filter((r) => r.hitsNarrowed > 0).length;
// Of the commits the narrowed rule still re-keys: is the first narrowed hit only under scripts/?
const scriptsOnly = rows.filter((r) => r.hitsNarrowed > 0 && /\/scripts\//.test(r.firstHit)).length;
console.log(JSON.stringify({
  commit: d.header.commit, e2eFiles: e2e.length, e2eCiSeconds: Math.round(e2eSec), inputGlobs: flat.length, staticOnlyPaths: staticOnly.size,
  mergedCommits: n, e2eRekeyedToday: today, e2eRekeyedNarrowed: narrowed,
  e2eKeptToday: n - today, e2eKeptNarrowed: n - narrowed, narrowedFirstHitUnderScripts: scriptsOnly,
  savedE2eCiSecondsPerMergeNarrowedVsToday: Math.round(((today - narrowed) / n) * e2eSec),
  rows,
}, null, 1));
