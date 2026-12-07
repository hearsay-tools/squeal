import { afterEach, describe, expect, it } from "vitest";
import { StatCache } from "../../src/core/hash/stat-cache.js";
import type { SchedulerContext } from "../../src/core/scheduler/context.js";
import { onlyEditorScratch } from "../../src/core/scheduler/editor-scratch.js";
import type { FileState } from "../../src/core/scheduler/files.js";
import { Ledger } from "../../src/core/scheduler/ledger.js";
import { Priority } from "../../src/core/scheduler/queue.js";
import {
  BACKLOG_QUIET_MS,
  BacklogQuiet,
  CATCHUP_QUIET_MS,
  catchUpIds,
  quietCaughtUp,
  quietQueued,
} from "../../src/core/scheduler/quiet.js";
import { laneOf } from "../../src/core/scheduler/tiers.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { EpochMs, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { FileChange } from "../../src/core/types/revision.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";
import type { Store } from "../../src/core/types/store.js";
import { liveDaemon } from "../delivery/fakes.js";
import { freshStore } from "../state/helpers.js";

/*
 * Row 011-495 (spec 011 C4 step 5 as amended 2026-12-07): a revision
 * starts a lane's wait before catch-up again only when it queues catch-up
 * of the lane, or re-keys a file that was queued as catch-up before its
 * settle (`wasCatchUp`); a pure leaf edit starts only the wait after a
 * cancel again. Per lane. The scheduler's side, on a virtual clock, is
 * `catch-up-quiet-leaf-live.test.ts`.
 */

const WT = "wt-011-495" as WorktreeId;
const T0 = 1_000_000 as EpochMs;
const stores: Store[] = [];

afterEach(() => {
  for (const store of stores.splice(0)) store.close();
});

/** Two lanes: `test/a*` runs in `a`, the rest in `b`. */
function setup() {
  const store = freshStore();
  stores.push(store);
  liveDaemon(store, WT);
  const at = { now: T0 as number };
  const quiet = new BacklogQuiet();
  const lane = (ref: TestFileRef) => (ref.path.startsWith("test/a") ? "a" : "b");
  const context = {
    root: "/repo/wt-011-495",
    store,
    sink: createStateSink(store),
    worktreeId: WT,
    policy: DEFAULT_POLICY,
    now: () => at.now,
    note: () => {},
    runsDir: "/repo/.git/squeal/runs",
    hostLoad: () => ({ oneMinute: null, cpus: 1 }),
    runner: { traits: { ...NO_TRAITS, lane } },
    keys: {
      runnerOf: () => undefined,
      runtimeIdentity: () => "",
      writeRuntimeApplications: () => {},
      index: { key: () => null, keysReadAsOne: () => null },
      cache: new StatCache(),
      stabilityPaths: () => [],
      beginRun: () => 1,
      endRun: () => {},
    },
    quiet,
  } as unknown as SchedulerContext;
  const ledger = new Ledger(context);
  const laneA = laneOf(context, { project: "", path: "test/a.test.ts" });
  const laneB = laneOf(context, { project: "", path: "test/b.test.ts" });
  return { ledger, context, quiet, at, laneA, laneB };
}

/** Queues `path` as catch-up or as an edit's (recent), at a key of its own. */
function queue(ledger: Ledger, path: string, catchUp: boolean): FileState {
  const file = ledger.file({ project: "", path }) ?? ledger.addFile({ project: "", path });
  file.key = `${path}${catchUp}`.padEnd(64, "0") as CheckKey;
  ledger.enqueue(file, catchUp ? Priority.transitive : Priority.edited, false, !catchUp, catchUp);
  return file;
}

describe("BacklogQuiet.queued: catch-up's wait starts again only for catch-up (row 011-495)", () => {
  it("a leaf edit starts the wait after a cancel again and leaves catch-up's end", () => {
    const quiet = new BacklogQuiet();
    quiet.cancelled("vitest", T0);
    quiet.caughtUp("vitest", T0);
    const later = (T0 + 10_000) as EpochMs;
    quiet.queued("vitest", later);
    expect(quiet.ends(later).get("vitest")).toBe(later + BACKLOG_QUIET_MS);
    expect(quiet.catchUpEnds(later).get("vitest")).toBe(T0 + CATCHUP_QUIET_MS);
  });

  it("a revision that queues catch-up starts both again; with no wait it starts none", () => {
    const quiet = new BacklogQuiet();
    quiet.queued("vitest", T0, true);
    expect(quiet.catchUpWaits("vitest", (T0 + 1) as EpochMs)).toBe(false);
    expect(quiet.waits("vitest", (T0 + 1) as EpochMs)).toBe(false);

    quiet.cancelled("vitest", T0);
    quiet.caughtUp("vitest", T0);
    const later = (T0 + 10_000) as EpochMs;
    quiet.queued("vitest", later, true);
    expect(quiet.ends(later).get("vitest")).toBe(later + BACKLOG_QUIET_MS);
    expect(quiet.catchUpEnds(later).get("vitest")).toBe(later + CATCHUP_QUIET_MS);
  });
});

