import { describe, expect, it } from "vitest";
import { claimLease } from "../../../src/core/runner-host/remote/lease.js";
import { claimForDelete } from "../../../src/core/runner-host/remote/machine-claim.js";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../src/core/runner-host/remote/presence.js";
import type { MachineLease, MachineRecord } from "../../../src/core/runner-host/remote/provider.js";
import { pruneRemovedWorktrees } from "../../../src/core/runner-host/remote/prune.js";
import type { PruneCause } from "../../../src/core/runner-host/remote/prune-unused.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { pruneUser } from "./prune-fakes.js";

/*
 * Row 026-45 (spec 026 D15.7, D15.8): the prune judges a shareable
 * machine (a `command` one that sleeps on idle here) by its group's keep
 * cap: it drops expired leases, releases (`unused`) the unleased ones over
 * `keep` or past `keepHours`, a removed worktree's first, and finishes a
 * `deleting` one. A removed worktree alone releases nothing.
 */

const MINUTE = 60_000;
const SHARED: Partial<MachineRecord> = {
  capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
  template: "t",
  lease: null,
};
const ids = (env: NodeJS.ProcessEnv) => readMachines(env).machines.map((m) => m.id);
const unleased = (minutesAgo: number): Partial<MachineRecord> => ({
  ...SHARED,
  status: "detached",
  scope: machineScope(),
  lastUsedAt: Date.now() - minutesAgo * MINUTE,
  detachedAt: Date.now() - minutesAgo * MINUTE,
});
const lease = (minutesAgo: number, scope: string, root = "/w/holder"): MachineLease => ({
  worktreeId: "holder" as WorktreeId,
  worktreeRoot: root as AbsolutePath,
  scope,
  leaseSeenAt: Date.now() - minutesAgo * MINUTE,
});

describe("the keep cap in the prune (row 026-45, D15.7)", () => {
  it("keeps one of three unleased machines: releases the removed worktree's first, then the oldest", async () => {
    const u = pruneUser();
    u.track({ id: "cmd:newest", ...unleased(1) });
    u.track({ id: "cmd:oldest", ...unleased(90) });
    u.track({ id: "cmd:gone", ...unleased(5), worktreeRoot: u.gone() as AbsolutePath });
    u.track({ id: "cmd:other-template", ...unleased(300), template: "u" });
    const result = await pruneRemovedWorktrees({
      env: u.env,
      providerOf: u.providerOf,
      scope: machineScope(),
      daemonLive: () => "absent",
    });
    expect(result).toMatchObject({ gone: 0, unused: 2, evicted: 2, aborted: false });
    expect(
      result.outcomes.map((o) => [o.kind, o.record.id, (o as { cause: PruneCause }).cause]),
    ).toEqual([
      [
        "released",
        "cmd:gone",
        expect.objectContaining({ kind: "evicted", why: "keep", gone: true, keep: 1 }),
      ],
      [
        "released",
        "cmd:oldest",
        expect.objectContaining({ kind: "evicted", why: "keep", gone: false }),
      ],
    ]);
    expect(u.released).toEqual([
      ["cmd:gone", "unused"],
      ["cmd:oldest", "unused"],
    ]);
    expect(ids(u.env)).toEqual(["cmd:newest", "cmd:other-template"]);
  });

  it("releases nothing for a removed worktree alone, under keep", async () => {
    const u = pruneUser();
    u.track({ id: "cmd:gone", ...unleased(5), worktreeRoot: u.gone() as AbsolutePath });
    const result = await pruneRemovedWorktrees({ env: u.env, providerOf: u.providerOf });
    expect(result).toMatchObject({ gone: 0, unused: 0, evicted: 0, outcomes: [] });
    expect(ids(u.env)).toEqual(["cmd:gone"]);
  });

  it("keep 0 releases every unleased one; a leased one stays", async () => {
    const u = pruneUser(() => "ok", { keep: 0 });
    u.track({ id: "cmd:a", ...unleased(1) });
    u.track({ id: "cmd:b", ...unleased(2) });
    u.track({ id: "cmd:held", ...SHARED, status: "awake", lease: lease(1, "far mnt:[1]") });
    await pruneRemovedWorktrees({ env: u.env, providerOf: u.providerOf });
    expect(u.released.map(([id]) => id).sort()).toEqual(["cmd:a", "cmd:b"]);
    expect(ids(u.env)).toEqual(["cmd:held"]);
  });

  for (const key of ["keepHours", "deleteUnusedHours"] as const) {
    it(`releases one unleased past ${key} though under keep; 0 never by age`, async () => {
      const u = pruneUser(() => "ok", { keep: 5, [key]: 2 });
      u.track({ id: "cmd:3h", ...unleased(3 * 60) });
      u.track({ id: "cmd:1h", ...unleased(60) });
      const result = await pruneRemovedWorktrees({ env: u.env, providerOf: u.providerOf });
      expect(result.outcomes).toMatchObject([
        { kind: "released", record: { id: "cmd:3h" }, cause: { kind: "evicted", why: "age" } },
      ]);
      const never = pruneUser(() => "ok", { keep: 5, [key]: 0 });
      never.track({ id: "cmd:year", ...unleased(365 * 24 * 60) });
      await pruneRemovedWorktrees({ env: never.env, providerOf: never.providerOf });
      expect(ids(never.env)).toEqual(["cmd:year"]);
    });
  }

  it("--dry-run names what it would release and writes nothing", async () => {
    const u = pruneUser(() => "ok", { keep: 0 });
    u.track({ id: "cmd:a", ...unleased(1) });
    u.track({ id: "cmd:stale", ...SHARED, status: "awake", lease: lease(30, "far mnt:[1]") });
    const before = readMachines(u.env).machines;
    const result = await pruneRemovedWorktrees({
      env: u.env,
      providerOf: u.providerOf,
      dryRun: true,
    });
    expect(result.outcomes.map((o) => [o.kind, o.record.id])).toEqual([
      ["would-release", "cmd:a"],
      ["would-release", "cmd:stale"],
    ]);
    expect(u.released).toEqual([]);
    expect(readMachines(u.env).machines).toEqual(before);
  });
});

