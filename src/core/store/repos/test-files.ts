import type { RelativePath, WorktreeId } from "../../types/common.js";
import type { TestFileRef } from "../../types/keys.js";
import {
  type CheckRepo,
  type TestFileKeyRepo,
  type TestFileRepo,
  worktreeMetaKey,
} from "../../types/store.js";
import type { CheckRecord, TestFileKeyRecord, TestFileRecord } from "../../types/store-records.js";
import {
  bool,
  CHECK_COLUMNS,
  checkFrom,
  ensureCheckId,
  flag,
  json,
  location,
  locationParams,
  num,
  oneOf,
  oneOfOrNull,
  str,
  strOrNull,
} from "../codec.js";
import type { Connection, Row } from "../connection.js";
import { forgetListPackages } from "../list-packages.js";
import { forgetListWalks } from "../list-walks.js";
import { readMetaList, writeMetaList } from "./meta-list.js";

const METHODS = ["static imports plus declared inputs"] as const;
const PENDING = ["queued", "running"] as const;

export function createTestFileRepo(conn: Connection): TestFileRepo {
  return {
    get: (testFile) => {
      const row = conn.get(
        "SELECT * FROM test_files WHERE project = ? AND path = ?",
        testFile.project,
        testFile.path,
      );
      return row === null ? null : toTestFile(row);
    },
    list: () => conn.all("SELECT * FROM test_files ORDER BY project, path").map(toTestFile),
    put: (record) => {
      conn.run(
        `INSERT OR REPLACE INTO test_files
           (project, path, closure_paths, complete, method, updated_at, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?)`,
        record.testFile.project,
        record.testFile.path,
        JSON.stringify(record.closure.paths),
        flag(record.closure.complete),
        record.closure.method,
        record.updatedAt,
        record.updatedBy,
      );
    },
    remove: (testFile) => {
      conn.run(
        "DELETE FROM test_files WHERE project = ? AND path = ?",
        testFile.project,
        testFile.path,
      );
    },
    forgetNaming: (paths, worktreeId) => forgetNaming(conn, paths, worktreeId),
  };
}

/**
 * Above this many paths, one read of every list beats an `instr` test per
 * path per row: four paths' tests cost what one read of every list does,
 * timed on 1,072 and 2,790 lists of 290 paths (`tasks/025-65-notes.md`).
 */
const PER_PATH_TESTS = 4;

/*
 * Row 025-65, repair 2 (the human, 2026-12-11: "Delete records instead"):
 * a start that finds a path touched (`touchedUnchanged`) deletes every
 * stored record naming it, in the transaction that stores its new stat, so
 * no later process trusts a record a walk may have written from other bytes.
 *
 * The lookup by input path: `closure_paths` is the list as JSON
 * (`JSON.stringify` of the paths), so a list naming a path holds that path's
 * own JSON text, quotes included. Up to `PER_PATH_TESTS` paths, one query
 * keeps the rows whose text contains one (`instr`, no JSON parse, one scan
 * of `test_files`); beyond, every list is read once. Either way each
 * candidate's list is parsed and must name the path exactly: an escaped
 * quote inside another path can hold the same text.
 */
function forgetNaming(
  conn: Connection,
  paths: readonly RelativePath[],
  worktreeId: WorktreeId,
): TestFileRef[] {
  if (paths.length === 0) return [];
  const wanted = new Set(paths);
  const rows =
    paths.length <= PER_PATH_TESTS
      ? conn.all(
          `SELECT project, path, closure_paths FROM test_files
           WHERE ${paths.map(() => "instr(closure_paths, ?) > 0").join(" OR ")}`,
          ...paths.map((path) => JSON.stringify(path)),
        )
      : conn.all("SELECT project, path, closure_paths FROM test_files");
  const refs: TestFileRef[] = [];
  for (const row of rows) {
    const list = json<RelativePath[]>(row, "closure_paths");
    if (list.some((path) => wanted.has(path))) {
      refs.push({ project: str(row, "project"), path: str(row, "path") });
    }
  }
  if (refs.length === 0) return refs;
  for (const ref of refs) {
    conn.run("DELETE FROM test_files WHERE project = ? AND path = ?", ref.project, ref.path);
  }
  forgetListPackages(conn, refs);
  forgetListWalks(conn, refs, worktreeId);
  return refs;
}

function toTestFile(row: Row): TestFileRecord {
  const testFile = { project: str(row, "project"), path: str(row, "path") };
  return {
    testFile,
    closure: {
      testFile,
      paths: json<RelativePath[]>(row, "closure_paths"),
      complete: bool(row, "complete"),
      method: oneOf(row, "method", METHODS),
    },
    updatedAt: num(row, "updated_at"),
    updatedBy: str(row, "updated_by"),
  };
}

