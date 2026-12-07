import { existsSync } from "node:fs";
import { COVERAGE_RECORD_VERSION, decodeRecord } from "../code/coverage/record.js";
import type { CoverageRecord } from "../code/coverage/types.js";
import { codeStorePath, isCodeStoreOpenFailure, openCodeStore } from "../code/store/open.js";
import type { CodeStore } from "../code/store/types.js";
import { testFileId } from "../keys/reverse-index.js";
import { num, str } from "../store/codec.js";
import { Connection } from "../store/connection.js";
import { connectionOf } from "../store/store.js";
import type { FunctionCount } from "../types/code.js";
import type { AbsolutePath, EpochMs, RelativePath } from "../types/common.js";
import type { CheckKey, TestFileRef } from "../types/keys.js";
import type { ConfigKey } from "../types/runner-kinds.js";
import type { Store } from "../types/store.js";
import { sourceCalls } from "./called.js";
import type { CoverageView } from "./types.js";
import type { CoverageSource, StaleCoverageSummary } from "./v3-types.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): `squeal impact`'s
 * stale coverage fallback, as row 015-128's is for closures and walks. A
 * recording runner's test file (Vitest, node:test, Jest; never pytest)
 * with no record at its current key, or any while `coverage.enabled` is
 * off, reads the newest record stored at any key of a file result of its
 * exact (project, path), labelled stale. The winner is picked from
 * `coverage_stored` (key and time, no blob) before any record is read.
 * CRAP, `untested`, scheduling and keys stay strict at the current key.
 */

/** A code store opened only to read: `storedRecords` lists keys and times without a blob. */
export interface ExistingCodeStore extends CodeStore {
  /** Every record's key and stored time at `providerVersion`, newest first. */
  storedRecords(providerVersion: number): readonly StoredRecord[];
}

export interface StoredRecord {
  readonly resultKey: CheckKey;
  readonly recordedAt: EpochMs;
}

/**
 * `<commonDir>/squeal/code.sqlite` when the file exists, whatever the
 * policy says (`complexity.enabled` or `coverage.enabled` off), opened as
 * `status` reads it (`create: false`); `null` when it is absent or does not
 * open. Never creates the file.
 */
export function openExistingCodeStore(
  commonDir: AbsolutePath,
  busyTimeoutMs: number,
): ExistingCodeStore | null {
  if (!existsSync(codeStorePath(commonDir))) return null;
  let conn: Connection | undefined;
  // The policy gate is for the daemon's writes; this reader asks only whether the file exists.
  const code = openCodeStore(
    commonDir,
    { complexity: { enabled: true } } as Parameters<typeof openCodeStore>[1],
    {
      create: false,
      busyTimeoutMs,
      connection: (db) => {
        conn = new Connection(db);
        return conn;
      },
    },
  );
  if (isCodeStoreOpenFailure(code) || conn === undefined) return null;
  const reader = conn;
  return Object.assign(code, {
    storedRecords: (providerVersion: number) => storedRecords(reader, providerVersion),
  });
}

function storedRecords(conn: Connection, providerVersion: number): readonly StoredRecord[] {
  const indexed =
    conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'index' AND name = ?",
      "coverage_stored",
    ) !== null;
  // A store that predates the index reads the table: correct, and slower past each blob.
  const by = indexed ? "coverage INDEXED BY coverage_stored" : "coverage";
  return conn
    .all(
      `SELECT result_key, recorded_at FROM ${by} WHERE provider_version = ?
       ORDER BY recorded_at DESC, result_key DESC`,
      providerVersion,
    )
    .map((row) => ({ resultKey: str(row, "result_key"), recordedAt: num(row, "recorded_at") }));
}

/** One test file to read coverage for. */
export interface CoverageRequest {
  readonly ref: TestFileRef;
  /** Its current key in this worktree; `null` with none. */
  readonly key: CheckKey | null;
  readonly runner: ConfigKey;
}

/** One request's view, and whether it is its current key's record. */
export interface CoverageRead {
  readonly views: readonly { readonly view: CoverageView; readonly fresh: boolean }[];
  readonly source: CoverageSource;
  readonly summary: StaleCoverageSummary | null;
}

export interface CoverageReadOptions {
  /** `coverage.enabled` and `complexity.enabled` on: a record at the current key is current. */
  readonly current: boolean;
  /** The counter's functions at a file's current bytes; applied to current records only. */
  readonly counted?: (path: RelativePath) => readonly FunctionCount[] | null;
}

/**
 * Each request's coverage view, in order: the current key's record, else
 * the newest stored one, labelled stale. Without either, `none` while
 * coverage is on and `unknown` while it is off; pytest reads `unknown`.
 */