describe("leases and unfinished deletes in the prune (row 026-45, D15.8)", () => {
  it("drops an expired lease, keeps a fresh one of another scope, and keeps the machine under keep", async () => {
    const u = pruneUser(() => "ok", { keep: 5 });
    u.track({ id: "cmd:stale", ...SHARED, status: "awake", lease: lease(11, "far mnt:[1]") });
    u.track({ id: "cmd:fresh", ...SHARED, status: "awake", lease: lease(9, "far mnt:[1]") });
    u.track({
      id: "cmd:absent",
      ...SHARED,
      status: "awake",
      scope: machineScope(),
      lease: lease(1, machineScope(), "/w/crashed"),
    });
    const result = await pruneRemovedWorktrees({
      env: u.env,
      providerOf: u.providerOf,
      daemonLive: (root) => (root === "/w/crashed" ? "absent" : "unknown"),
    });
    expect(result.outcomes).toEqual([]);
    const leases = readMachines(u.env).machines.map((m) => [m.id, m.lease?.scope ?? null]);
    expect(leases).toEqual([
      ["cmd:stale", null],
      ["cmd:fresh", "far mnt:[1]"],
      ["cmd:absent", null],
    ]);
  });

  it("finishes a machine left deleting, whatever its worktree", async () => {
    const u = pruneUser();
    u.track({ id: "cmd:left", ...unleased(1), status: "deleting" });
    const result = await pruneRemovedWorktrees({ env: u.env, providerOf: u.providerOf });
    expect(result.outcomes).toMatchObject([
      { kind: "released", record: { id: "cmd:left" }, cause: { kind: "unfinished" } },
    ]);
    expect(ids(u.env)).toEqual([]);
  });

  it("claims an evicted machine only while it is unchanged and unleased (026-43's compare and swap)", async () => {
    const u = pruneUser();
    u.track({ id: "cmd:a", ...unleased(10), worktreeId: "w-a" as WorktreeId });
    const [seen] = readMachines(u.env).machines;
    const record = seen as MachineRecord;
    const cause: PruneCause = {
      kind: "evicted",
      why: "keep",
      idleMs: 10 * MINUTE,
      gone: false,
      keep: 0,
      keepHours: 8,
    };
    const options = {
      env: u.env,
      scope: undefined,
      signal: undefined,
      context: {
        now: Date.now(),
        settings: {
          path: "/r" as AbsolutePath,
          repositories: {},
          pools: {},
          stacks: {},
          problems: [],
        },
        here: machineScope(),
        automatic: false,
        daemonLive: () => "unknown" as const,
      },
    };
    // A claimant leased it meanwhile, as another worktree: it is the same machine, kept.
    await claimLease(
      {
        provider: "command",
        repositoryKey: "/repo",
        template: "t",
        worktreeId: "w-b" as WorktreeId,
        worktreeRoot: "/w/b" as AbsolutePath,
      },
      { env: u.env, at: Date.now(), daemonLive: () => "unknown" },
    );
    expect(await claimForDelete(record, cause, options)).toBe("it was used again");
    expect(readMachines(u.env).machines[0]?.status).toBe("awake");
  });
});

describe("a shareable machine the prune does not cap", () => {
  it("is left alone when remote.json names no lane of its provider", async () => {
    const u = pruneUser();
    u.track({ id: "cmd:lost", ...unleased(1), repositoryKey: "/nope" });
    u.track({ id: "cmd:lost-2", ...unleased(2), repositoryKey: "/nope" });
    const result = await pruneRemovedWorktrees({ env: u.env, providerOf: u.providerOf });
    expect(result.outcomes).toEqual([]);
    expect(ids(u.env)).toHaveLength(2);
  });
});
