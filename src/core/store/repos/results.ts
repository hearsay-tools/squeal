import { createHash } from "node:crypto";
import type { CheckError } from "../../types/check.js";
import type { CheckKey } from "../../types/keys.js";
import type { ResultRepo } from "../../types/store.js";
import {
  CHECK_COLUMNS,
  checkFrom,
  ensureCheckId,
  findCheckId,
  flag,
  locationParams,
  num,
  str,
  toResult,
} from "../codec.js";
import type { Connection } from "../connection.js";

const SELECT_RESULTS = `
  SELECT r.*, ${CHECK_COLUMNS}, f.summary, f.errors
  FROM results r
  JOIN checks c ON c.id = r.check_id
  LEFT JOIN failure_texts f ON f.id = r.failure_id`;

/**
 * `ResultRepo.keysSince` (task 011-23). The index is named: for `GROUP BY
 * key`, SQLite scans all of `results_by_key` instead, 0.56 s on a
 * 300,000-row store for an empty window.
 */
export const KEYS_SINCE = `
  SELECT key, MAX(recorded_at) AS recorded_at FROM results INDEXED BY results_by_time
  WHERE recorded_at > ? GROUP BY key`;

/**
 * `ResultRepo.keysWithResults` (row 011-315): one search of `results_by_key`
 * per key, `KEYS_WITH_RESULTS_CHUNK` keys a statement. On a copy of cezar's
 * store (3.9 M results, 255,000 keys) its 102,764 coverage keys took 0.4 s
 * from the page cache, against 3.5 s for `KEYS_SINCE` from 0
 * (`tasks/011-315/notes.md`).
 */
export const KEYS_WITH_RESULTS = `
  SELECT value AS key FROM json_each(?)
  WHERE EXISTS (SELECT 1 FROM results WHERE key = value)`;
const KEYS_WITH_RESULTS_CHUNK = 1_000;

/**
 * `ResultRepo.newestForTestFile` (row 011-154): the file's newest row names
 * the key, then that key's rows of the file. One statement: on a copy of
 * squeal's store (156,000 rows, 970 files) a third of the time a read per
 * check took (`tasks/011-154/notes.md`).
 */
const NEWEST_OF_FILE = `${SELECT_RESULTS}
  WHERE c.project = ? AND c.test_path = ? AND r.key = (
    SELECT r2.key FROM checks c2 JOIN results r2 ON r2.check_id = c2.id
    WHERE c2.project = ? AND c2.test_path = ?
    ORDER BY r2.recorded_at DESC, r2.rowid DESC LIMIT 1)
  ORDER BY c.kind, c.full_name`;

/**
 * `ResultRepo.copyNewest`'s copy (task 011-38): every row of one key under
 * another, with its provenance and record time, only while the other holds
 * no row. One statement, so a set another daemon stores there meanwhile is
 * never mixed with the copy.
 */
const COPY_SET = `
  INSERT INTO results (check_id, key, outcome, duration_ms, location_path, location_line,
    location_column, fingerprint, failure_id, worktree_id, revision, commit_sha, dirty, run_id,
    recorded_at, last_used_at)
  SELECT check_id, ?, outcome, duration_ms, location_path, location_line, location_column,
    fingerprint, failure_id, worktree_id, revision, commit_sha, dirty, run_id, recorded_at,
    last_used_at
  FROM results WHERE key = ? AND NOT EXISTS (SELECT 1 FROM results WHERE key = ?)`;

/**
 * Spec 024 D5: a hit moves a key's `last_used_at` only when it is older than
 * this, so a key read at every lookup writes once an hour, not each time.
 * Retention and eviction count in days, so the hour costs them nothing.
 */
export const RESULT_TOUCH_INTERVAL_MS = 3_600_000;

