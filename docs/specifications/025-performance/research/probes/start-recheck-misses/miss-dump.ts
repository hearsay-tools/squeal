// Throwaway (start-recheck-misses probe): never product code. Dumps the key parts of a start's
// first-lookup files and of the same files after the recheck, to SQUEAL_MISS_DUMP.
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import type { RunnerPackages } from "../types/runner.js";
import { createHash } from "node:crypto";
import { testFileId } from "../keys/reverse-index.js";
import type { TestFileRef } from "../types/keys.js";
import type { SchedulerContext } from "./context.js";
import { classify, type FileState } from "./files.js";
import type { Ledger } from "./ledger.js";
import { listTrust, storedWalks } from "./proven-walks.js";

const OUT = process.env.SQUEAL_MISS_DUMP;
const dump = (o: object) => {
  if (OUT) appendFileSync(OUT, `${JSON.stringify({ ...o, t: Math.round(performance.now()) })}\n`);
};
const h = (s: string) => createHash("sha256").update(s).digest("hex").slice(0, 12);

interface Parts {
  key: string | null;
  env: string | null;
  deps: string;
  runtime: string;
  verified: boolean;
  pin: string | null;
  paths: string[];
  segs: string[];
  kept: { packages: boolean; paths: number } | null;
}

function parts(context: SchedulerContext, ref: TestFileRef): Parts | null {
  // biome-ignore lint: probe reads the index's private map
  const keyed = (context.keys.index as any).keyed.get(testFileId(ref));
  if (!keyed) return null;
  const kept = context.keys.keptClosure(ref);
  return {
    key: keyed.key,
    env: context.keys.index.environment(ref.project) ?? null,
    deps: keyed.dependencies,
    runtime: keyed.runtime,
    verified: keyed.verified,
    pin: keyed.pin ?? null,
    paths: [...keyed.closure.paths],
    // biome-ignore lint: probe
    segs: keyed.entries.map((e: any) => e.segment),
    kept: kept === undefined ? null : { packages: kept.packages !== undefined, paths: kept.paths.length },
  };
}

const depKind = (d: string) => (d === "" ? "empty" : d.startsWith("whole:") ? "whole" : "scoped");

function diff(a: Parts | null, b: Parts | null) {
  if (a === null || b === null) return { missingParts: true };
  const sa = new Map(a.paths.map((p, i) => [p, a.segs[i]]));
  const sb = new Map(b.paths.map((p, i) => [p, b.segs[i]]));
  const added = b.paths.filter((p) => !sa.has(p));
  const removed = a.paths.filter((p) => !sb.has(p));
  const rehashed = b.paths.filter((p) => sa.has(p) && sa.get(p) !== sb.get(p));
  return {
    keyEq: a.key === b.key,
    envEq: a.env === b.env,
    depsEq: a.deps === b.deps,
    deps: `${depKind(a.deps)}->${depKind(b.deps)}`,
    runtimeEq: a.runtime === b.runtime,
    runtime: a.runtime === b.runtime ? undefined : [a.runtime.slice(0, 200), b.runtime.slice(0, 200)],
    verified: `${a.verified}->${b.verified}`,
    orderEq: a.paths.join("\n") === b.paths.join("\n"),
    added: added.slice(0, 20),
    addedN: added.length,
    removed: removed.slice(0, 20),
    removedN: removed.length,
    rehashed: rehashed.slice(0, 20),
    rehashedN: rehashed.length,
  };
}

type First = Map<string, { parts: Parts | null; walkedAtK1: boolean; trust: string | null }>;

export function firstParts(
  context: SchedulerContext,
  first: readonly FileState[],
  fromStore: ReadonlySet<string>,
  previousKeys: ReadonlyMap<string, { key: string | null }>,
  unresolved: readonly TestFileRef[],
): First {
  const out: First = new Map();
  if (!OUT) return out;
  const walkedAt = storedWalks(context);
  const trust = listTrust(context);
  const hitDeps = new Map<string, number>();
  for (const file of first) {
    const p = parts(context, file.ref);
    const record = context.store.testFiles.get(file.ref);
    const entry = {
      parts: p,
      walkedAtK1: file.key !== null && walkedAt(file.ref, file.key),
      trust: record === null ? "no-record" : trust(file.ref, record.closure.paths),
    };
    out.set(file.id, entry);
    const prev = previousKeys.get(file.id)?.key ?? null;
    dump({
      phase: "first-miss",
      path: file.ref.path,
      project: file.ref.project,
      fromStore: fromStore.has(file.id),
      k1: file.key,
      k1idx: p?.key ?? null,
      prevKey: prev,
      k1EqPrev: prev === file.key,
      resAtK1: file.key === null ? -1 : context.store.results.byKey(file.key, 0).length,
      resAtPrev: prev === null ? -1 : context.store.results.byKey(prev as never, 0).length,
      walkedAtK1: entry.walkedAtK1,
      walkedAtPrev: prev !== null && walkedAt(file.ref, prev as never),
      trust: entry.trust,
      deps: p ? depKind(p.deps) : null,
      depsHash: p ? h(p.deps) : null,
      runtime: p?.runtime.slice(0, 300) ?? null,
      verified: p?.verified ?? null,
      kept: p?.kept ?? null,
      nPaths: p?.paths.length ?? null,
    });
  }
  // Every keyed file's dependency kind at the first lookup, hits included.
  const missed = new Set(first.map((f) => f.id));
  // biome-ignore lint: probe
  for (const [id, keyed] of (context.keys.index as any).keyed as Map<string, any>) {
    const k = `${missed.has(id) ? "miss" : "hit"}:${depKind(keyed.dependencies)}:rt=${keyed.runtime === "" ? "none" : "some"}:v=${keyed.verified}:key=${keyed.key === null ? "null" : "set"}`;
    hitDeps.set(k, (hitDeps.get(k) ?? 0) + 1);
  }
  dump({ phase: "first-summary", first: first.length, fromStore: fromStore.size, unresolved: unresolved.length, kinds: Object.fromEntries(hitDeps) });
  return out;
}

