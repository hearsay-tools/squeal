import { existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { Connection, rollback } from "../../store/connection.js";
import {
  DEFAULT_BUSY_TIMEOUT_MS,
  isCorruption,
  JOURNAL_SIZE_LIMIT_BYTES,
  switchToWal,
} from "../../store/open.js";
import { storePaths } from "../../store/paths.js";
import { migrate, userVersion } from "../../store/schema.js";
import type { AbsolutePath } from "../../types/common.js";
import type { Policy } from "../../types/policy.js";
import { LINT_INDEXES, LINT_MIGRATIONS, LINT_SCHEMA_VERSION } from "./schema.js";
import { createLintStore } from "./store.js";
import type { LintStore, LintStoreOpenFailure } from "./types.js";

export interface OpenLintStoreOptions {
  /**
   * Create the file when it does not exist. Default `true`, for the daemon.
   * Readers pass `false`: a missing file is `{ reason: "missing" }`.
   */
  readonly create?: boolean;
  /** Busy timeout for this connection. Default `DEFAULT_BUSY_TIMEOUT_MS`, as the main store. */
  readonly busyTimeoutMs?: number;
  /**
   * Makes the connection from its open database, as `OpenStoreOptions.connection`;
   * the daemon's shared lint store sees it so its idle release can shrink it
   * (spec 025 D19). Default `new Connection(db)`.
   */
  readonly connection?: (db: DatabaseSync) => Connection;
}

/**
 * Spec 025 D19 (row 025-56): the lint store's page cache, 2 MiB, SQLite's
 * own default, which the lint store ran at until row 021-44 (0.1.710, its
 * benchmark within noise) gave it the main store's 16 MiB. The 16 MiB is
 * there so a write never spills pages under the write lock (spec 024 D5);
 * hooks write lint deliveries here, so the lint store keeps that with
 * `cache_spill = OFF`: a transaction's pages stay in memory until its commit
 * however many there are, and the cache holds 2 MiB between them (probe
 * `025-performance/research/probes/idle-daemon-ram/025-56/spill.mjs`: a 15 MB transaction at
 * 2 MiB wrote no WAL frame before its commit with spill off, 18 MB with it on).
 * One `exec`, so a hook's open runs no more statements than before.
 */
export const LINT_CONNECTION_PRAGMAS = [
  "PRAGMA cache_size = -2048; PRAGMA cache_spill = OFF",
  "PRAGMA temp_store = MEMORY",
];

/** Spec 017 D6: `<common-dir>/squeal/lint.sqlite`, beside the main store. */
export function lintStorePath(commonDir: AbsolutePath): AbsolutePath {
  return join(storePaths(commonDir).dir, "lint.sqlite");
}

export function isLintStoreOpenFailure(
  value: LintStore | LintStoreOpenFailure,
): value is LintStoreOpenFailure {
  return "reason" in value;
}

/**
 * Opens the lint store (spec 017 D6) only while `lint.enabled` holds: with
 * it off nothing on disk is touched (goal 1). The code store's rules apply
 * (015 D4, 011 C7): WAL, `synchronous=NORMAL`, a busy timeout, and
 * migrations up to `LINT_SCHEMA_VERSION` in one `BEGIN IMMEDIATE` that
 * re-reads the version, so concurrent openers migrate once; an opener that
 * may create the file then makes each of `LINT_INDEXES` it lacks (row
 * 017-42). A newer
 * `user_version` is refused without touching the file; a corrupt file is
 * reported, never moved.
 */
export function openLintStore(
  commonDir: AbsolutePath,
  policy: Pick<Policy, "lint">,
  options: OpenLintStoreOptions = {},
): LintStore | LintStoreOpenFailure {
  if (!policy.lint.enabled) return { reason: "off" };
  const path = lintStorePath(commonDir);
  if (!existsSync(path)) {
    if (options.create === false) return { reason: "missing" };
    mkdirSync(storePaths(commonDir).dir, { recursive: true });
  }
  const busyTimeoutMs = options.busyTimeoutMs ?? DEFAULT_BUSY_TIMEOUT_MS;
  if (!Number.isInteger(busyTimeoutMs) || busyTimeoutMs < 0) {
    throw new RangeError(`busyTimeoutMs must be >= 0: ${busyTimeoutMs}`);
  }
  let db: DatabaseSync | undefined;
  try {
    db = new DatabaseSync(path);
    db.exec(`PRAGMA busy_timeout = ${busyTimeoutMs}`);
    const found = userVersion(db);
    if (found > LINT_SCHEMA_VERSION) {
      db.close();
      return { reason: "newer-schema", found, supported: LINT_SCHEMA_VERSION };
    }
    // Takes effect only before the first table exists, so only on a new file (task 001-141).
    if (Number(db.prepare("PRAGMA page_count").get()?.page_count) === 0) {
      db.exec("PRAGMA auto_vacuum = INCREMENTAL");
    }
    switchToWal(db, busyTimeoutMs);
    db.exec("PRAGMA synchronous = NORMAL");
    db.exec(`PRAGMA journal_size_limit = ${JOURNAL_SIZE_LIMIT_BYTES}`);
    for (const pragma of LINT_CONNECTION_PRAGMAS) db.exec(pragma);
    const version = migrate(db, LINT_MIGRATIONS);
    if (options.create !== false) makeIndexes(db);
    return createLintStore(options.connection?.(db) ?? new Connection(db), version, path);
  } catch (error) {
    db?.close();
    if (isCorruption(error)) return { reason: "corrupt", error: String(error) };
    throw error;
  }
}

/**
 * Each of `LINT_INDEXES` the file lacks, looked for again under the write
 * lock, as the code store's opener does (row 017-42). A file that holds
 * every one takes no write lock.
 */
function makeIndexes(db: DatabaseSync): void {
  const found = db.prepare("SELECT 1 FROM sqlite_master WHERE name = ?");
  const absent = () =>
    Object.entries(LINT_INDEXES).filter(([name]) => found.get(name) === undefined);
  if (absent().length === 0) return;
  db.exec("BEGIN IMMEDIATE");
  try {
    for (const [, sql] of absent()) db.exec(sql);
    db.exec("COMMIT");
  } catch (error) {
    rollback(db);
    throw error;
  }
}
