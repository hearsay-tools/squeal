import { describe, expect, it } from "vitest";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { askNamedRunsTelling } from "../../src/cli/status-wait-ask-store.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { healsOnRecovery } from "../../src/core/not-run.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../src/core/types/common.js";
import { SLOW } from "./cleanup.js";
import {
  A,
  deferred,
  lostThenBack,
  pending,
  type RecoverySide,
  until,
  within,
} from "./recovery-fixture.js";

/*
 * Row 026-108 R2 (review 0.1.761, B2): a named wait whose file a remote
 * outage holds stops holding for it once nothing can give it a verdict
 * (S3). Five seconds without the daemon stamping the request is no such
 * proof: a recovery planning outside the lock (S4), or the wait's own
 * request queued behind runner work, is live work on it. The daemon
 * records that work while it runs; the wait keeps waiting through it, at
 * the production window (`OUTAGE_ACK_MS`).
 */

const TAIL = "background and edit runs of vitest; planning remote; environment match-local";
const AWAKE = `agent37: awake; ${TAIL}`;
const DOWN = `agent37: unreachable (the host ended); ${TAIL}`;

/** A 15 s named wait on A, its ask told to the scheduler as the daemon's `retry` would be. */
function waitOn(t: RecoverySide) {
  const { s } = t;
  const revision = s.store.revisions.latest(s.worktreeId as WorktreeId)?.number;
  const synced = (): SyncState => ({
    state: "synced",
    revision: revision as never,
    incarnation: null,
  });
  const tell = async () => {
    // The daemon answers a `retry` at once and takes it after (`send`).
    void s.scheduler.requestRetries().catch(() => {});
  };
  let ended: string | null = null;
  const started = Date.now();
  const done = waitForNamed(s.root as AbsolutePath, [A], {
    timeoutMs: 15_000,
    pollMs: 20,
    settleMs: 0,
    now: () => Date.now() as EpochMs,
    sync: (): DaemonSync => ({ current: synced, stop: () => {} }),
    ask: askNamedRunsTelling(tell),
  }).then((end) => {
    ended = `${end.outcome} at ${Date.now() - started} ms`;
    return end;
  });
  return { done, ended: () => ended };
}

/** Waits `ms` of wall clock. */
const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

describe(
  "a named wait while work on its outage-held request is live (row 026-108 R2)",
  SLOW,
  () => {
    it("keeps waiting while a recovery's planning is held past the ack window", SLOW, async () => {
      const t = await lostThenBack();
      const { s, remote } = t;
      writeRemoteSummary(s.store, s.worktreeId as never, AWAKE);
      const gate = deferred();
      remote.down = false;
      remote.running = true;
      remote.hold = gate.promise;
      const recovery = s.scheduler.requeueUnknown?.(healsOnRecovery) ?? Promise.resolve(0);
      await until(() => remote.held > 0);
      const wait = waitOn(t);
      await sleep(5_500);
      expect(wait.ended()).toBeNull();
      expect(remote.held).toBeGreaterThan(0);
      remote.hold = null;
      gate.resolve();
      await recovery;
      const end = await within(wait.done, 10_000);
      expect(end).not.toBe("late");
      expect(s.current(A)).toBe(true);
      expect(pending(t)).toEqual([]);
    });

    it(
      "keeps waiting while the summary names the remote unreachable and its planning waits",
      SLOW,
      async () => {
        // One lane connecting beside an unreachable sibling: the summary names the sibling.
        const t = await lostThenBack();
        const { s, remote } = t;
        writeRemoteSummary(s.store, s.worktreeId as never, DOWN);
        const gate = deferred();
        remote.down = false;
        remote.running = true;
        remote.hold = gate.promise;
        const wait = waitOn(t);
        // The wait's own request reaches the remote; its planning waits for the connect.
        await until(() => remote.held > 0);
        await sleep(5_500);
        expect(wait.ended()).toBeNull();
        remote.hold = null;
        gate.resolve();
        expect(await within(wait.done, 10_000)).not.toBe("late");
        expect(s.current(A)).toBe(true);
      },
    );

    it(
      "keeps waiting while its request is queued behind a busy scheduler's runner work",
      SLOW,
      async () => {
        const t = await lostThenBack();
        const { s, remote } = t;
        writeRemoteSummary(s.store, s.worktreeId as never, AWAKE);
        remote.down = false;
        remote.running = true;
        // An edit's refinement holds the runner work at its first call.
        const busy = deferred();
        remote.invalidateHold = busy.promise;
        await s.edit("watch", "src/b.ts");
        const wait = waitOn(t);
        await sleep(5_500);
        expect(wait.ended()).toBeNull();
        remote.invalidateHold = null;
        busy.resolve();
        expect(await within(wait.done, 10_000)).not.toBe("late");
        expect(s.current(A)).toBe(true);
      },
    );

    it("keeps waiting while the file's run is held in a long tier", SLOW, async () => {
      const t = await lostThenBack();
      const { s, remote } = t;
      writeRemoteSummary(s.store, s.worktreeId as never, AWAKE);
      remote.down = false;
      remote.running = true;
      s.runner.hold();
      const wait = waitOn(t);
      await until(() => s.runner.active > 0);
      await sleep(5_500);
      expect(wait.ended()).toBeNull();
      s.runner.release();
      expect(await within(wait.done, 10_000)).not.toBe("late");
      expect(s.current(A)).toBe(true);
    });

    it(
      "ends UNKNOWN with the retry command once its request's attempt is refused",
      SLOW,
      async () => {
        const t = await lostThenBack();
        const { s } = t;
        // The remote is still lost: the wait's request asks it once more, and it refuses.
        writeRemoteSummary(s.store, s.worktreeId as never, DOWN);
        const started = Date.now();
        const end = await within(waitOn(t).done, 14_000);
        if (end === "late" || end.outcome === "unavailable")
          throw new Error(`wait: ${String(end)}`);
        expect(end.outcome).toBe("settled");
        expect(Date.now() - started).toBeLessThan(14_000);
        expect(end.files.map((f) => f.state)).toEqual(["unknown"]);
        const text = namedText(end, Date.now() as EpochMs);
        expect(text).toContain(
          "the daemon asked the remote once more for this wait, and it is still lost",
        );
        expect(text).toContain(`\`squeal retry ${A}\``);
        expect(pending(t)).toHaveLength(1);
      },
    );
  },
);
