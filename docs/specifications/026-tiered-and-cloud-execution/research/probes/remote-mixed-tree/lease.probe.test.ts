import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished, vi } from "vitest";
import { daemonLiveness } from "../../../../../../src/core/presence/heartbeat.js";
import { leaseExpired, pickForClaim } from "../../../../../../src/core/runner-host/remote/lease.js";
import { changeMachinesSoon, readMachines } from "../../../../../../src/core/runner-host/remote/machines-store.js";
import { type MachineRecord, machineTemplate } from "../../../../../../src/core/runner-host/remote/provider.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../../../../../src/core/types/common.js";
import { until } from "../../../../../../test/runner-host/remote/lane-fixture.js";
import { resetCloud } from "../../../../../../test/runner-host/remote/share-fixture.js";

/*
 * Throwaway probe (research remote-mixed-tree-failures.md).
 * E1: a live daemon whose store heartbeat is 14.5 s late (interval 5 s, as
 * worktree 0b48821d's daemon at 2026-12-01T11:37:15Z) counts as absent, so
 * its machine lease expires at once and another worktree's claim takes it.
 * E2: the holder, told its lease was taken while a lane has a run in flight,
 * closes nothing, and nothing closes it later: its lanes keep the machine.
 */

vi.mock("../../../../../../src/core/runner-host/remote/providers/index.js", async () => {
  const { fakeProviderOf } = await import("../../../../../../test/runner-host/remote/share-fixture.js");
  return { providerOf: fakeProviderOf, PROVIDER_KINDS: ["command", "ssh"] };
});
const { shareMachine } = await import("../../../../../../src/core/runner-host/remote/machine-share.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-probe-mixed-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
const REPO = "git@example.test:team/repo.git";

describe("E1: a late heartbeat makes a live daemon's lease free", () => {
  it("counts a daemon 14.5 s past its last heartbeat as down, so its lease is expired at once", () => {
    const now = 1_796_125_035_875 as EpochMs; // 11:37:15.875Z
    const record = {
      socketPath: "/run/x.sock" as AbsolutePath,
      startedAt: (now - 3_600_000) as EpochMs,
      heartbeatAt: (now - 14_500) as EpochMs,
      heartbeatIntervalMs: 5_000,
      squealVersion: "0.1.706",
    };
    expect(daemonLiveness(record, now).state).toBe("down");
    expect(daemonLiveness({ ...record, heartbeatAt: (now - 9_000) as EpochMs }, now).state).toBe("alive");
    const lease = {
      worktreeId: "ecf0370e7e0d8c36" as WorktreeId,
      worktreeRoot: "/w/0b48821d" as AbsolutePath,
      scope: "here",
      leaseSeenAt: (now - 20_000) as EpochMs, // renewed 20 s ago: far inside the 10 min TTL
    };
    // recordedDaemonLiveness answers "absent" for a daemon whose heartbeat is not fresh.
    expect(leaseExpired(lease, { now, here: "here", daemonLive: () => "absent" })).toBe(true);
    expect(leaseExpired(lease, { now, here: "here", daemonLive: () => "alive" })).toBe(false);
    const machine: MachineRecord = {
      provider: "agent37",
      id: "agent37:eu:vm:exm3lumgsj",
      worktreeId: lease.worktreeId,
      worktreeRoot: lease.worktreeRoot,
      repositoryKey: REPO,
      destination: "node@exm3lumgsj",
      sshArgs: [],
      places: { node: "node", cache: ".cache" },
      capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: false },
      status: "awake",
      createdAt: now - 600_000,
      lastUsedAt: now - 1_000,
      template: "t",
      lastWorktreeId: lease.worktreeId,
      lease,
    } as MachineRecord;
    const other = { provider: "agent37", repositoryKey: REPO, template: "t", worktreeId: "ec60106087ae1d06" as WorktreeId, worktreeRoot: "/w/64a131aa" as AbsolutePath, scope: "here" };
    expect(pickForClaim([machine], other, { now, here: "here", daemonLive: () => "absent" })?.id).toBe(machine.id);
    expect(pickForClaim([machine], other, { now, here: "here", daemonLive: () => "alive" })).toBeUndefined();
  });
});

describe("E2: the holder keeps the machine after its lease was taken", () => {
  it("closes no lane while one is busy, and never tries again", async () => {
    const dir = mkdtempSync(join(scratch, "w-"));
    const env = { XDG_STATE_HOME: join(dir, "state"), HOME: dir, PATH: process.env.PATH };
    resetCloud((id) => readMachines(env).machines.find((m) => m.id === id)?.lease?.worktreeId ?? null);
    const root = join(dir, "a") as AbsolutePath;
    mkdirSync(root, { recursive: true });
    const logs: string[] = [];
    const share = shareMachine({
      lane: {
        provider: "command", providerConfig: {}, runners: ["vitest"], lanes: ["background"],
        planning: "local", coverage: "off", environmentMode: "match-local",
        diskCheck: { enabled: false, maxWriteMs: 10, onSlowDisk: "warn" },
        whenLost: "not-run", node: "node", cache: ".cache", idleSleepMinutes: 0,
      },
      request: {
        repositoryKey: REPO, worktreeId: "a" as WorktreeId, worktreeRoot: root,
        commonDir: join(root, ".git") as AbsolutePath, remoteUrls: [], nodeVersion: "v24.0.0",
        log: (line) => logs.push(line), env,
      },
      env,
      daemonLive: () => "unknown",
      idleReleased: () => {},
      heartbeatMs: 40,
    });
    onTestFinished(() => share.release());
    let busy: string | null = "a remote run in flight";
    const sleeps: number[] = [];
    share.join({ busy: () => busy, sleep: async (inner) => { sleeps.push(Date.now()); await inner(); return "slept"; } });
    await share.reach();
    const id = share.current()?.id as string;
    // Another worktree takes the lease (as worktree 64a131aa's claim did at 11:37:16Z).
    await changeMachinesSoon(env, (machines) => machines.map((m) => m.id === id
      ? { ...m, lease: { worktreeId: "x" as WorktreeId, worktreeRoot: join(dir, "x") as AbsolutePath, scope: "", leaseSeenAt: Date.now() } }
      : m));
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    // The run ends; wait many heartbeats.
    busy = null;
    await new Promise((r) => setTimeout(r, 600));
    console.log("E2 logs:", JSON.stringify(logs, null, 1), "lane sleeps:", sleeps.length);
    expect(sleeps).toEqual([]); // the lane's channel was never closed
    expect(share.current()?.id).toBe(id); // the share still names the machine whose lease is another's
    expect(readMachines(env).machines.find((m) => m.id === id)?.lease?.worktreeId).toBe("x");
  });
});
