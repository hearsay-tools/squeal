import { describe, expect, it, onTestFinished } from "vitest";
import { healsOnRecovery, NotRunError, notRunReport, notRunText } from "../../src/core/not-run.js";
import { askNoResultRun, readRetries } from "../../src/core/retry/records.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";

/*
 * Row 026-108 S4 (#341, #352; #343 comment of 2026-12-02): a remote's
 * recovery asks the runner again for the files its outage blocked. That
 * retry asked the runner under the scheduler's lock, so a planning call
 * the remote held kept every status read and every edit waiting, each call
 * up to its own bound (666 s by default), one after the other. Now the
 * recovery's runner calls are made outside the lock, beside the reads and
 * edits, and the whole retry has one bound: past it, the files stay unknown
 * with the remote's outage as their reason, so the next recovery asks again.
 */

const SINCE = "2026-11-29T22:26:56.929Z";
const lostReason: NotRunReason = {
  kind: "not-planned",
  remote: "agent37",
  state: "unreachable",
  why: "the host ended",
  since: SINCE,
};
const RUN_LOST_REASON: NotRunReason = {
  kind: "remote-lost",
  remote: "agent37",
  files: 1,
  why: "the host ended",
  whenLost: "not-run",
};

const FILES = ["a", "b"].map((name) => ({
  path: `test/${name}.test.ts`,
  ms: 1,
  imports: [`src/${name}.ts`],
}));
const A = "test/a.test.ts";
const B = "test/b.test.ts";
const REF: TestFileRef = { project: "", path: A as never };
const PLANNING = new Set(["environment", "testFiles", "closure", "affected"]);

/** A promise settled from outside; settled at the test's end at the latest, so its cleanup ends. */
function deferred() {
  let resolve: () => void = () => {};
  const promise = new Promise<void>((r) => {
    resolve = r;
  });
  onTestFinished(() => resolve());
  return { promise, resolve };
}

/**
 * A side whose runner is a remote that plans: `remote.down` rejects planning
 * with the outage; `remote.hold` makes each planning call wait for it first.
 */
function side(runnerPartMs?: number) {
  const remote = {
    down: false,
    running: true,
    hold: null as Promise<void> | null,
    /** Each planning call answers this long after it is asked. */
    delayMs: 0,
    /** Planning calls started while `hold` was set. */
    held: 0,
    planningCalls: 0,
  };
  const wrap = (runner: CatchUpRunner): RunnerAdapter =>
    new Proxy(runner, {
      get(target, prop, receiver) {
        const value = Reflect.get(target, prop, receiver) as unknown;
        if (typeof value !== "function") return value;
        const method = value as (...args: unknown[]) => Promise<unknown>;
        return async (...args: unknown[]) => {
          if (PLANNING.has(String(prop))) {
            remote.planningCalls++;
            if (remote.hold !== null) {
              remote.held++;
              await remote.hold;
            }
            if (remote.delayMs > 0)
              await new Promise((resolve) => setTimeout(resolve, remote.delayMs));
            if (remote.down) throw new NotRunError(lostReason);
          }
          if (prop === "run" && !remote.running) return notRunReport(RUN_LOST_REASON);
          return method.apply(target, args);
        };
      },
    });
  const repo = catchUpRepo(FILES);
  const s = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 1,
    tierSize: 1,
    policy: RUN_MISSING,
    wrapRunner: wrap,
    ...(runnerPartMs === undefined ? {} : { runnerPartMs }),
  });
  const reasonOf = (path: string) =>
    [...readUnknownFiles(s.store, s.worktreeId).values()].find((f) => f.testFile.path === path)
      ?.reason;
  const ask = () => {
    const row = s.store.testFileKeys.list(s.worktreeId).find((r) => r.testFile.path === A);
    return askNoResultRun(s.store, {
      testFile: REF,
      key: row?.key as CheckKey,
      session: "s1",
      reason: "environment",
      at: Date.now(),
      worktreeId: s.worktreeId as WorktreeId,
    });
  };
  return { s, remote, reasonOf, ask };
}

/** Every file blocked by the lost remote, a run of A asked and stored; then the remote is back. */
async function lostThenBack(runnerPartMs?: number) {
  const t = side(runnerPartMs);
  const { s, remote } = t;
  await s.scheduler.start();
  await s.quiet();
  remote.running = false;
  await s.edit("watch", "src/a.ts");
  await s.quiet();
  remote.down = true;
  await s.edit("watch", "src/b.ts");
  await s.quiet();
  expect(t.reasonOf(A)).toContain(notRunText(lostReason));
  expect(t.reasonOf(B)).toContain(notRunText(lostReason));
  expect(t.ask().kind).toBe("queued");
  return t;
}

