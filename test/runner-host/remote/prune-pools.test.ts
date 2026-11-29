import { writeFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../src/core/runner-host/remote/presence.js";
import type {
  MachineLease,
  MachineRecord,
  RemoteMachineProvider,
} from "../../../src/core/runner-host/remote/provider.js";
import { pruneRemovedWorktrees } from "../../../src/core/runner-host/remote/prune.js";
import type { PruneCause } from "../../../src/core/runner-host/remote/prune-unused.js";
import { remoteSettingsPath } from "../../../src/core/runner-host/remote/settings.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { pruneUser } from "./prune-fakes.js";

/*
 * Row 026-53 (spec 026 D19.8, D23.3): the prune reads each record's
 * configuration through `laneOfRecord`: a machine of a named pool goes by
 * that pool's `keep` and is released with its `providerConfig`; a legacy
 * machine under a repository now stacked goes by the first pool of its
 * provider; an orphan is kept and named. Slot records go before the
 * machine path: expired ones are removed with no provider call, held ones
 * kept. A `command` machine that sleeps on idle is shareable here.
 */

const MINUTE = 60_000;
const SHARED: Partial<MachineRecord> = {
  capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
  template: "t",
  lease: null,
  status: "detached",
};
const unleased = (minutesAgo: number, pool?: string): Partial<MachineRecord> => ({
  ...SHARED,
  scope: machineScope(),
  lastUsedAt: Date.now() - minutesAgo * MINUTE,
  detachedAt: Date.now() - minutesAgo * MINUTE,
  ...(pool === undefined ? {} : { pool }),
});
const ids = (env: NodeJS.ProcessEnv) => readMachines(env).machines.map((m) => m.id);
const config = (name: string) => ({ acquire: [name], release: [name] });
const configOf = (name: string) => expect.objectContaining(config(name));

/** A user of `pruneUser` whose `remote.json` is `settings`, and the configs each reattach got. */
function pooledUser(settings: unknown) {
  const u = pruneUser();
  writeFileSync(remoteSettingsPath(u.env), JSON.stringify(settings));
  const configs: [string, unknown][] = [];
  const base = u.providerOf("command") as RemoteMachineProvider;
  const provider: RemoteMachineProvider = {
    ...base,
    reattach: (record, providerConfig, env) => {
      configs.push([record.id, providerConfig]);
      return base.reattach(record, providerConfig, env);
    },
  };
  const calls: string[] = [];
  const providerOf = (kind: string) => {
    calls.push(kind);
    return kind === "command" ? provider : null;
  };
  return { ...u, configs, calls, providerOf };
}

const prune = (u: ReturnType<typeof pooledUser>, dryRun = false) =>
  pruneRemovedWorktrees({
    env: u.env,
    providerOf: u.providerOf,
    scope: machineScope(),
    daemonLive: () => "unknown",
    dryRun,
  });

const causes = (outcomes: readonly { kind: string; record: MachineRecord }[]) =>
  outcomes.map((o) => [o.kind, o.record.id, (o as { cause?: PruneCause }).cause?.kind]);

describe("the prune by pool (row 026-53, D19.8)", () => {
  it("keeps two pools of one provider, repository and template to their own keep", async () => {
    const u = pooledUser({
      pools: {
        a: { provider: "command", providerConfig: config("a"), keep: 0 },
        b: { provider: "command", providerConfig: config("b"), keep: 2 },
      },
      repositories: { "/repo": { stack: ["a", "b"] } },
    });
    u.track({ id: "cmd:a1", ...unleased(5, "a") });
    u.track({ id: "cmd:b1", ...unleased(5, "b") });
    u.track({ id: "cmd:b2", ...unleased(9, "b") });
    const result = await prune(u);
    expect(causes(result.outcomes)).toEqual([["released", "cmd:a1", "evicted"]]);
    expect(u.configs).toEqual([["cmd:a1", configOf("a")]]);
    expect(ids(u.env)).toEqual(["cmd:b1", "cmd:b2"]);
  });

  it("prunes a legacy machine under a now-stacked repository by the first pool of its provider", async () => {
    const u = pooledUser({
      pools: {
        here: { provider: "local" },
        lan: { target: "box", keep: 3 },
        cmd: { provider: "command", providerConfig: config("cmd"), keepHours: 1 },
      },
      repositories: { "/repo": { stack: ["here", "lan", "cmd"] } },
    });
    u.track({ id: "cmd:legacy", ...unleased(90) });
    const result = await prune(u);
    expect(result.outcomes).toMatchObject([
      { kind: "released", cause: { kind: "evicted", why: "age", keepHours: 1 } },
    ]);
    expect(u.configs).toEqual([["cmd:legacy", configOf("cmd")]]);
  });

  it("keeps and names an orphan whose pool is gone, or is of another provider now", async () => {
    const u = pooledUser({
      pools: { ssh: { target: "box" } },
      repositories: { "/repo": { stack: ["ssh"] } },
    });
    u.track({ id: "cmd:gone-pool", ...unleased(9_000, "vanished") });
    u.track({ id: "cmd:moved", ...unleased(9_000, "ssh"), worktreeRoot: u.gone() as AbsolutePath });
    const result = await prune(u);
    expect(result.outcomes).toEqual([
      expect.objectContaining({
        kind: "kept",
        reason: 'orphaned: remote.json has no pool "vanished" of its provider',
      }),
      expect.objectContaining({
        kind: "kept",
        reason: 'orphaned: remote.json has no pool "ssh" of its provider',
      }),
    ]);
    expect(u.configs).toEqual([]);
    expect(ids(u.env)).toEqual(["cmd:gone-pool", "cmd:moved"]);
  });
});

const slotLease = (minutesAgo: number, root: string): MachineLease => ({
  worktreeId: "holder" as WorktreeId,
  worktreeRoot: root as AbsolutePath,
  scope: machineScope(),
  leaseSeenAt: Date.now() - minutesAgo * MINUTE,
});

/** A slot record of pool `local`, as `claimSlot` writes it. */
const slot = (index: number, lease: MachineLease | null): Partial<MachineRecord> => ({
  provider: "slot",
  id: `slot:local:${index}`,
  pool: "local",
  slotIndex: index,
  status: "awake",
  worktreeId: `holder-${index}` as WorktreeId,
  worktreeRoot: (lease?.worktreeRoot ?? "/w") as AbsolutePath,
  scope: machineScope(),
  lease,
  destination: "",
  template: "",
});

describe("slot records in the prune (row 026-53, D19.4, D23.3)", () => {
  const settings = {
    pools: { local: { provider: "local", maxLeases: 3 } },
    repositories: { "/repo": { stack: ["local"] } },
  };

  it("removes an expired slot and a removed worktree's, keeps a held one, and calls no provider", async () => {
    const u = pooledUser(settings);
    u.track(slot(0, slotLease(20, u.live)));
    u.track(slot(1, slotLease(1, u.live)));
    u.track(slot(2, slotLease(1, u.gone())));
    const result = await pruneRemovedWorktrees({
      env: u.env,
      providerOf: u.providerOf,
      scope: machineScope(),
      // The live worktree's daemon cannot be read: its slots go by the heartbeat's age.
      daemonLive: (root) => (root === u.live ? "unknown" : "absent"),
    });
    expect(causes(result.outcomes)).toEqual([
      ["released", "slot:local:0", "slot-expired"],
      ["released", "slot:local:2", "slot-expired"],
    ]);
    expect(result).toMatchObject({ slots: 2, gone: 0, unused: 0 });
    expect(ids(u.env)).toEqual(["slot:local:1"]);
    expect(u.calls).toEqual([]);
  });

  it("names the expired slot in a dry run and removes nothing", async () => {
    const u = pooledUser(settings);
    u.track(slot(0, slotLease(20, u.live)));
    const result = await prune(u, true);
    expect(causes(result.outcomes)).toEqual([["would-release", "slot:local:0", "slot-expired"]]);
    expect(ids(u.env)).toEqual(["slot:local:0"]);
  });

  it("keeps a slot whose holder heartbeated after the prune read it", async () => {
    const u = pooledUser(settings);
    u.track(slot(0, slotLease(20, u.live)));
    const result = await pruneRemovedWorktrees({
      env: u.env,
      providerOf: u.providerOf,
      daemonLive: () => {
        // Read during the prune's choice: the holder renews before the edit.
        const [record] = readMachines(u.env).machines;
        if (
          record?.lease?.leaseSeenAt !== undefined &&
          record.lease.leaseSeenAt < Date.now() - MINUTE
        ) {
          u.track({ ...record, lease: slotLease(0, u.live) });
        }
        return "unknown";
      },
      scope: machineScope(),
    });
    expect(result.outcomes).toEqual([]);
    expect(ids(u.env)).toEqual(["slot:local:0"]);
  });
});
