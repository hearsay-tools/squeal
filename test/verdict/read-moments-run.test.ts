import { afterEach, describe, expect, it, vi } from "vitest";
import { runWait } from "../../src/cli/wait/wait.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { closeLoopFixtures, ref, scratch, socketPath, steppedClock } from "../cli/wait/fixture.js";

/*
 * Row 011-478: pins the exact store calls (`knownStates.list`, `testFileKeys.list`,
 * `revisions.range`, `worktrees.get`, `results.byKey`) and clock reads (`now`)
 * made by the run waits (`group` and `checkpoint` in `src/cli/wait/reads.ts`)
 * in order. Split from `read-moments.test.ts` to keep both files under 300 lines.
 * Committed green before any caller edit; these sequences may not change afterwards.
 */

const recorder = vi.hoisted(() => ({
  reads: [] as string[][],
  current: [] as string[],
  patched: new WeakSet<object>(),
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
      return actual.withStatusStore(cwd, options, (context) =>
        fn({ ...context, store: wrapStore(context.store) }),
      );
    }) as typeof actual.withStatusStore,
  };
});

function resetRecorder() {
  recorder.reads = [];
  recorder.current = [];
}

function recordedPorts(clock: ReturnType<typeof steppedClock>) {
  return {
    ...clock.ports,
    now: () => {
      recorder.current.push("now");
      return clock.ports.now();
    },
  };
}

const NOW = 1_700_000_000_000;
const GROUPS = {
  checks: [{ name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" }],
};
const E2E = "test/e2e/a.test.ts";
const A = "test/a.test.ts";

afterEach(() => {
  closeLoopFixtures();
});

describe("run-wait store call sequences at each read moment (row 011-478)", () => {
  it("(f) group run wait: pending first read, settled second read", async () => {
    const w = scratch(GROUPS);
    const clock = steppedClock(NOW);
    w.daemon(clock.start);
    w.file(E2E, { validity: "pending", pending: "queued" });
    clock.onPause((n) => {
      if (n === 1) w.file(E2E);
    });
    resetRecorder();

    const outcome = await runWait(
      {
        wait: "group",
        root: w.root,
        socketPath: socketPath(),
        deadline: clock.start + 60_000,
        files: { kind: "group", group: "e2e" },
      },
      recordedPorts(clock),
    );

    expect(outcome).toMatchObject({ kind: "ended", verdict: { testFiles: 1 } });
    expect(recorder.reads).toHaveLength(2);
    const [poll, ended] = recorder.reads;
    expect(poll).toEqual([
      "testFileKeys.list whole",
      "knownStates.list files:1",
      "testFileKeys.list files:1",
      "worktrees.get whole",
      "now",
      "now",
      "worktrees.get whole",
      "worktrees.get whole",
      "now",
      "now",
      "now",
    ]);
    expect(ended).toEqual([
      "testFileKeys.list whole",
      "knownStates.list files:1",
      "testFileKeys.list files:1",
      "worktrees.get whole",
      "now",
      "testFileKeys.list files:1",
      "worktrees.get whole",
    ]);
  });

  it("(g) checkpoint run wait: running first read, completed second read", async () => {
    const w = scratch();
    const clock = steppedClock(NOW);
    w.daemon(clock.start);
    w.store.checkpoints.start({
      id: "c1",
      worktreeId: w.id,
      revision: 3 as RevisionNumber,
      kind: "run-all",
      testFiles: [ref(A)],
      startedAt: 1,
    });
    w.file(A, { validity: "pending", pending: "running" });
    clock.onPause((n) => {
      if (n === 1) {
        w.file(A);
        w.store.checkpoints.finish("c1", "completed", 2);
      }
    });
    resetRecorder();

    const outcome = await runWait(
      {
        wait: "checkpoint",
        root: w.root,
        socketPath: socketPath(),
        deadline: clock.start + 60_000,
        checkpoint: { id: "c1", worktreeId: w.id, revision: 3 as RevisionNumber },
        files: { kind: "lane", lane: null },
      },
      recordedPorts(clock),
    );

    expect(outcome).toMatchObject({ kind: "ended", verdict: { testFiles: 1 } });
    expect(recorder.reads).toHaveLength(2);
    const [poll, ended] = recorder.reads;
    expect(poll).toEqual([
      "now",
      "now",
      "worktrees.get whole",
      "worktrees.get whole",
      "now",
      "now",
      "now",
    ]);
    expect(ended).toEqual(["now", "testFileKeys.list whole", "worktrees.get whole"]);
  });
});
