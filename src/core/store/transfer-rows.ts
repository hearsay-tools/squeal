import { observedModulesMetaKey } from "../keys/modules.js";
import { addMissingEntries, observedDirectMetaKey, observedMetaKey } from "../keys/observed.js";
import { testFileId } from "../keys/reverse-index.js";
import { observedStartupMetaKey } from "../keys/startup.js";
import type { EpochMs, ProjectName, WorktreeId } from "../types/common.js";
import type { CheckKey } from "../types/keys.js";
import { importMark } from "../types/state.js";
import type { Store } from "../types/store.js";
import { location, num, oneOf, str } from "./codec.js";
import type { Connection } from "./connection.js";
import { connectionOf } from "./store.js";
import {
  type ExportedResult,
  type ExportedTestFile,
  OBSERVED_MAPS,
  type ObservedMap,
  observedHash,
  type ResultsBundle,
  staticListHash,
} from "./transfer-bundle.js";
import { identityFor } from "./transfer-identities.js";
import type { Rekeyed } from "./transfer-rekey.js";

/** An exported result as read, a failure still among them (018 D2). */
export interface ExportRow extends Omit<ExportedResult, "outcome"> {
  readonly outcome: "pass" | "fail" | "skip";
}

/**
 * Every stored result of `worktreeId`'s test files at their keys, pending or
 * not: one statement over `test_file_keys`, the `checks` index and the
 * `results` key.
 */
const AT_KEYS = `
  SELECT k.project, k.path, k.key, c.kind, c.full_name, r.outcome, r.duration_ms,
    r.location_path, r.location_line, r.location_column
  FROM test_file_keys k
  JOIN checks c ON c.project = k.project AND c.test_path = k.path
  JOIN results r ON r.check_id = c.id AND r.key = k.key
  WHERE k.worktree_id = ? AND k.key IS NOT NULL
  ORDER BY k.project, k.path, c.kind, c.full_name`;

export function exportedRows(conn: Connection, worktreeId: WorktreeId): ExportRow[] {
  return conn.all(AT_KEYS, worktreeId).map((row) => {
    const kind = oneOf(row, "kind", ["test", "file", "setup"] as const);
    return {
      project: str(row, "project"),
      testPath: str(row, "path"),
      kind,
      fullName: kind === "test" ? str(row, "full_name") : null,
      location: location(row),
      key: str(row, "key"),
      outcome: oneOf(row, "outcome", ["pass", "fail", "skip"] as const),
      durationMs: num(row, "duration_ms"),
    };
  });
}

/** Whether the store holds any result at `key` (018 D3: an import keeps them). */
export function holdsKey(conn: Connection, key: CheckKey): boolean {
  return conn.get("SELECT 1 AS found FROM results WHERE key = ? LIMIT 1", key) !== null;
}

/** `items` by `keyOf`, in first-seen order (`Map.groupBy`, which es2023 lacks). */
export function groupBy<T, K>(items: readonly T[], keyOf: (item: T) => K): Map<K, T[]> {
  const groups = new Map<K, T[]>();
  for (const item of items) {
    const key = keyOf(item);
    const group = groups.get(key);
    if (group === undefined) groups.set(key, [item]);
    else group.push(item);
  }
  return groups;
}

/*
 * Spec 018 D3, D5: the rows an import adds, one slice's worth each
 * (`importSlices`, 021 D3); each runs inside its slice's transaction.
 */

const MAP_KEY: Readonly<Record<ObservedMap, (project: ProjectName) => string>> = {
  observed: observedMetaKey,
  observedDirect: observedDirectMetaKey,
  observedModules: observedModulesMetaKey,
};