export function createResultRepo(conn: Connection): ResultRepo {
  return {
    byKey: (key, usedAt = Date.now()) => {
      if (usedAt > 0) {
        conn.run(
          "UPDATE results SET last_used_at = ? WHERE key = ? AND last_used_at < ?",
          usedAt,
          key,
          Math.max(0, usedAt - RESULT_TOUCH_INTERVAL_MS),
        );
      }
      return conn
        .all(
          `${SELECT_RESULTS} WHERE r.key = ? ORDER BY c.project, c.test_path, c.kind, c.full_name`,
          key,
        )
        .map(toResult);
    },
    checksForKey: (key) =>
      conn
        .all(
          `SELECT ${CHECK_COLUMNS} FROM results r JOIN checks c ON c.id = r.check_id
           WHERE r.key = ? ORDER BY c.project, c.test_path, c.kind, c.full_name`,
          key,
        )
        .map(checkFrom),
    newestForTestFile: ({ project, path }) =>
      conn.all(NEWEST_OF_FILE, project, path, project, path).map(toResult),
    listForCheck: (check, limit) => {
      const id = findCheckId(conn, check);
      if (id === null) return [];
      return conn
        .all(
          `${SELECT_RESULTS} WHERE r.check_id = ?
           ORDER BY r.recorded_at DESC, r.rowid DESC LIMIT ?`,
          id,
          limit,
        )
        .map(toResult);
    },
    copyNewest: (key, from) => {
      if (from.length === 0) return false;
      const newest = conn.get(
        `SELECT key FROM results WHERE key IN (${from.map(() => "?").join(", ")})
         GROUP BY key ORDER BY MAX(recorded_at) DESC, key LIMIT 1`,
        ...from,
      );
      if (newest === null) return false;
      return conn.run(COPY_SET, key, str(newest, "key"), key) > 0;
    },
    keysSince: (since) =>
      conn
        .all(KEYS_SINCE, since)
        .map((row) => ({ key: str(row, "key"), recordedAt: num(row, "recorded_at") })),
    keysWithResults: (keys) => {
      const unique = [...new Set(keys)];
      const found: CheckKey[] = [];
      for (let i = 0; i < unique.length; i += KEYS_WITH_RESULTS_CHUNK) {
        const chunk = JSON.stringify(unique.slice(i, i + KEYS_WITH_RESULTS_CHUNK));
        for (const row of conn.all(KEYS_WITH_RESULTS, chunk)) found.push(str(row, "key"));
      }
      return found;
    },
    putMany: (records) =>
      conn.transaction(() => {
        for (const r of records) {
          const p = r.provenance;
          conn.run(
            `INSERT OR REPLACE INTO results (check_id, key, outcome, duration_ms, location_path,
               location_line, location_column, fingerprint, failure_id, worktree_id, revision,
               commit_sha, dirty, run_id, recorded_at, last_used_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
            ensureCheckId(conn, r.check, p.recordedAt),
            r.key,
            r.outcome,
            r.durationMs,
            ...locationParams(r.location),
            r.fingerprint,
            storeFailureText(conn, r.summary, r.errors),
            p.worktreeId,
            p.revision,
            p.commit,
            flag(p.dirty),
            p.runId,
            p.recordedAt,
            p.recordedAt,
          );
        }
      }),
  };
}

/**
 * Stores failure text once and returns its id, or `null` when there is none.
 * Spec 001 D8: "Failure text is deduplicated by exact text; the fingerprint
 * is a separate derived column." The id hashes the text, so every result
 * reads back the text it was stored with.
 */
export function storeFailureText(
  conn: Connection,
  summary: string | null,
  errors: readonly CheckError[],
): string | null {
  if (summary === null && errors.length === 0) return null;
  const text = JSON.stringify(errors);
  const id = createHash("sha256")
    .update(JSON.stringify([summary, text]))
    .digest("hex");
  conn.run(
    "INSERT INTO failure_texts (id, summary, errors) VALUES (?, ?, ?) ON CONFLICT DO NOTHING",
    id,
    summary,
    text,
  );
  return id;
}
