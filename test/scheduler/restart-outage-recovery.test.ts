import { describe, expect, it } from "vitest";
import { healsOnRecovery, notRunReport, notRunText } from "../../src/core/not-run.js";
import { askNoResultRun, readRetries } from "../../src/core/retry/records.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import {
  type CatchUpRepo,
  type CatchUpRunner,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";

/*
 * Row 026-108 S2 (#352): a daemon that starts after its predecessor lost
 * the remote under `whenLost: "not-run"` finds files that outage left
 * UNKNOWN, and a request a retry stored for one of them. The lane's
 * recovery (`onRecovered`) is raised only after an outage the lane saw
 * itself, so its first ready connect calls `requeueUnknown`
 * (`outageBefore`, `daemon/runner-assembly/remote.ts`). That recovery then
 * re-plans and queues the files whose stored not-run reason heals on
 * recovery and takes the predecessor's request; an UNKNOWN file for
 * another reason stays.
 */

const RUN_LOST_REASON: NotRunReason = {
  kind: "remote-lost",
  remote: "agent37",
  files: 1,
  why: "the host ended",
  whenLost: "not-run",
};
const RUN_LOST = notRunText(RUN_LOST_REASON);
/** Not run for a reason no remote recovery heals. */
const CLOSED_REASON: NotRunReason = { kind: "lane-closed", remote: "agent37" };

const FILES = ["a", "b", "c", "d"].map((name) => ({
  path: `test/${name}.test.ts`,
  ms: 1,
  imports: [`src/${name}.ts`],
}));
const A = "test/a.test.ts";
const B = "test/b.test.ts";
const C = "test/c.test.ts";
const D = "test/d.test.ts";
const REF: TestFileRef = { project: "", path: A as never };

/** The remote both daemons plan and run on: `running` false loses each run's host. */
const remoteOf = () => ({ running: true, closed: new Set<string>() });
type Remote = ReturnType<typeof remoteOf>;

/** One daemon's scheduler over `repo`'s store, its runner the remote; `onStart` its baseline. */
function daemon(repo: CatchUpRepo, remote: Remote, onStart: "lookup-only" | "run-missing") {
  const wrap = (runner: CatchUpRunner): RunnerAdapter =>
    new Proxy(runner, {
      get(target, prop, receiver) {
        const value = Reflect.get(target, prop, receiver) as unknown;
        if (typeof value !== "function") return value;
        const method = value as (...args: unknown[]) => Promise<unknown>;
        return async (...args: unknown[]) => {
          if (prop === "run") {
            const files = args[0] as readonly TestFileRef[];
            if (files.some((f) => remote.closed.has(f.path))) return notRunReport(CLOSED_REASON);
            if (!remote.running) return notRunReport(RUN_LOST_REASON);
          }
          return method.apply(target, args);
        };
      },
    });
  return catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 1,
    tierSize: 1,
    policy: onStart === "run-missing" ? RUN_MISSING : {},
    wrapRunner: wrap,
  });
}

/**
 * A predecessor daemon that lost its remote: A and D left not run by the
 * outage, A with a request a retry stored, C not run for another reason;
 * B current. The predecessor has ended.
 */
async function predecessorLost() {
  const repo = catchUpRepo(FILES);
  const remote = remoteOf();
  const first = daemon(repo, remote, "run-missing");
  await first.scheduler.start();
  await first.quiet();
  expect([A, B, C, D].map((p) => first.current(p))).toEqual([true, true, true, true]);
  // The host ends during A's and D's runs: left not run, the outage their reason.
  remote.running = false;
  await first.edit("watch", "src/a.ts", "src/d.ts");
  await first.quiet();
  // C is not run for a reason no recovery heals.
  remote.running = true;
  remote.closed.add(C);
  await first.edit("watch", "src/c.ts");
  await first.quiet();
  const reasons = new Map(
    [...readUnknownFiles(first.store, first.worktreeId).values()].map((f) => [
      f.testFile.path,
      f.reason,
    ]),
  );
  expect([A, C, D].map((p) => reasons.get(p))).toEqual([
    RUN_LOST,
    notRunText(CLOSED_REASON),
    RUN_LOST,
  ]);
  const row = first.store.testFileKeys.list(first.worktreeId).find((r) => r.testFile.path === A);
  const asked = askNoResultRun(first.store, {
    testFile: REF,
    key: row?.key as CheckKey,
    session: "s1",
    reason: "environment",
    at: Date.now(),
    worktreeId: first.worktreeId as WorktreeId,
  });
  expect(asked.kind).toBe("queued");
  await first.scheduler.close();
  return { repo, remote };
}

describe("a new daemon recovers its predecessor's outage (row 026-108 S2, #352)", SLOW, () => {
  it(
    "queues the files the outage left unknown at the first recovery; other unknown files stay",
    SLOW,
    async () => {
      const { repo, remote } = await predecessorLost();
      // The successor starts, lookup-only, with the remote back.
      const next = daemon(repo, remote, "lookup-only");
      await next.scheduler.start();
      await next.quiet();
      const runs = (path: string) => next.runner.runsOf(path).length;
      // The start takes the stored request: A runs, the request ends. D stays unknown.
      expect(next.current(A)).toBe(true);
      expect(readRetries(next.store)).toMatchObject([{ end: { outcome: "passed" } }]);
      expect(next.current(D)).toBe(false);
      const before = [A, B, C, D].map(runs);

      // The lane's first ready connect, as the daemon wires it after a predecessor's outage.
      expect(await next.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(1);
      await next.quiet();
      expect([A, B, C, D].map(runs)).toEqual([
        before[0],
        before[1],
        before[2],
        (before[3] ?? 0) + 1,
      ]);
      expect(next.current(D)).toBe(true);
      // Unrelated: C stays unknown, its reason its own.
      expect(next.current(C)).toBe(false);
      // Nothing left: a second recovery queues nothing.
      expect(await next.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(0);
    },
  );

  it("takes a recovery asked before its start settled once the start has", SLOW, async () => {
    const { repo, remote } = await predecessorLost();
    const next = daemon(repo, remote, "lookup-only");
    // The lane was ready before the scheduler's start settled.
    const starting = next.scheduler.start();
    expect(await next.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(0);
    await starting;
    await next.quiet();
    expect(next.current(D)).toBe(true);
    expect(next.current(C)).toBe(false);
  });

  it("with the remote still lost at the start, the first recovery runs both", SLOW, async () => {
    const { repo, remote } = await predecessorLost();
    remote.running = false;
    const next = daemon(repo, remote, "lookup-only");
    await next.scheduler.start();
    await next.quiet();
    // The start takes the request; A's run is lost again, so it ends unknown, as any lost run's.
    expect(next.current(A)).toBe(false);
    expect(readRetries(next.store)).toMatchObject([{ end: { outcome: "unknown" } }]);
    expect(next.current(D)).toBe(false);

    remote.running = true;
    expect(await next.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(2);
    await next.quiet();
    expect(next.current(A)).toBe(true);
    expect(next.current(D)).toBe(true);
    expect(next.current(C)).toBe(false);
  });
});
