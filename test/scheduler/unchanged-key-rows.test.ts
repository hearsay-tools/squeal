import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterEach, describe, expect, it } from "vitest";
import type { SchedulerContext } from "../../src/core/scheduler/context.js";
import { Ledger } from "../../src/core/scheduler/ledger.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { isStoreOpenFailure, openStore, setBusyTimeout } from "../../src/core/store/open.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { CommitSha, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { Store } from "../../src/core/types/store.js";
import type { ResultRecord } from "../../src/core/types/store-records.js";
import { countRowWrites, rowsOf } from "./row-writes.js";

/*
 * Row 025-51 (spec 025 D15): a commit writes a file's `test_file_keys` row
 * only when the store does not hold it as it is (key, revision, phase). A
 * no-change restart touched every file and wrote every row again: 2,731
 * rows a dormant start, about 3,100 a normal one (`research/restart-profile.md`,
 * Q3), each with the states marker's triggers. The comparison is against
 * the store, read in the commit's own transaction, never against what this
 * ledger wrote last, so another writer's row is never taken for ours. The
 * known states are still re-derived for every touched file: a file that
 * unblocks keeps its row and needs its states read again (`unblock`).
 */

const WORKTREE = "wt-025-51" as WorktreeId;
const KEY = "a".repeat(64) as CheckKey;
const OTHER = "b".repeat(64) as CheckKey;
const cleanups: (() => void)[] = [];

afterEach(() => {
  for (const cleanup of cleanups.splice(0).reverse()) cleanup();
});

function open(): { store: Store; dir: string } {
  const dir = mkdtempSync(join(tmpdir(), "sq-025-51-"));
  const store = openStore(dir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`store: ${JSON.stringify(store)}`);
  cleanups.push(() => rmSync(dir, { recursive: true, force: true }));
  cleanups.push(() => store.close());
  return { store, dir };
}

function ledgerOf(store: Store): Ledger {
  const context = {
    store,
    sink: createStateSink(store),
    worktreeId: WORKTREE,
    policy: DEFAULT_POLICY,
    now: Date.now,
    keys: { runnerOf: () => undefined, writeRuntimeApplications: () => {} },
  } as unknown as SchedulerContext;
  const ledger = new Ledger(context);
  ledger.revision = { number: 3, head: "c".repeat(40) as CommitSha, dirty: false };
  return ledger;
}

/** A second connection to the store at `dir`, closed after the test. */
function second(dir: string): DatabaseSync {
  const db = new DatabaseSync(storePaths(dir).database);
  cleanups.push(() => db.close());
  return db;
}

const ref = (n: number): TestFileRef => ({ project: "", path: `test/f${n}.test.ts` });

function results(file: TestFileRef, key: CheckKey): ResultRecord[] {
  return [0, 1].map((n) => ({
    check: { kind: "test", project: file.project, testPath: file.path, fullName: `t${n}` },
    key,
    outcome: "pass",
    durationMs: 1,
    location: null,
    fingerprint: null,
    summary: null,
    errors: [],
    provenance: {
      worktreeId: WORKTREE,
      revision: 3,
      commit: null,
      dirty: false,
      runId: "run-025-51",
      recordedAt: 1_000,
    },
  })) as ResultRecord[];
}

/** A ledger whose files each have their two results stored and applied at `KEY`, committed. */
function keyed(store: Store, count: number) {
  const ledger = ledgerOf(store);
  const files = Array.from({ length: count }, (_, i) => {
    const file = ledger.addFile(ref(i));
    file.key = KEY;
    const hits = results(file.ref, KEY);
    store.results.putMany(hits);
    ledger.applyResults(file, KEY, hits, null);
    return file;
  });
  ledger.commit();
  return { ledger, files };
}

describe("a commit writes only the key rows that changed (row 025-51)", () => {
  it("a touched file whose row the store holds as it is writes no row, and no state", () => {
    const { store } = open();
    const { ledger, files } = keyed(store, 3);
    const counter = countRowWrites();
    for (const file of files) ledger.touch(file);
    ledger.commit();
    const writes = counter.take();
    expect(rowsOf(writes, "test_file_keys")).toBe(0);
    expect(rowsOf(writes, "known_states")).toBe(0);
    expect(store.testFileKeys.list(WORKTREE).map((row) => row.key)).toEqual([KEY, KEY, KEY]);
  });

  it("a restart's lookup hit on the stored state writes no key row and no state", () => {
    const { store } = open();
    keyed(store, 2);
    // The next daemon's ledger: each file added again, keyed as before, its stored results a hit.
    const ledger = ledgerOf(store);
    const counter = countRowWrites();
    for (const n of [0, 1]) {
      const file = ledger.addFile(ref(n));
      file.key = KEY;
      ledger.applyResults(
        file,
        KEY,
        store.results.byKey(KEY).filter((r) => r.check.testPath === file.ref.path),
        null,
      );
    }
    ledger.commit();
    const writes = counter.take();
    expect(rowsOf(writes, "test_file_keys")).toBe(0);
    expect(rowsOf(writes, "known_states")).toBe(0);
  });

  it("writes the row of a file whose key, revision or phase moved, and only that one", () => {
    const { store } = open();
    const { ledger, files } = keyed(store, 3);
    const [a, b, c] = files as [(typeof files)[0], (typeof files)[0], (typeof files)[0]];
    const counter = countRowWrites();
    a.key = OTHER;
    ledger.touch(a);
    ledger.touch(b);
    ledger.touch(c);
    ledger.commit();
    expect(rowsOf(counter.take(), "test_file_keys")).toBeGreaterThan(0);
    const keyOf = (path: string) =>
      store.testFileKeys.list(WORKTREE).find((row) => row.testFile.path === path)?.key;
    expect(keyOf(a.ref.path)).toBe(OTHER);

    // The revision moved: every touched row is written again at it.
    ledger.revision = { ...ledger.revision, number: 4 };
    ledger.touch(b);
    ledger.commit();
    const rows = store.testFileKeys.list(WORKTREE);
    expect(rows.find((row) => row.testFile.path === b.ref.path)?.revision).toBe(4);
    expect(rows.find((row) => row.testFile.path === c.ref.path)?.revision).toBe(3);
  });

  it("compares with the store, not with its last write: another writer's row is written over", () => {
    const { store, dir } = open();
    const { ledger, files } = keyed(store, 1);
    const [a] = files as [(typeof files)[0]];
    // Meanwhile another writer changes the row this ledger wrote last.
    second(dir)
      .prepare("UPDATE test_file_keys SET key = ? WHERE worktree_id = ? AND path = ?")
      .run(OTHER, WORKTREE, a.ref.path);
    ledger.touch(a);
    ledger.commit();
    expect(store.testFileKeys.list(WORKTREE)[0]?.key).toBe(KEY);
  });

  it("still re-derives the states of a touched file whose row is unchanged", () => {
    const { store } = open();
    const { ledger, files } = keyed(store, 1);
    const [a] = files as [(typeof files)[0]];
    // Another writer leaves the states stale under the unchanged row, as a lost write would.
    const sink = createStateSink(store);
    const [stored] = store.testFileKeys.list(WORKTREE);
    if (stored === undefined) throw new Error("no key row");
    store.transaction(() => {
      store.testFileKeys.upsertMany([{ ...stored, key: null }]);
      sink.refresh(WORKTREE, 3, { checkpointId: null });
      store.testFileKeys.upsertMany([stored]);
    });
    expect(store.knownStates.list(WORKTREE).map((s) => s.validity)).toEqual(["stale", "stale"]);
    ledger.touch(a);
    ledger.commit();
    expect(store.knownStates.list(WORKTREE).map((s) => s.validity)).toEqual(["current", "current"]);
  });

  it("a commit that gave up on `database is locked` writes its rows at the next commit", () => {
    const { store, dir } = open();
    const { ledger, files } = keyed(store, 2);
    const [a] = files as [(typeof files)[0]];
    a.key = OTHER;
    ledger.touch(a);
    const lock = second(dir);
    lock.exec("BEGIN IMMEDIATE");
    setBusyTimeout(store, 50);
    expect(() => ledger.commit()).toThrow(/database is locked/);
    lock.exec("COMMIT");
    setBusyTimeout(store, 10_000);
    const counter = countRowWrites();
    ledger.commit();
    expect(rowsOf(counter.take(), "test_file_keys")).toBeGreaterThan(0);
    expect(store.testFileKeys.list(WORKTREE).find((r) => r.testFile.path === a.ref.path)?.key).toBe(
      OTHER,
    );
  });
});