export function readStaleCoverage(
  store: Store,
  code: CodeStore | null,
  refs: readonly CoverageRequest[],
  { current, counted }: CoverageReadOptions,
): CoverageRead {
  const missing: CoverageView = current ? { kind: "none" } : { kind: "unknown" };
  const views: { view: CoverageView; fresh: boolean }[] = refs.map(({ key, runner }) => {
    if (runner === "pytest") return { view: { kind: "unknown" }, fresh: false };
    if (!current || code === null || key === null) return { view: missing, fresh: false };
    const bytes = code.coverage.get({ resultKey: key, providerVersion: COVERAGE_RECORD_VERSION });
    const view = bytes === null ? null : coverageViewOf(bytes, counted);
    return view === null ? { view: missing, fresh: false } : { view, fresh: true };
  });
  const { wanted, uniqueByPath } = wantedRequests(refs, views);
  const times: EpochMs[] = [];
  if (code !== null && wanted.size > 0) {
    for (const [resultKey, { indexes, at }] of winners(store, code, wanted, uniqueByPath)) {
      const bytes = code.coverage.get({ resultKey, providerVersion: COVERAGE_RECORD_VERSION });
      const view = bytes === null ? null : coverageViewOf(bytes, undefined);
      if (view === null) continue;
      for (const i of indexes) views[i] = { view, fresh: false };
      times.push(at);
    }
  }
  const fresh = views.some((v) => v.fresh);
  const stale = times.length > 0;
  return {
    views,
    source: fresh && stale ? "mixed" : fresh ? "current" : stale ? "stale" : "none",
    summary: stale
      ? {
          testFiles: views.filter((v) => !v.fresh && v.view.kind === "record").length,
          oldestAt: Math.min(...times),
          newestAt: Math.max(...times),
        }
      : null,
  };
}

function wantedRequests(
  refs: readonly CoverageRequest[],
  views: readonly { readonly view: CoverageView; readonly fresh: boolean }[],
) {
  const wanted = new Map<string, number[]>();
  const pathCount = new Map<RelativePath, number>();
  for (const { ref } of refs) pathCount.set(ref.path, (pathCount.get(ref.path) ?? 0) + 1);
  const uniqueByPath = new Map<RelativePath, number[]>();
  for (const [i, { ref, runner }] of refs.entries()) {
    if (runner === "pytest" || views[i]?.fresh === true) continue;
    const id = testFileId(ref);
    wanted.set(id, [...(wanted.get(id) ?? []), i]);
    if (pathCount.get(ref.path) === 1) uniqueByPath.set(ref.path, [i]);
  }
  return { wanted, uniqueByPath };
}

/**
 * The newest record's key of each wanted test file: stored records newest
 * first, each key's file results' exact (project, path) read by key, until
 * every wanted file has one. Row 015-138 (finding 2): when no exact match
 * exists for a test file whose path is unique across this worktree's
 * projects (for example after Vitest projects split from `""` into named
 * projects), take the newest record at that path across projects. No blob
 * is read here. A code store not opened by `openExistingCodeStore` lists no
 * records, so nothing falls back.
 */
function winners(
  store: Store,
  code: CodeStore,
  wanted: ReadonlyMap<string, readonly number[]>,
  uniqueByPath: ReadonlyMap<RelativePath, readonly number[]>,
): Map<CheckKey, { indexes: number[]; at: EpochMs }> {
  const records =
    "storedRecords" in code
      ? (code as ExistingCodeStore).storedRecords(COVERAGE_RECORD_VERSION)
      : [];
  const conn = connectionOf(store);
  const exactFound = new Map<CheckKey, { indexes: number[]; at: EpochMs }>();
  const pathFallback = new Map<RelativePath, { key: CheckKey; at: EpochMs; indexes: number[] }>();
  const matched = new Set<number>();
  const doneExact = new Set<string>();
  const addExact = (key: CheckKey, at: EpochMs, indexes: readonly number[]) => {
    const known = exactFound.get(key);
    if (known === undefined) exactFound.set(key, { indexes: [...indexes], at });
    else known.indexes.push(...indexes);
    for (const i of indexes) matched.add(i);
  };
  for (const { resultKey, recordedAt } of records) {
    if (doneExact.size === wanted.size) break;
    const owners = conn.all(
      `SELECT DISTINCT c.project, c.test_path FROM results r JOIN checks c ON c.id = r.check_id
       WHERE r.key = ? AND c.kind = 'file'`,
      resultKey,
    );
    for (const row of owners) {
      const path = str(row, "test_path");
      const id = testFileId({ project: str(row, "project"), path });
      const indexes = wanted.get(id);
      if (indexes !== undefined && !doneExact.has(id)) {
        doneExact.add(id);
        addExact(resultKey, recordedAt, indexes);
        continue;
      }
      const fallback = uniqueByPath.get(path);
      if (fallback !== undefined && !pathFallback.has(path)) {
        pathFallback.set(path, { key: resultKey, at: recordedAt, indexes: [...fallback] });
      }
    }
  }
  for (const { key, at, indexes } of pathFallback.values()) {
    const remaining = indexes.filter((i) => !matched.has(i));
    if (remaining.length > 0) addExact(key, at, remaining);
  }
  return exactFound;
}

/**
 * A record's view as D11 reads it: sources a function of which ran, every
 * source at confirmed bytes, and those it cannot confirm. `null` when the
 * bytes do not decode. `counted` settles a lone entry at line 1 (`called.ts`).
 */
export function coverageViewOf(
  bytes: Uint8Array,
  counted: ((path: RelativePath) => readonly FunctionCount[] | null) | undefined,
): CoverageView | null {
  let record: CoverageRecord;
  try {
    record = decodeRecord(bytes);
  } catch {
    return null;
  }
  const called = new Set<RelativePath>();
  const loaded = new Set<RelativePath>();
  const unread = new Set<RelativePath>(record.unread);
  for (const source of record.sources) {
    const firstLine = counted?.(source.path)?.some((f) => f.range.startLine === 1) ?? null;
    const calls = sourceCalls(source, firstLine);
    if (calls === "uncertain") unread.add(source.path);
    else loaded.add(source.path);
    if (calls === "called") called.add(source.path);
  }
  return { kind: "record", called, loaded, unread };
}
