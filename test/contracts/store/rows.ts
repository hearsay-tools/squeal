import { CLOSURE_METHOD } from "../../../src/core/keys/closure.js";
import { GlobListings } from "../../../src/core/keys/glob-listings.js";
import { ModuleSets } from "../../../src/core/keys/modules.js";
import { ObservedSets } from "../../../src/core/keys/observed.js";
import { worktreeMetaKey } from "../../../src/core/types/store.js";
import {
  at,
  CHECKPOINT,
  COMMIT,
  CONSUMER,
  FAILING,
  FINGERPRINT,
  KEY,
  OTHER,
  PASSING,
  PROJECT,
  ROOT,
  RUN,
  TEST_FILE,
  WORKTREE,
} from "./fixture.js";
import { writeCodeRows, writeLintRows } from "./rows-code-lint.js";
import { writeLazyRows } from "./rows-lazy.js";
import type { OpenedStores } from "./stores.js";

/*
 * Row 032-03 (spec 032 D5): one scratch worktree's rows, written through
 * the real repositories and lazy-table writers with a pinned clock
 * (`fixture.ts`), so the dump holds no value that changes between runs.
 */

/** Writes every store's rows; each lazy table a first write makes is made here. */
export async function writeRows(stores: OpenedStores): Promise<void> {
  writeMainRows(stores);
  writeLazyRows(stores);
  await writeCodeRows(stores);
  writeLintRows(stores);
}

function writeMainRows({ store }: OpenedStores): void {
  // The recorded path, not the scratch one: a temporary directory would change every run.
  const commonDir = `${ROOT}/.git`;
  store.worktrees.upsert({
    id: WORKTREE,
    root: ROOT,
    commonDir,
    isMain: true,
    registeredAt: at(0),
    daemon: {
      socketPath: `${ROOT}/.git/squeal/daemon.sock`,
      startedAt: at(0),
      heartbeatAt: at(1),
      heartbeatIntervalMs: 5_000,
      squealVersion: "0.0.0-contract",
      token: "token-0001",
    },
  });
  store.worktrees.upsert({
    id: OTHER,
    root: "/home/user/project-other",
    commonDir,
    isMain: false,
    registeredAt: at(0),
    daemon: null,
  });
  store.revisions.append({
    worktreeId: WORKTREE,
    createdAt: at(2),
    head: COMMIT,
    dirty: true,
    trigger: "watch",
    changes: [{ path: "src/ledger.ts", oldHash: "h-old", newHash: "h-new" }],
  });
  store.fileHashes.upsertMany(WORKTREE, [
    {
      path: "src/ledger.ts",
      mtimeMs: 1.5,
      ctimeMs: 2.25,
      size: 120,
      inode: 2 ** 40,
      hash: "h-new",
    },
  ]);
  store.testFiles.put({
    testFile: TEST_FILE,
    closure: {
      testFile: TEST_FILE,
      paths: [TEST_FILE.path, "src/ledger.ts"],
      complete: true,
      method: CLOSURE_METHOD,
    },
    updatedAt: at(3),
    updatedBy: WORKTREE,
  });
  store.testFileKeys.upsertMany([
    { worktreeId: WORKTREE, testFile: TEST_FILE, key: KEY, revision: 1, pending: null },
  ]);
  const location = { path: TEST_FILE.path, line: 3, column: 5 };
  store.checks.upsertMany([
    { check: FAILING, location, templated: false, firstSeenAt: at(4) },
    { check: PASSING, location: null, templated: true, firstSeenAt: at(4) },
  ]);
  store.checkpoints.start({
    id: CHECKPOINT,
    worktreeId: WORKTREE,
    revision: 1,
    kind: "baseline",
    testFiles: [TEST_FILE],
    startedAt: at(5),
  });
  store.runs.start({
    id: RUN,
    worktreeId: WORKTREE,
    revision: 1,
    testFiles: [TEST_FILE],
    checkpointId: CHECKPOINT,
    logDir: `${ROOT}/.git/squeal/runs/${RUN}`,
    startedAt: at(5),
  });
  const provenance = {
    worktreeId: WORKTREE,
    revision: 1,
    commit: COMMIT,
    dirty: true,
    runId: RUN,
    recordedAt: at(6),
  };
  store.results.putMany([
    {
      check: FAILING,
      key: KEY,
      outcome: "fail",
      durationMs: 12.5,
      location,
      fingerprint: FINGERPRINT,
      summary: "expected 1 to be 2",
      errors: [
        {
          name: "AssertionError",
          message: "expected 1 to be 2",
          stack: "AssertionError: expected 1 to be 2\n    at test/a.test.ts:3:5",
          location,
          diff: "- 2\n+ 1",
        },
      ],
      provenance,
    },
    {
      check: PASSING,
      key: KEY,
      outcome: "pass",
      durationMs: 3,
      location: null,
      fingerprint: null,
      summary: null,
      errors: [],
      provenance,
    },
  ]);
  store.runs.finish(RUN, "completed", at(7));
  store.checkpoints.finish(CHECKPOINT, "completed", at(7));
  const state = {
    worktreeId: WORKTREE,
    validity: "current",
    pendingPhase: null,
    observedAt: 1,
    commit: provenance.commit,
    origin: { kind: "own" },
    location,
  } as const;
  store.knownStates.upsertMany([
    {
      ...state,
      check: FAILING,
      origin: { kind: "inherited", worktreeId: OTHER, commit: COMMIT },
      outcome: "fail",
      durationMs: 12.5,
      summary: "expected 1 to be 2",
      fingerprint: FINGERPRINT,
    },
    { ...state, check: PASSING, outcome: "pass", durationMs: 3, summary: null, fingerprint: null },
  ]);
  store.transitions.append([
    {
      worktreeId: WORKTREE,
      check: FAILING,
      kind: "first-seen-fail",
      from: null,
      to: "fail",
      fromFingerprint: null,
      toFingerprint: FINGERPRINT,
      revision: 1,
      at: at(8),
    },
  ]);
  const consumer = CONSUMER;
  store.consumers.register(consumer, at(9));
  store.consumers.touch(consumer, at(10), true);
  store.views.writeMany(consumer, [
    {
      check: FAILING,
      outcome: "fail",
      fingerprint: FINGERPRINT,
      toldAt: at(10),
    },
  ]);
  // The shared observed sets go through their production writers (review
  // wave-0 B1), so a change to their encoding moves rows.jsonl. Inputs are
  // unsorted and repeat a path, so the writers' sorting and merging show.
  const observed = new ObservedSets(store);
  observed.see(TEST_FILE, ["src/b.ts", "src/", "src/a.ts", "src/b.ts"]);
  observed.mark(TEST_FILE, ["src/b.ts", "src/a.ts"]);
  observed.write();
  const modules = new ModuleSets(store);
  modules.mark(TEST_FILE, ["vitest", "node:fs", "@scope/pkg"]);
  modules.write();
  const globs = new GlobListings(store);
  globs.see(
    PROJECT,
    [{ path: "src/b.ts", directories: ["src/data", "src/deep"], recursive: ["src/deep"] }],
    (directory) => [`${directory}/z/`, `${directory}/`],
  );
  globs.write();
  store.meta.set(worktreeMetaKey("editTimings", WORKTREE), JSON.stringify({ v: 1, edits: [] }));
}
