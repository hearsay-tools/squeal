import { describe, expect, it, vi } from "vitest";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { namedSnapshot } from "../../src/cli/wait/snapshot.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { A, B, C, finish, NOW, repoWith } from "../cli/status-wait-fixture.js";
import { UNRELATED_CHANGE, unlistedRepo } from "./seed.js";

/*
 * Row 011-475: pins the exact store calls (`knownStates.list`, `testFileKeys.list`,
 * `revisions.range`, `worktrees.get`, `results.byKey`) made by `namedSnapshot` and
 * `waitForNamed` in order. Rows 011-476 and 011-477 must keep these sequences intact.
 */

const recorder = vi.hoisted(() => ({
  reads: [] as string[][],
  current: [] as string[],
  patched: new WeakSet<object>(),
  afterRead: null as ((readIndex: number) => void) | null,
}));

function wrapStore(store: Store): Store {
  if (recorder.patched.has(store)) return store;
  recorder.patched.add(store);

  const ksList = store.knownStates.list.bind(store.knownStates);
  store.knownStates.list = (worktreeId, files) => {
    recorder.current.push(
      files === undefined ? "knownStates.list whole" : `knownStates.list files:${files.length}`,
    );
    return ksList(worktreeId, files);
  };

  const tfkList = store.testFileKeys.list.bind(store.testFileKeys);
  store.testFileKeys.list = (worktreeId, files) => {
    recorder.current.push(
      files === undefined ? "testFileKeys.list whole" : `testFileKeys.list files:${files.length}`,
    );
    return tfkList(worktreeId, files);
  };

  const revRange = store.revisions.range.bind(store.revisions);
  store.revisions.range = (worktreeId, after, upTo) => {
    recorder.current.push("revisions.range whole");
    return revRange(worktreeId, after, upTo);
  };

  const wtGet = store.worktrees.get.bind(store.worktrees);
  store.worktrees.get = (id) => {
    recorder.current.push("worktrees.get whole");
    return wtGet(id);
  };

  const resByKey = store.results.byKey.bind(store.results);
  store.results.byKey = (key, usedAt) => {
    recorder.current.push("results.byKey whole");
    return resByKey(key, usedAt);
  };

  return store;
}

vi.mock("../../src/core/status/open.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/status/open.js")>();
  return {
    ...actual,
    withStatusStore: ((cwd, options, fn) => {
      const bucket: string[] = [];
      recorder.current = bucket;
      recorder.reads.push(bucket);
      const readIndex = recorder.reads.length - 1;
      const result = actual.withStatusStore(cwd, options, (context) =>
        fn({ ...context, store: wrapStore(context.store) }),
      );
      recorder.afterRead?.(readIndex);
      return result;
    }) as typeof actual.withStatusStore,
  };
});

const syncedAt =
  (revision: number): (() => DaemonSync) =>
  () => ({
    current: (): SyncState => ({
      state: "synced",
      revision: revision as RevisionNumber,
      incarnation: null,
    }),
    stop: () => {},
  });

function resetRecorder(afterRead: ((readIndex: number) => void) | null = null) {
  recorder.reads = [];
  recorder.current = [];
  recorder.afterRead = afterRead;
}

describe("store call sequences at each read moment (row 011-475)", () => {
  it("(a) snapshot of two current files", async () => {
    const { repo } = repoWith([], [B, C]);
    resetRecorder();

    const got = await namedSnapshot(repo.main, [B, C], {
      now: () => NOW,
      settleMs: 0,
      sync: syncedAt(4),
    });

    expect(got.outcome).toBe("settled");
    expect(recorder.reads.flat()).toEqual([
      "testFileKeys.list whole",
      "testFileKeys.list whole",
      "knownStates.list files:2",
      "testFileKeys.list files:2",
      "worktrees.get whole",
      "worktrees.get whole",
      "worktrees.get whole",
      "testFileKeys.list whole",
      "worktrees.get whole",
      "worktrees.get whole",
      "worktrees.get whole",
    ]);
  });

  it("(b) snapshot with listing pending and a fixed selection", async () => {
    const { repo } = unlistedRepo([UNRELATED_CHANGE]);
    resetRecorder();

    const got = await namedSnapshot(repo.main, [B, C], {
      now: () => NOW,
      settleMs: 0,
      sync: syncedAt(5),
    });

    expect(got.outcome).toBe("settled");
    expect(recorder.reads.flat()).toEqual([
      "testFileKeys.list whole",
      "testFileKeys.list whole",
      "knownStates.list files:2",
      "testFileKeys.list files:2",
      "worktrees.get whole",
      "revisions.range whole",
      "worktrees.get whole",
      "worktrees.get whole",
      "testFileKeys.list whole",
      "worktrees.get whole",
      "worktrees.get whole",
      "revisions.range whole",
      "worktrees.get whole",
    ]);
  });

  it("(c) named wait: undecided first read (one file queued), second read ends it", async () => {
    const { repo, store } = repoWith([A], [B]);
    resetRecorder((index) => {
      if (index === 0) finish(store, repo.mainId, A);
    });

    const got = await waitForNamed(repo.main, [A, B], {
      timeoutMs: 5_000,
      pollMs: 5,
      settleMs: 0,
      now: () => NOW,
      sync: syncedAt(4),
      promote: () => {},
      ask: async () => [],
    });

    expect(got.outcome).toBe("settled");
    expect(recorder.reads).toHaveLength(2);
    const [poll, lastRead] = recorder.reads;
    expect(poll).toEqual([
      "testFileKeys.list whole",
      "testFileKeys.list whole",
      "knownStates.list files:2",
      "testFileKeys.list files:2",
      "worktrees.get whole",
      "worktrees.get whole",
      "testFileKeys.list files:2",
      "knownStates.list files:1",
      "worktrees.get whole",
    ]);
    expect(lastRead).toEqual([
      "testFileKeys.list whole",
      "knownStates.list files:2",
      "testFileKeys.list files:2",
      "worktrees.get whole",
      "worktrees.get whole",
      "worktrees.get whole",
      "testFileKeys.list whole",
      "worktrees.get whole",
      "worktrees.get whole",
      "worktrees.get whole",
    ]);
  });
});
