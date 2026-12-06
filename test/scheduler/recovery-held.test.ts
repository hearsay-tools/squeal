import { describe, expect, it } from "vitest";
import { healsOnRecovery, notRunText } from "../../src/core/not-run.js";
import { SLOW } from "./cleanup.js";
import {
  A,
  B,
  deferred,
  lostReason,
  lostThenBack,
  pending,
  until,
  within,
} from "./recovery-fixture.js";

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
