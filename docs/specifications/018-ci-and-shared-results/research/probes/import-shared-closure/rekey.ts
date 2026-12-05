// Throwaway probe for research/import-shared-closure.md (row 018-79).
// Runs Squeal's own `rekeyFiles` (src at 8ee8243bde, equal to 0.1.751 for
// src/core/store, keys, shared, status/imports.ts and scheduler/keying.ts)
// in a scratch store under $SCRATCH, once per candidate closure list, and
// compares each re-key with the key worktree 93a1b1e0 (row a642c3a8)
// computes for the file. Reads only `snap.json` (gather.mjs), the export
// blob and the Squawk repository's git objects. Writes only under $SCRATCH.
//
// Usage: SNAP=<snap.json> SCRATCH=<dir> OUT=<result.json> tsx rekey.ts
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { assembleClosure, createDeclaredInputs, isClosurePath } from "../../../../../../src/core/keys/closure.js";
import { importDifferences } from "../../../../../../src/core/keys/environment-descriptor.js";
import { isObservedToolArtifact } from "../../../../../../src/core/keys/observed.js";
import { testFileId } from "../../../../../../src/core/keys/reverse-index.js";
import { openStore, isStoreOpenFailure } from "../../../../../../src/core/store/open.js";
import { putEnvironments, recordWorktreeEnvironments } from "../../../../../../src/core/store/environments.js";
import { connectionOf } from "../../../../../../src/core/store/store.js";
import { decodeBundle, type ResultsBundle } from "../../../../../../src/core/store/transfer-bundle.js";
import { commitSegments, keyOver, NO_PARTS, proven, rekeyFiles, rekeyedHash } from "../../../../../../src/core/store/transfer-rekey.js";

const REPO = `${homedir()}/projects/cezar`;
const WT = `${REPO}/.ai/squawk/worktrees/93a1b1e0-396b-4195-aca3-55842f4c0964`;
const WORKTREE = "a642c3a8b5295c19";
const EXPORT_BLOB = "abe62474206e3cde0d7fc8624d1b9202a01d00ef";
const COMMIT = "cbeda929d7d4138c12a8f7408503abcbcc47d866";
const IMPORT_AT = 1796425207876;

type Snap = {
  files: { project: string; path: string; shared: { closure_paths: string; updated_by: string; updated_at: number } | null; held: { key: string | null; revision: number } | null; importer: { key: string | null } | null; imported: { key: string; environment: string } }[];
  meta: Record<string, string>;
  environments: Record<string, { descriptor: string } | null>;
  worktreeEnvs: { project: string; hash: string }[];
  workingHashes: { path: string; hash: string }[];
  blobs: [string, string][];
};
const snap = JSON.parse(readFileSync(process.env.SNAP!, "utf8")) as Snap;
const decoded = decodeBundle(execFileSync("git", ["-C", REPO, "cat-file", "blob", EXPORT_BLOB], { maxBuffer: 1 << 30 }));
if (typeof decoded === "string") throw new Error(decoded);
const bundle: ResultsBundle = decoded;
const exported = new Map(bundle.testFiles.map((f) => [`${f.project}\0${f.path}`, f]));
const id = (f: { project: string; path: string }) => `${f.project}\0${f.path}`;

const blobs = new Map(snap.blobs);
const at = commitSegments(blobs);
// 93a1b1e0's tree now (HEAD ad0fcf76, clean): its tracked files, and the daemon's hashes of every path it holds.
const headBlobs = new Map(
  execFileSync("git", ["-C", WT, "ls-files", "-s"], { maxBuffer: 1 << 30 })
    .toString().trim().split("\n").map((l) => { const [info, path] = l.split("\t"); return [path!, info!.split(" ")[1]!] as [string, string]; }),
);
const working = new Map(headBlobs);
for (const { path, hash } of snap.workingHashes) working.set(path, hash);
const now = commitSegments(working);

const policy = JSON.parse(readFileSync(`${WT}/squeal.config.json`, "utf8"));
const declaredAt = createDeclaredInputs(policy.inputs, blobs.keys());
const declaredNow = createDeclaredInputs(policy.inputs, working.keys());

const observedOf = (project: string, path: string): string[] => {
  const raw = snap.meta[`observed.${project}`];
  const map = raw === undefined ? {} : (JSON.parse(raw) as Record<string, string[]>);
  return (map[path] ?? []).filter((p) => isClosurePath(p) && !isObservedToolArtifact(p));
};

// The scratch store: the two environments' descriptors, the worktree's hashes, the shared observed maps.
const scratch = process.env.SCRATCH!;
rmSync(scratch, { recursive: true, force: true });
mkdirSync(scratch, { recursive: true });
const store = openStore(scratch);
if (isStoreOpenFailure(store)) throw new Error(JSON.stringify(store));
const records = Object.entries(snap.environments).flatMap(([hash, row]) => (row === null ? [] : [{ hash, descriptor: JSON.parse(row.descriptor) }]));
putEnvironments(store, records, 1);
const mine = snap.worktreeEnvs.map((w) => records.find((r) => r.hash === w.hash)!).filter(Boolean);
recordWorktreeEnvironments(store, WORKTREE, mine, 1);
connectionOf(store).transaction(() => {
  for (const [key, value] of Object.entries(snap.meta)) store.meta.set(key, value);
});