describe("quietQueued: per lane, catch-up queued or queued so before the settle (row 011-495)", () => {
  it("a lane with a catch-up miss starts its wait again; a lane with only an edit's does not", () => {
    const { ledger, context, quiet, at, laneA, laneB } = setup();
    expect(laneA).not.toBe(laneB);
    queue(ledger, "test/a0.test.ts", true);
    queue(ledger, "test/b0.test.ts", true);
    quiet.caughtUp(laneA, T0);
    quiet.caughtUp(laneB, T0);
    at.now = T0 + 60_000;

    const misses = [
      queue(ledger, "test/a1.test.ts", true),
      queue(ledger, "test/b1.test.ts", false),
    ];
    quietQueued(context, ledger, misses);

    const now = at.now as EpochMs;
    expect(quiet.catchUpEnds(now).get(laneA)).toBe(now + CATCHUP_QUIET_MS);
    expect(quiet.catchUpEnds(now).get(laneB)).toBe(T0 + CATCHUP_QUIET_MS);
  });

  it("a file queued as catch-up that the settle made recent starts the wait again by `wasCatchUp`", () => {
    const { ledger, context, quiet, at, laneA } = setup();
    const ref = { project: "", path: "test/a0.test.ts" };
    queue(ledger, ref.path, true);
    queue(ledger, "test/a1.test.ts", true);
    quiet.caughtUp(laneA, T0);
    at.now = T0 + 60_000;

    // Read before the settle; the edit then re-keys the file and queues it as recent.
    const was = catchUpIds(ledger, [ref, { project: "", path: "test/a9.test.ts" }]);
    expect([...was]).toHaveLength(1);
    const misses = [queue(ledger, ref.path, false)];
    expect(ledger.queue.isCatchUp(ref)).toBe(false);

    // Red without `wasCatchUp`: the file reads recent now, a leaf edit's.
    quietQueued(context, ledger, misses);
    expect(quiet.catchUpEnds(at.now as EpochMs).get(laneA)).toBe(T0 + CATCHUP_QUIET_MS);
    quietQueued(context, ledger, misses, [], was);
    expect(quiet.catchUpEnds(at.now as EpochMs).get(laneA)).toBe(at.now + CATCHUP_QUIET_MS);
  });

  it("a miss that is not queued starts nothing, `wasCatchUp` or not", () => {
    const { ledger, context, quiet, at, laneA } = setup();
    queue(ledger, "test/a0.test.ts", true);
    quiet.caughtUp(laneA, T0);
    const ref = { project: "", path: "test/a5.test.ts" };
    const file = ledger.addFile(ref);
    at.now = T0 + 60_000;
    quietQueued(context, ledger, [file], [], new Set([file.id]));
    expect(quiet.catchUpEnds(at.now as EpochMs).get(laneA)).toBe(T0 + CATCHUP_QUIET_MS);
  });

  it("editor scratch alone starts neither wait again (row 011-117)", () => {
    const { ledger, context, quiet, at, laneA } = setup();
    quiet.cancelled(laneA, T0);
    quiet.caughtUp(laneA, T0);
    at.now = T0 + 10_000;
    const misses = [queue(ledger, "test/a1.test.ts", true)];
    const scratch = [{ path: "src/.a.ts.swp", oldHash: null, newHash: "1" }] as FileChange[];
    expect(onlyEditorScratch(scratch)).toBe(true);
    quietQueued(context, ledger, misses, scratch);
    const now = at.now as EpochMs;
    expect(quiet.ends(now).get(laneA)).toBe(T0 + BACKLOG_QUIET_MS);
    expect(quiet.catchUpEnds(now).get(laneA)).toBe(T0 + CATCHUP_QUIET_MS);
  });
});

describe("a commit's release reaches its revisions' late work (review 0.1.772 B1)", () => {
  it("through the released revision neither helper starts catch-up's wait; the wait after a cancel does", () => {
    const { ledger, context, quiet, at, laneA } = setup();
    const file = queue(ledger, "test/a0.test.ts", true);
    quiet.cancelled(laneA, T0);
    quiet.caughtUp(laneA, T0, 7);
    at.now = T0 + 10_000;
    quiet.endCatchUp(at.now as EpochMs, 7);

    at.now = T0 + 12_000;
    quietQueued(context, ledger, [file], [], new Set(), 7);
    quietCaughtUp(context, ledger, [file.id], 7);
    const now = at.now as EpochMs;
    expect(quiet.catchUpWaits(laneA, now)).toBe(false);
    expect(quiet.ends(now).get(laneA)).toBe(now + BACKLOG_QUIET_MS);

    // A revision after the commit's waits again.
    quietCaughtUp(context, ledger, [file.id], 8);
    expect(quiet.catchUpEnds(now).get(laneA)).toBe(now + CATCHUP_QUIET_MS);
    at.now = T0 + 15_000;
    quietQueued(context, ledger, [file], [], new Set(), 8);
    expect(quiet.catchUpEnds(at.now as EpochMs).get(laneA)).toBe(at.now + CATCHUP_QUIET_MS);
  });
});
