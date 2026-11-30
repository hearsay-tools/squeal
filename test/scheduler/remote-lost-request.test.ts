import { describe, expect, it } from "vitest";
import type { SyncState } from "../../src/cli/status-sync.js";
import { askNamedRunsTelling } from "../../src/cli/status-wait-ask-store.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { askNoResultRun, readRetries } from "../../src/core/retry/records.js";
import { isRemoteOutageReason } from "../../src/core/scheduler/outage-recovery.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import type {
  AbsolutePath,
  EpochMs,
  RevisionNumber,
  WorktreeId,
} from "../../src/core/types/common.js";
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
    /** One per runner retry: each asks the environment first (`fetchRunnerRetry`). */
    environmentCalls: 0,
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
            if (prop === "environment") remote.environmentCalls++;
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

/**
 * Review 0.1.674 B1: a named wait over the scheduler, as the daemon serves
 * it: its sync answers from `Scheduler.readers`, its promotion is
 * `Scheduler.promote`, and its asks tell `Scheduler.requestRetries`, as the
 * socket's `retry` does.
 */
async function namedWait(t: ReturnType<typeof side>, timeoutMs = 5_000) {
  const { scheduler, root } = t.s;
  const answer = await scheduler.readers?.([A as never], "wait");
  if (answer === undefined) throw new Error("no readers");
  const synced: SyncState = {
    state: "synced",
    revision: answer.revision as RevisionNumber,
    incarnation: null,
    readers: new Map(Object.entries(answer.readers ?? {})) as never,
  };
  const wait = await waitForNamed(root as AbsolutePath, [A], {
    timeoutMs,
    pollMs: 20,
    settleMs: 0,
    now: () => Date.now() as EpochMs,
    sync: () => ({ current: () => synced, stop: () => {} }),
    promote: (_root, files, within) => void scheduler.promote(files, within),
    ask: askNamedRunsTelling(() => scheduler.requestRetries()),
  });
  if (wait.outcome === "unavailable") throw new Error("unavailable");
  return { wait, text: namedText(wait, Date.now()) };
}

describe("a later named wait on a run a lost remote holds (review 0.1.674 B1)", SLOW, () => {
  it(
    "once the remote is back, the wait's join asks it, and the file gets its verdict",
    SLOW,
    async () => {
      const t = await lostWithAsked();
      await t.s.scheduler.requestRetries();
      await t.s.quiet();
      expect(pending(t)).toHaveLength(1);
      // The remote is back; nothing asks it until the wait does.
      t.remote.down = false;
      t.remote.running = true;
      const { wait, text } = await namedWait(t);
      expect(wait.outcome).toBe("settled");
      expect(t.s.current(A)).toBe(true);
      expect(pending(t)).toEqual([]);
      expect(text).not.toContain("pending");
    },
  );

  it(
    "while it stays down, each wait asks the remote exactly once and ends unknown, with no idle loop",
    SLOW,
    async () => {
      const t = await lostWithAsked();
      await t.s.scheduler.requestRetries();
      await t.s.quiet();
      const runs = runsOf(t, A);
      for (const n of [1, 2]) {
        const before = t.remote.environmentCalls;
        const started = Date.now();
        const { wait, text } = await namedWait(t);
        // One runner retry for this wait, then the wait ends: it does not wait out its bound.
        expect(t.remote.environmentCalls - before, `wait ${n}`).toBe(1);
        expect(Date.now() - started).toBeLessThan(4_000);
        expect(wait.files.map((f) => f.state)).toEqual(["unknown"]);
        expect(text).toContain(
          `Run held: ${A} has a run asked at its inputs before this wait; the request is stored, not started: ` +
            "the recorded remote outage holds it and no runner has queued it, so the file stays unknown; " +
            "the daemon asked the remote once more for this wait, and it is still lost.",
        );
        expect(text).not.toContain("pending");
        // Quiet: nothing asks the remote again on its own.
        const after = t.remote.environmentCalls;
        await t.s.quiet();
        expect(t.remote.environmentCalls).toBe(after);
      }
      expect(runsOf(t, A)).toBe(runs);
      expect(pending(t)).toHaveLength(1);
    },
  );
});
