import { mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  machinesPath,
  readMachines,
  recordMachine,
} from "../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../src/core/runner-host/remote/presence.js";
import { type MachineRecord, recordOf } from "../../../src/core/runner-host/remote/provider.js";
import { claimSlot, isSlot } from "../../../src/core/runner-host/remote/slot-lease.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import {
  type Clock670,
  evictions,
  isMachineRecord,
  pickForClaim,
  type Record670,
  readMachines670,
  shareable,
  write670,
} from "./registry-0.1.670.js";

/*
 * Spec 026 D19.1, D19.9 (row 026-50, review c67b5ab8 B1): a 0.1.670
 * daemon and a newer one share `remote-machines.json`. The 0.1.670 side
 * is the frozen copy in `registry-0.1.670.ts`: every record the newer
 * Squeal writes passes its check, survives its whole-file rewrite, and a
 * slot is never a machine it claims or evicts.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-registry-compat-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const MINUTE = 60_000;
const NOW = Date.UTC(2026, 10, 29, 12);
const HERE = machineScope();
let n = 0;

function fresh(): NodeJS.ProcessEnv {
  const dir = join(scratch, `s${++n}`);
  return { XDG_STATE_HOME: join(dir, "state"), HOME: join(dir, "home") };
}

/** A machine acquired for pool `cloud` by worktree `w9`, then left sleeping and unleased. */
function pooled(): MachineRecord {
  const record = recordOf(
    {
      id: "agent37:eu:vm:i",
      provider: "agent37",
      ssh: { destination: "node@i" },
      places: { node: "node", cache: "c" },
      capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
      state: { instanceId: "i", region: "eu", type: "vm" },
      wake: async () => {},
      sleep: async () => {},
      release: async () => {},
    },
    {
      worktreeId: "w9" as WorktreeId,
      worktreeRoot: "/w/w9" as AbsolutePath,
      repositoryKey: "/repo",
      pool: "cloud",
    },
    NOW - 120 * MINUTE,
  );
  return { ...record, status: "sleeping", lease: null, detachedAt: NOW - 120 * MINUTE };
}

/** `w1` holds slot 0 of `lan` and `w2` slot 0 of `cloud`, both seen `at`; `w9`'s pooled machine. */
async function written(at = NOW): Promise<NodeJS.ProcessEnv> {
  const env = fresh();
  recordMachine(pooled(), env);
  for (const [worktree, pool] of [
    ["w1", "lan"],
    ["w2", "cloud"],
  ] as const) {
    await claimSlot(
      {
        pool,
        repositoryKey: "/repo",
        worktreeId: worktree as WorktreeId,
        worktreeRoot: `/w/${worktree}` as AbsolutePath,
      },
      { env, at, daemonLive: () => "unknown", maxLeases: () => 2 },
    );
  }
  return env;
}

const fields = (m: MachineRecord | Record670) => ({
  id: m.id,
  pool: m.pool,
  slotIndex: m.slotIndex,
  lease: m.lease,
});

describe("records a newer Squeal writes, under 0.1.670 (D19.1)", () => {
  it("pass its record check, keep v 1, and survive its whole-file rewrite whole", async () => {
    const env = await written();
    const path = machinesPath(env);
    const raw = JSON.parse(readFileSync(path, "utf8")) as { v: unknown; machines: unknown[] };
    expect(raw.v).toBe(1);
    expect(raw.machines).toHaveLength(3);
    expect(raw.machines.every(isMachineRecord)).toBe(true);
    const before = readMachines(env).machines;
    expect(readMachines670(path).map(fields)).toEqual(before.map(fields));

    // A 0.1.670 daemon's write: every record it read, and one of its own.
    write670(path, (machines) => [
      ...machines,
      { ...machines[0], provider: "ssh", id: "build-box", worktreeId: "w7" } as Record670,
    ]);
    const after = readMachines(env).machines;
    expect(after).toHaveLength(4);
    expect(after.slice(0, 3)).toEqual(before);
    expect(after.filter(isSlot).map((m) => [m.pool, m.slotIndex])).toEqual([
      ["lan", 0],
      ["cloud", 0],
    ]);
    expect(JSON.parse(readFileSync(path, "utf8")).v).toBe(1);
  });
});

