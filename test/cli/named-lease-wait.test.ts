import { describe, expect, it } from "vitest";
import { printNamed } from "../../src/cli/named-print.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import { A, NOW, repoWith } from "./status-wait-fixture.js";

/*
 * Spec 026 D21.4, D29.2 (row 026-70, found by row 026-68 under a real
 * daemon): a listed worktree of a stack whose edit queued a test file while
 * the stack waits for a lease, or is bound to no pool under `whenFull:
 * "not-run"`. Nothing runs the file until a lease is claimed (or the next
 * code edit or `squeal run`), so a named wait answers at once with no
 * verdict, exit 3, and its Pending line names that holder, never "nothing
 * recorded holds it". Before the repair it held to its deadline.
 */

const WAITING = "stack dormant: waiting for lease: local 1/1";
const NO_POOL =
  'stack dormant: no pool free (local full 1/1); not run until the next code edit or squeal run (whenFull "not-run")';

/** A listed worktree at revision 4 whose edit queued `A`, its stack's summary `summary`. */
function queued(summary: string | null) {
  const made = repoWith([A]);
  const id = made.repo.mainId;
  recordRefinedApplied(made.store, id, 4);
  if (summary !== null) writeRemoteSummary(made.store, id, summary);
  return made.repo.main;
}

/** A daemon whose pass is stored at revision 4. */
const synced = (): DaemonSync => ({
  current: (): SyncState => ({ state: "synced", revision: 4 as RevisionNumber, incarnation: null }),
  stop: () => {},
});

async function named(root: string, timeoutMs: number) {
  const started = performance.now();
  const read = waitForNamed(root as never, [A], {
    timeoutMs,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync: synced,
    ask: async () => [],
  });
  let out = "";
  const io = { stdout: (t: string) => (out += t), stderr: () => {}, env: {} };
  const code = await printNamed(read, { json: false }, io, () => NOW);
  return { code, out, ms: performance.now() - started };
}

describe("a named wait over a listed stack bound to no pool (spec 026 D21.4, D29.2)", () => {
  it.each([
    [
      "waiting for a lease",
      WAITING,
      "the remote is dormant, waiting for a lease (local 1/1); it runs once a lease is claimed",
    ],
    [
      'bound to no pool (whenFull "not-run")',
      NO_POOL,
      "no pool is free (local full 1/1); it is not run until the next code edit or squeal run",
    ],
  ])("%s: answers at once, exit 3, naming what holds the file", async (_, summary, why) => {
    const { code, out, ms } = await named(queued(summary), 20_000);
    expect(ms, "no hold to the deadline").toBeLessThan(10_000);
    expect(code).toBe(3);
    expect(out).toContain(why);
    expect(out).not.toContain("nothing recorded holds");
    expect(out).not.toContain("the deadline passed");
    expect(out).toContain(`Pending (1):\n  1 queued, not started: ${why}: ${A}\n`);
    expect(out, "waiting again answers at once too").not.toContain("wait again");
  });

  it("a queued file of a worktree with no such stack still holds the wait to its deadline", async () => {
    const { code, out } = await named(queued(null), 300);
    expect(code).toBe(3);
    expect(out).toContain("the deadline passed");
  });
});