export function createTestFileKeyRepo(conn: Connection): TestFileKeyRepo {
  return {
    list: (worktreeId, files) => {
      if (files?.length === 0) return [];
      const only =
        files === undefined
          ? ""
          : `AND (project, path) IN (VALUES ${files.map(() => "(?, ?)").join(", ")})`;
      return conn
        .all(
          `SELECT * FROM test_file_keys WHERE worktree_id = ? ${only} ORDER BY project, path`,
          worktreeId,
          ...(files ?? []).flatMap((f) => [f.project, f.path]),
        )
        .map(toTestFileKey);
    },
    withKey: (key) =>
      conn
        .all("SELECT * FROM test_file_keys WHERE key = ? ORDER BY worktree_id, project, path", key)
        .map(toTestFileKey),
    upsertMany: (records) =>
      conn.transaction(() => {
        for (const r of records) {
          conn.run(
            `INSERT OR REPLACE INTO test_file_keys
               (worktree_id, project, path, key, revision, pending)
             VALUES (?, ?, ?, ?, ?, ?)`,
            r.worktreeId,
            r.testFile.project,
            r.testFile.path,
            r.key,
            r.revision,
            r.pending,
          );
        }
      }),
    remove: (worktreeId, testFiles) =>
      conn.transaction(() => {
        for (const t of testFiles) {
          conn.run(
            "DELETE FROM test_file_keys WHERE worktree_id = ? AND project = ? AND path = ?",
            worktreeId,
            t.project,
            t.path,
          );
        }
      }),
    releaseRunning: (worktreeId) => {
      conn.run(
        "UPDATE test_file_keys SET pending = 'queued' WHERE worktree_id = ? AND pending = 'running'",
        worktreeId,
      );
    },
    claimed: (worktreeId, key, live) =>
      conn.get(
        `SELECT 1 AS one FROM test_file_keys k JOIN worktrees w ON w.id = k.worktree_id
         WHERE k.key = ? AND k.pending = 'running' AND k.worktree_id <> ? AND ${LIVE} LIMIT 1`,
        key,
        worktreeId,
        live.now,
        live.graceIntervals,
      ) !== null,
    sharers: (worktreeId, live) => {
      const row = conn.get(
        `SELECT COUNT(DISTINCT k.worktree_id) AS n FROM test_file_keys own
         JOIN test_file_keys k ON k.key = own.key AND k.worktree_id <> own.worktree_id
         JOIN worktrees w ON w.id = k.worktree_id
         WHERE own.worktree_id = ? AND own.pending = 'queued' AND k.pending IS NOT NULL AND ${LIVE}`,
        worktreeId,
        live.now,
        live.graceIntervals,
      );
      return row === null ? 0 : num(row, "n");
    },
  };
}

/**
 * The daemon of worktree row `w` heartbeats: a socket and a heartbeat within
 * the grace (task 001-205). Binds `now`, then the grace in intervals.
 */
const LIVE = `w.daemon_socket IS NOT NULL
  AND w.daemon_heartbeat_at >= ? - ? * w.daemon_heartbeat_interval_ms`;

function toTestFileKey(row: Row): TestFileKeyRecord {
  return {
    worktreeId: str(row, "worktree_id"),
    testFile: { project: str(row, "project"), path: str(row, "path") },
    key: strOrNull(row, "key"),
    revision: num(row, "revision"),
    pending: oneOfOrNull(row, "pending", PENDING),
  };
}

/** One project's runner, as one worktree recorded it (`CheckRepo.recordRunners`). */
interface ProjectRunner {
  readonly project: string;
  readonly runner: string;
}

function isProjectRunner(value: unknown): value is ProjectRunner {
  if (typeof value !== "object" || value === null) return false;
  const v = value as Record<string, unknown>;
  return typeof v.project === "string" && typeof v.runner === "string";
}

export function createCheckRepo(conn: Connection): CheckRepo {
  const runners = (worktreeId: string) =>
    new Map(
      readMetaList(conn, worktreeMetaKey("runners", worktreeId), isProjectRunner).map((e) => [
        e.project,
        e.runner,
      ]),
    );
  const recordRunners: CheckRepo["recordRunners"] = (worktreeId, named) => {
    const kept = runners(worktreeId);
    let changed = false;
    for (const [project, runner] of named) {
      if (runner === undefined || kept.get(project) === runner) continue;
      kept.set(project, runner);
      changed = true;
    }
    if (!changed) return;
    const entries = [...kept].map(([project, runner]) => ({ project, runner }));
    writeMetaList(conn, worktreeMetaKey("runners", worktreeId), entries);
  };
  return {
    listByTestFile: (testFile) =>
      conn
        .all(
          `SELECT c.*, ${CHECK_COLUMNS} FROM checks c WHERE c.project = ? AND c.test_path = ?
           ORDER BY c.kind, c.full_name`,
          testFile.project,
          testFile.path,
        )
        .map(toCheck),
    upsertMany: (records) =>
      conn.transaction(() => {
        for (const r of records) {
          // Keeps first_seen_at of a check that is already known.
          const id = ensureCheckId(conn, r.check, r.firstSeenAt);
          conn.run(
            `UPDATE checks SET location_path = ?, location_line = ?, location_column = ?,
               templated = ? WHERE id = ?`,
            ...locationParams(r.location),
            flag(r.templated),
            id,
          );
        }
      }),
    runnersOf: runners,
    recordRunners,
  };
}

function toCheck(row: Row): CheckRecord {
  return {
    check: checkFrom(row),
    location: location(row),
    templated: bool(row, "templated"),
    firstSeenAt: num(row, "first_seen_at"),
  };
}