const sharedOf = (f: Snap["files"][number]): string[] | null => (f.shared === null ? null : JSON.parse(f.shared.closure_paths));
const localEnv = new Map(snap.worktreeEnvs.map((w) => [w.project, w.hash]));

// Environment: D10 per project.
const envReport: Record<string, unknown> = {};
for (const e of bundle.environments) {
  const here = snap.worktreeEnvs.find((w) => w.project === e.project);
  const hereDescriptor = here === undefined ? null : JSON.parse(snap.environments[here.hash]?.descriptor ?? "null");
  envReport[e.project] = {
    exported: e.hash.slice(0, 8),
    here: here?.hash.slice(0, 8) ?? null,
    rekeysTo: rekeyedHash(e, here === undefined ? null : { project: e.project, hash: here.hash, recordedAt: 0, descriptor: hereDescriptor })?.slice(0, 8) ?? null,
    differences: e.descriptor !== null && hereDescriptor !== null ? importDifferences(e.descriptor, hereDescriptor) : "no descriptor",
  };
}

/** Runs the real `rekeyFiles` with `list(file)` as each file's stored closure list. */
function run(name: string, list: (f: Snap["files"][number]) => string[] | null) {
  const conn = connectionOf(store as never);
  conn.transaction(() => {
    conn.run("DELETE FROM test_files");
    for (const f of snap.files) {
      const paths = list(f);
      if (paths === null) continue;
      const testFile = { project: f.project, path: f.path };
      store.testFiles.put({ testFile, closure: { testFile, paths, complete: true, method: "static imports plus declared inputs" }, updatedAt: 1, updatedBy: name });
    }
  });
  const started = performance.now();
  const out = rekeyFiles(store as never, bundle, { worktreeId: WORKTREE, blobs });
  return { out, ms: performance.now() - started };
}

// The list worktree 93a1b1e0 keys a file by, as its daemon assembles it (`#assemble`), for a base list.
const assembled = (f: { project: string; path: string }, base: string[], declared: typeof declaredAt) =>
  assembleClosure(
    { testFile: { project: f.project, path: f.path }, paths: base.filter((p) => !isObservedToolArtifact(p)) },
    declared.for(f.path),
    observedOf(f.project, f.path),
  ).paths;

// Which base reproduces the key 93a1b1e0 holds now, at its present content?
const parts = (f: { project: string; path: string }) => exported.get(id(f))?.keyParts ?? NO_PARTS;
const keyNow = (f: Snap["files"][number], paths: readonly string[]) =>
  keyOver(localEnv.get(f.project)!, { project: f.project, path: f.path }, paths, now, parts(f));
const hypotheses: Record<string, (f: Snap["files"][number]) => string[] | null> = {
  sharedPlusOwnDeclared: (f) => (sharedOf(f) === null ? null : assembled(f, sharedOf(f)!, declaredNow)),
  exportPlusOwnDeclared: (f) => assembled(f, exported.get(id(f))?.closure?.paths ?? [], declaredNow),
  sharedOnly: (f) => sharedOf(f),
};

const unrekeyed = snap.files.filter((f) => (f.project === "e2e" || f.project === "server") && f.imported.key === exported.get(id(f))?.key);
const wanted = new Set(unrekeyed.map(id));
const reproduce: Record<string, Record<string, number>> = {};
const ownBase = new Map<string, string>();
for (const f of snap.files) {
  if (f.held?.key == null) continue;
  for (const [h, list] of Object.entries(hypotheses)) {
    const paths = list(f);
    if (paths === null) continue;
    if (keyNow(f, paths) === f.held.key) {
      const tally = (reproduce[f.project] ??= {});
      tally[h] = (tally[h] ?? 0) + 1;
      if (!ownBase.has(id(f))) ownBase.set(id(f), h);
    }
  }
  const tally = (reproduce[f.project] ??= {});
  tally.held = (tally.held ?? 0) + 1;
}

// The target: the key 93a1b1e0's daemon computes at the export's content, over its own list
// (the base that reproduced its held key now, its declared inputs over the commit's tree).
const target = new Map<string, string>();
for (const f of snap.files) {
  const how = ownBase.get(id(f));
  if (how === undefined) continue;
  const base = how === "exportPlusOwnDeclared" ? exported.get(id(f))?.closure?.paths ?? [] : sharedOf(f) ?? [];
  const paths = how === "sharedOnly" ? sharedOf(f)! : assembled(f, base, declaredAt);
  target.set(id(f), keyOver(localEnv.get(f.project)!, { project: f.project, path: f.path }, paths, at, parts(f)));
}