export function recheckParts(
  context: SchedulerContext,
  first: First,
  recheck: readonly FileState[],
  walked: readonly TestFileRef[],
  misses: readonly FileState[],
  previousKeys: ReadonlyMap<string, { key: string | null }>,
): void {
  if (!OUT) return;
  const walkedIds = new Set(walked.map(testFileId));
  const missIds = new Set(misses.map((f) => f.id));
  for (const file of recheck) {
    const before = first.get(file.id);
    const after = parts(context, file.ref);
    const prev = previousKeys.get(file.id)?.key ?? null;
    dump({
      phase: "recheck",
      path: file.ref.path,
      walked: walkedIds.has(file.id),
      hit: !missIds.has(file.id),
      k2: file.key,
      k2EqPrev: prev === file.key,
      resAtK2: file.key === null ? -1 : context.store.results.byKey(file.key, 0).length,
      kept2: after?.kept ?? null,
      diff: diff(before?.parts ?? null, after),
    });
  }
  dump({ phase: "recheck-summary", recheck: recheck.length, walked: walked.length, misses: misses.length });
}

export function dormantParts(
  context: SchedulerContext,
  ledger: Ledger,
  files: readonly TestFileRef[],
  misses: readonly FileState[],
): void {
  if (!OUT) return;
  const missIds = new Set(misses.map((f) => f.id));
  const kinds = new Map<string, number>();
  for (const ref of files) {
    const file = ledger.file(ref);
    const p = parts(context, ref);
    const state = file === undefined ? "none" : classify(file);
    const k = `${missIds.has(testFileId(ref)) ? "miss" : "nomiss"}:${state}:${p === null ? "unindexed" : depKind(p.deps)}:key=${p?.key == null ? "null" : "set"}`;
    kinds.set(k, (kinds.get(k) ?? 0) + 1);
    if (missIds.has(testFileId(ref)))
      dump({ phase: "dormant-miss", path: ref.path, deps: p ? depKind(p.deps) : null, key: p?.key ?? null, runtime: p?.runtime.slice(0, 300) ?? null });
  }
  dump({ phase: "dormant-summary", files: files.length, misses: misses.length, kinds: Object.fromEntries(kinds) });
}

// Emulation of row 026-69 (a stored closure carries its packages): SQUEAL_PKG_FILE holds the packages
// of each file's last walk, by path; with SQUEAL_PKG_USE=1 a closure taken from the store is keyed
// with them, as if `test_files` stored them. Written at the end of each baseline.
const PKG = process.env.SQUEAL_PKG_FILE;
let pkgMap: Record<string, RunnerPackages> | null = null;
function loadPkg(): Record<string, RunnerPackages> {
  if (pkgMap === null) pkgMap = PKG && existsSync(PKG) ? JSON.parse(readFileSync(PKG, "utf8")) : {};
  return pkgMap as Record<string, RunnerPackages>;
}
export function packagesOf(ref: TestFileRef): { packages?: RunnerPackages } {
  if (process.env.SQUEAL_PKG_USE !== "1") return {};
  const packages = loadPkg()[`${ref.project}\0${ref.path}`];
  return packages === undefined ? {} : { packages };
}
export function savePackages(context: SchedulerContext, refs: readonly TestFileRef[]): void {
  if (!PKG) return;
  const map = { ...loadPkg() };
  let n = 0;
  for (const ref of refs) {
    const packages = context.keys.keptClosure(ref)?.packages;
    if (packages === undefined) continue;
    map[`${ref.project}\0${ref.path}`] = packages;
    n++;
  }
  writeFileSync(PKG, JSON.stringify(map));
  dump({ phase: "packages-saved", withPackages: n, entries: Object.keys(map).length });
}