describe("a slot under 0.1.670's pickers (D19.9)", () => {
  /** A clock that finds every lease expired: the slots' too. */
  const late: Clock670 = { now: NOW + 600 * MINUTE, here: HERE, daemonLive: () => "absent" };

  it("is never claimed, for a machine of its pool's kind or of its own", async () => {
    const machines = readMachines670(machinesPath(await written()));
    for (const provider of ["agent37", "slot", "command", "ssh"]) {
      for (const template of ["", "eu/vm"]) {
        const claimant = {
          provider,
          repositoryKey: "/repo",
          template,
          worktreeId: "w5",
          worktreeRoot: "/w/w5",
        };
        const pick = pickForClaim(machines, claimant, late);
        expect(pick === undefined || pick.provider !== "slot").toBe(true);
        // As its own worktree, in its scope: still never.
        const own = pickForClaim(machines, { ...claimant, worktreeId: "w1", scope: HERE }, late);
        expect(own === undefined || own.provider !== "slot").toBe(true);
      }
    }
  });

  it("is never evicted, even at keep 0 with every lease expired", async () => {
    const machines = readMachines670(machinesPath(await written(NOW - 600 * MINUTE)));
    const cap = { keep: 0, keepHours: 1 };
    for (const provider of ["agent37", "slot", "command"]) {
      for (const template of ["", "eu/vm"]) {
        const evicted = evictions(
          machines,
          { provider, repositoryKey: "/repo", template },
          cap,
          late,
        );
        expect(evicted.map((e) => e.record.provider)).not.toContain("slot");
      }
    }
  });
});

describe("a proxmox record under 0.1.670 (spec 029 D1.8)", () => {
  /** A guest a newer Squeal cloned for `w9` and left sleeping and unleased, of a lane's template. */
  function guest(): MachineRecord {
    const record = recordOf(
      {
        id: "proxmox:pve1:9001",
        provider: "proxmox",
        ssh: { destination: "squeal@10.0.0.7" },
        places: { node: "node", cache: "c" },
        capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
        state: { node: "pve1", vmid: 9001, type: "lxc" },
        wake: async () => {},
        sleep: async () => {},
        release: async () => {},
      },
      {
        worktreeId: "w9" as WorktreeId,
        worktreeRoot: "/w/w9" as AbsolutePath,
        repositoryKey: "/repo",
      },
      NOW - 120 * MINUTE,
      "pve1/9001/lxc",
    );
    return { ...record, status: "sleeping", lease: null, detachedAt: NOW - 120 * MINUTE };
  }
  const late: Clock670 = { now: NOW + 600 * MINUTE, here: HERE, daemonLive: () => "absent" };

  it("passes its record check and survives its whole-file rewrite whole", () => {
    const env = fresh();
    recordMachine(guest(), env);
    const path = machinesPath(env);
    expect(JSON.parse(readFileSync(path, "utf8")).machines.every(isMachineRecord)).toBe(true);
    const before = readMachines(env).machines;
    write670(path, (machines) => machines);
    expect(readMachines(env).machines).toEqual(before);
  });

  it("is a machine of one worktree there: never claimed by another, never evicted", () => {
    const env = fresh();
    recordMachine(guest(), env);
    const machines = readMachines670(machinesPath(env));
    // 0.1.670 decides sharing by name, so it leaves a provider it does not know alone.
    expect(machines.map(shareable)).toEqual([false]);
    for (const template of ["", "pve1/9001/lxc"]) {
      const claimant = {
        provider: "proxmox",
        repositoryKey: "/repo",
        template,
        worktreeId: "w5",
        worktreeRoot: "/w/w5",
      };
      expect(pickForClaim(machines, claimant, late)).toBeUndefined();
      const evicted = evictions(machines, claimant, { keep: 0, keepHours: 1 }, late);
      expect(evicted).toEqual([]);
    }
  });
});
