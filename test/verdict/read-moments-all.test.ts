import { appendFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import type { EpochMs } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { daemon, inheritedStale } from "../cli/status-wait-ask-fixture.js";
import { A, B, NOW, repoWith } from "../cli/status-wait-fixture.js";

/*
 * Review 0.1.716 B1 (row 011-477): every store call of a named read, by
 * repository and method, in order, with the clock calls. The pins of
 * `read-moments.test.ts` record five methods; a claim lookup
 * (`testFileKeys.claimed`) is none of them, and the first candidate dropped
 * one unseen. The sequences below were recorded on 0.1.711, before the named
 * wait and the snapshot read the verdict module, and may not change.
 */

const recorder = vi.hoisted(() => ({
  reads: [] as string[][],
  current: [] as string[],
  patched: new WeakSet<object>(),
}));

/** `store` with every method of every repository recorded as `<repository>.<method>`. */
function wrapStore(store: Store): Store {
  if (recorder.patched.has(store)) return store;
  recorder.patched.add(store);
  for (const [name, repo] of Object.entries(store as unknown as Record<string, unknown>)) {
    if (repo === null || typeof repo !== "object") continue;
    const methods = repo as Record<string, unknown>;
    for (const [method, fn] of Object.entries(methods)) {
      if (typeof fn !== "function") continue;
      methods[method] = (...args: unknown[]) => {
        recorder.current.push(`${name}.${method}`);
        return (fn as (...a: unknown[]) => unknown).apply(repo, args);
      };
    }
  }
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

const reset = () => {
  recorder.reads = [];
  recorder.current = [];
};
const recordNow = (): EpochMs => {
  recorder.current.push("now");
  return NOW;
};
/** For re-recording on a known-good commit: `RECORD_OUT=<file>` appends each sequence. */
const out = (name: string, calls: readonly string[] | undefined) => {
  const file = process.env.RECORD_OUT;
  if (file !== undefined) appendFileSync(file, `${JSON.stringify({ name, calls })}\n`);
};

const WAIT_AT_DEADLINE_ONE_QUEUED = [
  "testFileKeys.list",
  "revisions.latest",
  "meta.get",
  "knownStates.list",
  "testFileKeys.list",
  "revisions.latest",
  "meta.get",
  "meta.get",
  "meta.get",
  "checkpoints.lastCompletedFull",
  "checkpoints.lastCompleted",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "worktrees.get",
  "now",
  "meta.get",
  "meta.get",
  "fileHashes.get",
  "fileHashes.get",
  "now",
  "now",
  "meta.get",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "now",
  "worktrees.get",
  "revisions.latest",
  "testFileKeys.list",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "runs.inFlight",
  "meta.get",
  "meta.get",
  "revisions.latest",
  "meta.get",
  "meta.get",
  "meta.get",
  "checkpoints.lastCompletedFull",
  "checkpoints.lastCompleted",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "testFileKeys.claimed",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "testFileKeys.claimed",
  "meta.get",
  "now",
  "revisions.latest",
  "now",
  "now",
];

const WAIT_WITH_AN_UNTAKEN_ASK = [
  "testFileKeys.list",
  "revisions.latest",
  "meta.get",
  "knownStates.list",
  "testFileKeys.list",
  "revisions.latest",
  "meta.get",
  "meta.get",
  "meta.get",
  "checkpoints.lastCompletedFull",
  "checkpoints.lastCompleted",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "worktrees.get",
  "now",
  "meta.get",
  "meta.get",
  "fileHashes.get",
  "fileHashes.get",
  "now",
  "now",
  "testFileKeys.list",
  "knownStates.list",
  "meta.get",
  "meta.get",
  "testFileKeys.claimed",
  "testFileKeys.list",
  "knownStates.list",
  "meta.get",
  "meta.get",
  "testFileKeys.claimed",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "now",
  "worktrees.get",
  "revisions.latest",
  "testFileKeys.list",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "runs.inFlight",
  "meta.get",
  "meta.get",
  "revisions.latest",
  "meta.get",
  "meta.get",
  "meta.get",
  "checkpoints.lastCompletedFull",
  "checkpoints.lastCompleted",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "testFileKeys.claimed",
  "meta.get",
  "meta.get",
  "meta.get",
  "worktrees.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "meta.get",
  "testFileKeys.claimed",
  "now",
  "revisions.latest",
  "now",
  "now",
  "testFileKeys.list",
  "knownStates.list",
  "meta.get",
  "meta.get",
  "testFileKeys.claimed",
];

describe("every store call of a named read, in order (review 0.1.716 B1)", () => {
  it("a named wait that ends at its deadline with one file queued: its last read", async () => {
    const { repo } = repoWith([A], [B]);
    reset();
    const d = daemon([], 80);

    const got = await waitForNamed(repo.main, [A, B], {
      ...d.options,
      pollMs: 20,
      settleMs: 0,
      now: recordNow,
    });

    expect(got.outcome).toBe("timeout");
    out("d", recorder.reads.at(-1));
    expect(recorder.reads.at(-1)).toEqual(WAIT_AT_DEADLINE_ONE_QUEUED);
  });

  it("a named wait with one asked, untaken run at its deadline: its last read, the claim lookup of the asked file's own standing among it", async () => {
    const { repo, store } = repoWith([], [B]);
    inheritedStale(store, repo.mainId);
    reset();
    const d = daemon([], 80);

    const got = await waitForNamed(repo.main, [A, B], {
      ...d.options,
      pollMs: 20,
      settleMs: 0,
      now: recordNow,
    });

    expect(got.outcome).toBe("timeout");
    if (got.outcome === "unavailable") throw new Error("unavailable");
    expect(got.files[0]?.standing?.kind).toBe("asked");
    out("e", recorder.reads.at(-1));
    expect(recorder.reads.at(-1)).toEqual(WAIT_WITH_AN_UNTAKEN_ASK);
    expect(recorder.reads.at(-1)?.filter((call) => call === "testFileKeys.claimed")).toHaveLength(
      WAIT_WITH_AN_UNTAKEN_ASK.filter((call) => call === "testFileKeys.claimed").length,
    );
  });
});
