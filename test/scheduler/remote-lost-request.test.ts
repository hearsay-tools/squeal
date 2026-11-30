import { describe, expect, it } from "vitest";
import { askNoResultRun, readRetries } from "../../src/core/retry/records.js";
import { isRemoteOutageReason } from "../../src/core/scheduler/outage-recovery.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { RunnerAdapter, RunReport } from "../../src/core/types/runner.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";

/*
 * Row 026-58 (#333): a remote that plans, lost under `whenLost: "not-run"`,
 * rejects the runner's planning calls, so every file is blocked with the
 * outage as its reason and a run asked of a keyed file was never claimed:
 * it stayed pending in the store, and nothing freed it once the remote was
 * back. Now its recovery, or the request itself, asks the runner once for
 * the files the outage blocked; the files then run and the request ends. A
 * file blocked for another runner failure stays blocked.
 */

const lost = (since: string) =>
  `remote agent37 unreachable since ${since} (the host ended); not planned here (whenLost "not-run")`;
const SINCE = "2026-11-29T22:26:56.929Z";
const LATER = "2026-11-29T22:31:02.000Z";
const RUN_LOST =
  'remote agent37 unreachable during the run of 1 files (the host ended); not run here (whenLost "not-run"); waits retry once agent37 reconnects or run squeal retry';
const SYNTAX = "Unexpected token in test/b.test.ts";

const FILES = ["a", "b"].map((name) => ({
  path: `test/${name}.test.ts`,
  ms: 1,
  imports: [`src/${name}.ts`],
}));
const A = "test/a.test.ts";
const B = "test/b.test.ts";
const REF: TestFileRef = { project: "", path: A as never };
const PLANNING = new Set(["environment", "testFiles", "closure", "affected"]);

/** A side whose runner is a remote that plans: `remote.down` rejects planning with `remote.reason`. */
function side() {
  const remote = {
    down: false,
    reason: lost(SINCE),
    running: true,
    /** Closures of these paths fail with a syntax error, the remote reachable. */
    broken: new Set<string>(),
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
            if (remote.down) throw new Error(remote.reason);
            const ref = args[0] as TestFileRef | undefined;
            if (prop === "closure" && ref !== undefined && remote.broken.has(ref.path))
              throw new Error(SYNTAX);
          }
          if (prop === "run" && !remote.running) {
            return {
              end: "crashed",
              durationMs: 0,
              completedFiles: [],
              results: [],
              fileErrors: [],
              failure: RUN_LOST,
            } satisfies RunReport;
          }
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

/** A asked to run with no result at its key, then the remote lost while planning: every file blocked. */
async function lostWithAsked() {
  const t = side();
  const { s, remote } = t;
  await s.scheduler.start();
  await s.quiet();
  expect(s.current(A)).toBe(true);
  // The host ends during A's run, then under the next edit's planning.
  remote.running = false;
  await s.edit("watch", "src/a.ts");
  await s.quiet();
  expect(t.reasonOf(A)).toBe(RUN_LOST);
  remote.down = true;
  await s.edit("watch", "src/b.ts");
  await s.quiet();
  expect(t.reasonOf(A)).toContain(lost(SINCE));
  expect(t.reasonOf(B)).toContain(lost(SINCE));
  expect(t.ask().kind).toBe("queued");
  return t;
}

const runsOf = (t: ReturnType<typeof side>, path: string) => t.s.runner.runsOf(path).length;
const pending = (t: ReturnType<typeof side>) =>
  readRetries(t.s.store).filter((r) => r.end === null);

describe("a run asked of a file a lost remote blocked (row 026-58, #333)", SLOW, () => {
  it(
    "a request while the remote is down asks the runner once, runs nothing, and keeps the newer reason",
    SLOW,
    async () => {
      const t = await lostWithAsked();
      const runs = runsOf(t, A);
      const calls = t.remote.planningCalls;
      t.remote.reason = lost(LATER);
      await t.s.scheduler.requestRetries();
      await t.s.quiet();
      // One runner retry, refused again: nothing runs here, the files keep the newer reason.
      expect(t.remote.planningCalls).toBeGreaterThan(calls);
      expect(runsOf(t, A)).toBe(runs);
      expect(t.reasonOf(A)).toContain(lost(LATER));
      expect(pending(t)).toHaveLength(1);
      // No loop while the remote stays down: a quiet scheduler asks the runner nothing more.
      const after = t.remote.planningCalls;
      await t.s.quiet();
      expect(t.remote.planningCalls).toBe(after);
    },
  );

  it(
    "once the remote is back, its recovery runs the asked file and ends the request",
    SLOW,
    async () => {
      const t = await lostWithAsked();
      await t.s.scheduler.requestRetries();
      await t.s.quiet();
      expect(pending(t)).toHaveLength(1);
      const runs = runsOf(t, A);
      t.remote.down = false;
      t.remote.running = true;
      // The lane's `onRecovered`, as the daemon wires it.
      await t.s.scheduler.requeueUnknown?.(isRemoteOutageReason);
      await t.s.quiet();
      expect(runsOf(t, A)).toBe(runs + 1);
      expect(t.s.current(A)).toBe(true);
      expect(t.s.current(B)).toBe(true);
      expect(pending(t)).toEqual([]);
      expect(readRetries(t.s.store)).toMatchObject([{ end: { outcome: "passed" } }]);
    },
  );

  it("once the remote is back, a retry alone frees the file, with no edit", SLOW, async () => {
    const t = await lostWithAsked();
    t.remote.down = false;
    t.remote.running = true;
    await t.s.scheduler.requestRetries();
    await t.s.quiet();
    expect(t.s.current(A)).toBe(true);
    expect(pending(t)).toEqual([]);
  });

  it(
    "leaves a file blocked for another runner failure blocked, and asks it nothing",
    SLOW,
    async () => {
      const t = side();
      await t.s.scheduler.start();
      await t.s.quiet();
      t.remote.broken.add(B);
      await t.s.edit("watch", "src/b.ts");
      await t.s.quiet();
      expect(t.reasonOf(B)).toContain(SYNTAX);
      const calls = t.remote.planningCalls;
      expect(await t.s.scheduler.requeueUnknown?.(isRemoteOutageReason)).toBe(0);
      await t.s.scheduler.requestRetries();
      await t.s.quiet();
      expect(t.remote.planningCalls).toBe(calls);
      expect(t.reasonOf(B)).toContain(SYNTAX);
      expect(t.s.current(B)).toBe(false);
    },
  );
});
