import { describe, expect, it } from "vitest";
import { claimSlot } from "../../../src/core/runner-host/remote/slot-lease.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../../src/core/types/common.js";
import type { ExecBeginOutcome } from "../../../src/core/types/daemon.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { execMachine } from "./exec-fixture.js";

/*
 * Row 030-03 (spec 030 D2.2, D30.3 of 026): `squeal exec` on a stacked
 * entry. Its begin walks a dormant stack once and never waits for a lease:
 * under `whenFull: "wait"` a full pool is passed for the next one, and a
 * stack with none free refuses at once. `remote.allowed: false` binds the
 * stack's `local` pool, so the command runs here.
 */

/** A stack of `order` over pools `full` (capped at 1), `next` (both the `command` machine) and `local`. */
const stackOf =
  (order: readonly string[], whenFull: string) => (provider: object, key: string) => ({
    pools: {
      full: { ...provider, maxLeases: 1 },
      next: provider,
      local: { provider: "local" },
    },
    repositories: { [key]: { stack: order, start: "on-demand", whenFull } },
  });

/** `full`'s one slot, held by another worktree's live daemon. */
async function fillPool(env: NodeJS.ProcessEnv): Promise<void> {
  const claim = await claimSlot(
    {
      pool: "full",
      repositoryKey: "other",
      worktreeId: "other" as WorktreeId,
      worktreeRoot: "/other" as AbsolutePath,
    },
    { env, at: Date.now() as EpochMs, daemonLive: () => "alive", maxLeases: () => 1 },
  );
  expect(claim.kind).toBe("held");
}

describe("squeal exec over a pool stack (row 030-03)", () => {
  it("passes a full pool under whenFull wait and runs on the next one", async () => {
    const m = execMachine({}, { stack: stackOf(["full", "next"], "wait") });
    await fillPool(m.env);
    const begun = Date.now();
    const outcome = (await m.remote.execBegin?.("t1")) as ExecBeginOutcome;
    expect(outcome).toMatchObject({ placement: "remote", pool: "next", machineId: "cmd:lan" });
    expect(Date.now() - begun).toBeLessThan(10_000);
    expect(await m.remote.execEnd?.("t1")).toEqual({ kind: "swept", deleted: 0 });
  });

  it("refuses at once when every pool is full under whenFull wait", async () => {
    const m = execMachine({}, { stack: stackOf(["full"], "wait") });
    await fillPool(m.env);
    const begun = Date.now();
    const outcome = (await m.remote.execBegin?.("t1")) as ExecBeginOutcome;
    expect(Date.now() - begun).toBeLessThan(5_000);
    expect(outcome.placement).toBe("refused");
    expect(outcome.placement === "refused" && outcome.reason).toMatch(/full 1\/1/);
    expect(m.calls()).toEqual([]);
  });

  it("answers local under remote.allowed: false, its stack bound to its local pool", async () => {
    const policy = { ...DEFAULT_POLICY, remote: { ...DEFAULT_POLICY.remote, allowed: false } };
    const m = execMachine({}, { policy, stack: stackOf(["next", "local"], "not-run") });
    const outcome = (await m.remote.execBegin?.("t1")) as ExecBeginOutcome;
    expect(outcome).toEqual({ placement: "local", reason: "pool local is this machine" });
    expect(m.calls()).toEqual([]);
  });
});