/** The closure lists of `files` the store has none of. */
export function addClosures(
  store: Store,
  files: readonly ExportedTestFile[],
  importId: string,
  now: EpochMs,
): number {
  let closures = 0;
  for (const f of files) {
    const testFile = { project: f.project, path: f.path };
    if (
      f.closure !== null &&
      f.closure.method === METHOD &&
      store.testFiles.get(testFile) === null
    ) {
      store.testFiles.put({
        testFile,
        closure: { testFile, paths: f.closure.paths, complete: f.closure.complete, method: METHOD },
        updatedAt: now,
        updatedBy: importMark(importId),
      });
      closures++;
    }
  }
  return closures;
}

/** `project`'s observed entries the store has none of; how many of the `observed` map. */
export function addObserved(
  store: Store,
  project: ProjectName,
  files: readonly ExportedTestFile[],
): number {
  let observed = 0;
  for (const map of OBSERVED_MAPS) {
    const entries = Object.fromEntries(
      files.flatMap((f) => (f.observed[map] === undefined ? [] : [[f.path, f.observed[map]]])),
    );
    const added = addMissingEntries(store, MAP_KEY[map](project), entries);
    if (map === "observed") observed += added.length;
  }
  return observed;
}

/** The export's start-up lists the store has none of. */
export function addStartup(store: Store, bundle: ResultsBundle): number {
  let startup = 0;
  for (const s of bundle.observedStartup) {
    startup += addMissingEntries(
      store,
      observedStartupMetaKey(s.project),
      { "": s.paths },
      "list",
    ).length;
  }
  return startup;
}

/** The columns `import_files` and `import_exported_files` share. */
const COLUMNS = "(import_id, project, path, key, environment, closure, observed)";

/**
 * D5's rows of each of `files`; by `testFileId`, the identity of the import
 * its results go under, `null` for a file past `IMPORT_IDENTITIES`, which
 * adds nothing. `import_files` holds the key the importing worktree stored
 * its results at, and the environment, static list and observed entries
 * that key was computed from: its re-key where `rekeyed` holds one (D11),
 * else the export's. Every release since 0.1.431 reads it so, and worktrees
 * of one clone share the store, so a row, once written, never changes: a
 * key the import's own row does not hold goes under another identity
 * (`identityFor`; row 018-79 repairs R1 and R3, reviews 0.1.754 and
 * 0.1.754-r2 B1). The export's own row goes to `import_exported_files`;
 * each worktree's re-key, refusals too, to its own (`recordRekeys`).
 */
export function recordFiles(
  store: Store,
  bundle: ResultsBundle,
  files: readonly ExportedTestFile[],
  importId: string,
  rekeyed: ReadonlyMap<string, Rekeyed>,
): Map<string, string | null> {
  const conn = connectionOf(store);
  const hashes = new Map(bundle.environments.map((e) => [e.project, e.hash]));
  const identities = new Map<string, string | null>();
  for (const f of files) {
    const exported = [
      f.key,
      hashes.get(f.project) ?? "",
      f.closure === null ? "" : staticListHash(f.closure.paths, f.observed.observed),
      observedHash(f.observed),
    ] as const;
    conn.run(
      `INSERT OR REPLACE INTO import_exported_files ${COLUMNS} VALUES (?, ?, ?, ?, ?, ?, ?)`,
      importId,
      f.project,
      f.path,
      ...exported,
    );
    const here = rekeyed.get(testFileId(f));
    const at =
      here === undefined
        ? exported
        : ([
            here.key,
            here.environment,
            staticListHash(here.closure, here.observed.observed),
            observedHash(here.observed),
          ] as const);
    const identity = identityFor(conn, importId, f.project, f.path, at[0]);
    identities.set(testFileId(f), identity);
    if (identity === null) continue;
    conn.run(
      `INSERT OR IGNORE INTO import_files ${COLUMNS} VALUES (?, ?, ?, ?, ?, ?, ?)`,
      identity,
      f.project,
      f.path,
      ...at,
    );
  }
  return identities;
}

/** The one closure method a store reads (`test-files.ts`). */
const METHOD = "static imports plus declared inputs" as const;