// Candidate lists, each as the stored list `rekeyFiles` reads.
const candidates: Record<string, (f: Snap["files"][number]) => string[] | null> = {
  // today: the one shared row, as the store holds it now
  shared: (f) => sharedOf(f),
  // (a) the importing worktree's own list: the daemon's index (its base, its declared inputs, observed)
  a_own: (f) => {
    const how = ownBase.get(id(f));
    if (how === undefined) return null;
    const base = how === "exportPlusOwnDeclared" ? exported.get(id(f))?.closure?.paths ?? [] : sharedOf(f) ?? [];
    return how === "sharedOnly" ? sharedOf(f) : assembled(f, base, declaredAt);
  },
  // (a') the CLI with no daemon: the shared row plus this worktree's declared inputs over the commit
  a_cli: (f) => (sharedOf(f) === null ? null : assembled(f, sharedOf(f)!, declaredAt)),
  // (b) the export's static list plus the declared inputs over the export commit's tree
  b_commit: (f) => assembled(f, exported.get(id(f))?.closure?.paths ?? [], declaredAt),
  // (d) row 018-74: the union of the stored and the exported lists
  d_union: (f) => [...new Set([...(sharedOf(f) ?? []), ...(exported.get(id(f))?.closure?.paths ?? [])])],
};

const result: Record<string, unknown> = { envReport, reproduce, candidates: {} };
for (const [name, list] of Object.entries(candidates)) {
  const { out, ms } = run(name, list);
  const per: Record<string, { rekeyed: number; current: number; rekeyedOther: number }> = {};
  const importerMatch: Record<string, number> = {};
  const byId = new Map<string, string>();
  for (const f of bundle.testFiles) {
    const v = out.get(testFileId({ project: f.project, path: f.path }));
    if (v !== undefined) byId.set(id(f), v.key);
  }
  for (const f of unrekeyed) {
    const p = (per[f.project] ??= { rekeyed: 0, current: 0, rekeyedOther: 0 });
    const key = byId.get(id(f));
    if (key === undefined) continue;
    p.rekeyed++;
    if (key === target.get(id(f))) p.current++;
    else p.rekeyedOther++;
    if (key === f.importer?.key) (importerMatch[f.project] = (importerMatch[f.project] ?? 0) + 1);
  }
  const all = { rekeyed: out.size, current: [...byId].filter(([k, v]) => target.get(k) === v).length };
  (result.candidates as Record<string, unknown>)[name] = { of930: per, equalsImporterKey: importerMatch, allFiles: all, ms: Math.round(ms) };
}
// Why (a) leaves a file of the 930 out: no reconstructed own list, the exported key unproven, or
// the own list lacks an exported path (review wave-5 B1), with a sample of those paths.
const why: Record<string, Record<string, number>> = {};
const samples: Record<string, unknown[]> = {};
for (const f of unrekeyed) {
  const e = exported.get(id(f))!;
  const environment = bundle.environments.find((x) => x.project === f.project)!;
  const own = candidates.a_own!(f);
  let reason: string;
  if (!proven(e, environment, at)) reason = (e.closure?.paths ?? []).some((p) => p === ".git" || p.startsWith(".git/")) ? "unproven, .git in closure" : "unproven";
  else if (own === null) reason = "no own list reconstructed";
  else {
    const held = new Set(assembleClosure({ testFile: { project: f.project, path: f.path }, paths: own.filter((p) => !isObservedToolArtifact(p)) }, [], observedOf(f.project, f.path)).paths);
    const missing = (e.closure?.paths ?? []).filter((p) => !held.has(p));
    reason = missing.length === 0 ? "rekeyed" : "own list lacks an exported path";
    if (missing.length > 0 && (samples[f.project] ??= []).length < 5) samples[f.project]!.push({ path: f.path, missing: missing.length, first: missing.slice(0, 4), base: ownBase.get(id(f)), sharedBy: f.shared?.updated_by });
  }
  const t = (why[f.project] ??= {});
  t[reason] = (t[reason] ?? 0) + 1;
}
result.ownWhy = why;
result.ownSamples = samples;
// The 930's held keys that no list reproduces now.
result.unreproduced = unrekeyed.filter((f) => !ownBase.has(id(f))).map((f) => ({ path: f.path, git: (exported.get(id(f))?.closure?.paths ?? []).some((p) => p === ".git" || p.startsWith(".git/")), held: f.held?.key?.slice(0, 8) ?? null }));
result.proven = Object.fromEntries(
  ["e2e", "server"].map((p) => [
    p,
    unrekeyed.filter((f) => f.project === p && proven(exported.get(id(f))!, bundle.environments.find((e) => e.project === p)!, at)).length,
  ]),
);
// Does the importer's key (task 0df31283, same environments, same commit) equal 93a1b1e0's?
result.importerEqualsTarget = Object.fromEntries(["e2e", "server"].map((p) => [p, unrekeyed.filter((f) => f.project === p && f.importer?.key != null && f.importer.key === target.get(id(f))).length]));
result.targets = { of930: unrekeyed.filter((f) => target.has(id(f))).length, wanted: wanted.size };
result.sharedWrittenAfterImport = unrekeyed.filter((f) => (f.shared?.updated_at ?? 0) > IMPORT_AT).length;
writeFileSync(process.env.OUT!, JSON.stringify(result, null, 2));
console.log(JSON.stringify(result, null, 2));