const pending = (t: ReturnType<typeof side>) =>
  readRetries(t.s.store).filter((r) => r.end === null);

/** `promise` settled within `ms`: its value, or `"late"`. */
async function within<T>(promise: Promise<T>, ms: number): Promise<T | "late"> {
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<"late">((resolve) => {
    timer = setTimeout(() => resolve("late"), ms);
  });
  try {
    return await Promise.race([promise, late]);
  } finally {
    clearTimeout(timer);
  }
}

/** Waits, a tick at a time up to `ms`, until `ok`. */
async function until(ok: () => boolean, ms = 10_000): Promise<void> {
  const end = Date.now() + ms;
  while (!ok()) {
    if (Date.now() > end) throw new Error("condition not met in time");
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}

describe("a remote's recovery whose planning the remote holds (row 026-108 S4)", SLOW, () => {
  it("keeps status reads, edits and the store's heartbeat going while it waits", SLOW, async () => {
    const t = await lostThenBack();
    const { s, remote } = t;
    const gate = deferred();
    remote.down = false;
    remote.running = true;
    remote.hold = gate.promise;
    const recovery = s.scheduler.requeueUnknown?.(healsOnRecovery) ?? Promise.resolve(0);
    await until(() => remote.held > 0);
    // A status read, as `squeal status` and a named wait's sync ask the scheduler.
    const reading: Promise<unknown> =
      s.scheduler.readers?.([A as never], "wait") ?? Promise.resolve();
    const read = await within(reading, 2_000);
    expect(read).not.toBe("late");
    // The daemon's heartbeat writes through the store meanwhile.
    const at = Date.now();
    s.store.worktrees.heartbeat(s.worktreeId, at);
    expect(s.store.worktrees.get(s.worktreeId)?.daemon?.heartbeatAt).toBe(at);
    // An edit's reconciliation pass is taken meanwhile too.
    expect(await within(s.edit("watch", "src/b.ts"), 2_000)).not.toBe("late");
    // Released: the recovery ends and A, then B, get their verdicts.
    remote.hold = null;
    gate.resolve();
    await recovery;
    await s.quiet();
    expect(s.current(A)).toBe(true);
    expect(s.current(B)).toBe(true);
    expect(pending(t)).toEqual([]);
  });

  it(
    "ends after its bound, the files unknown with the outage reason, and the next recovery asks again",
    SLOW,
    async () => {
      const t = await lostThenBack(1_000);
      const { s, remote } = t;
      const gate = deferred();
      remote.down = false;
      remote.hold = gate.promise;
      const started = Date.now();
      const ended = await within(
        s.scheduler.requeueUnknown?.(healsOnRecovery) ?? Promise.resolve(0),
        8_000,
      );
      expect(ended).not.toBe("late");
      expect(Date.now() - started).toBeLessThan(8_000);
      await s.quiet();
      // Nothing ran: no PASS or FAIL stored for a file that did not run.
      expect(s.current(A)).toBe(false);
      expect(s.current(B)).toBe(false);
      for (const path of [A, B]) expect(t.reasonOf(path)).toContain(notRunText(lostReason));
      expect(pending(t)).toHaveLength(1);
      // The remote answers again: the next recovery retries the same files.
      remote.hold = null;
      remote.running = true;
      gate.resolve();
      await s.scheduler.requeueUnknown?.(healsOnRecovery);
      await s.quiet();
      expect(s.current(A)).toBe(true);
      expect(s.current(B)).toBe(true);
      expect(pending(t)).toEqual([]);
    },
  );

  it(
    "bounds its calls together: calls that each answer within the bound do not add up past it",
    SLOW,
    async () => {
      const t = await lostThenBack(1_000);
      const { s, remote } = t;
      remote.down = false;
      remote.running = true;
      // Each call answers within the bound; the retry's calls (environment, listing, two closures) take 2.4 s.
      remote.delayMs = 600;
      const started = Date.now();
      await s.scheduler.requeueUnknown?.(healsOnRecovery);
      expect(Date.now() - started).toBeLessThan(2_000);
      await s.quiet();
      expect(s.current(A)).toBe(false);
      for (const path of [A, B]) expect(t.reasonOf(path)).toContain(notRunText(lostReason));
      expect(pending(t)).toHaveLength(1);
    },
  );
});
