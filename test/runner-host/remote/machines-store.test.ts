import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  forgetMachine,
  forgetting,
  machinesPath,
  readMachines,
  recordMachine,
  updateMachine,
} from "../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../src/core/runner-host/remote/presence.js";
import {
  type MachineRecord,
  machineTemplate,
  recordOf,
  shareable,
  templateFromState,
} from "../../../src/core/runner-host/remote/provider.js";

/*
 * Spec 026 D12 (row 026-10): `remote-machines.json` under the user's
 * state directory. Every case names its own; none reads the real home.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-machines-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;
const fresh = () => ({ XDG_STATE_HOME: join(scratch, `s${++n}`), HOME: join(scratch, "home") });

function machineRecord(over: Partial<MachineRecord> = {}): MachineRecord {
  return {
    provider: "command",
    id: "cmd:lan",
    worktreeId: "w1",
    worktreeRoot: "/repo",
    repositoryKey: "/repo",
    destination: "dev@host",
    sshArgs: [],
    places: { node: "node", cache: ".squeal-remote" },
    capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
    status: "awake",
    createdAt: 1,
    lastUsedAt: 1,
    ...over,
  };
}

describe("the remote machines file (row 026-10)", () => {
  it("lives under XDG_STATE_HOME, else ~/.local/state", () => {
    expect(machinesPath({ XDG_STATE_HOME: "/s", HOME: "/h" })).toBe(
      "/s/squeal/remote-machines.json",
    );
    expect(machinesPath({ XDG_STATE_HOME: "relative", HOME: "/h" })).toBe(
      "/h/.local/state/squeal/remote-machines.json",
    );
  });

  it("tracks none without the file", () => {
    expect(readMachines(fresh()).machines).toEqual([]);
  });

  it("records, updates and forgets by provider and worktree", () => {
    const env = fresh();
    recordMachine(machineRecord(), env);
    recordMachine(machineRecord({ worktreeId: "w2", worktreeRoot: "/other" }), env);
    recordMachine(machineRecord({ destination: "dev@new" }), env);
    expect(readMachines(env).machines.map((m) => [m.worktreeId, m.destination])).toEqual([
      ["w2", "dev@host"],
      ["w1", "dev@new"],
    ]);
    updateMachine({ provider: "command", worktreeId: "w1" }, { status: "sleeping" }, env);
    updateMachine({ provider: "ssh", worktreeId: "w1" }, { status: "detached" }, env);
    expect(readMachines(env).machines.find((m) => m.worktreeId === "w1")?.status).toBe("sleeping");
    forgetMachine({ provider: "command", worktreeId: "w2" }, env);
    expect(readMachines(env).machines.map((m) => m.worktreeId)).toEqual(["w1"]);
    expect(statSync(machinesPath(env)).mode & 0o777).toBe(0o600);
    expect(JSON.parse(readFileSync(machinesPath(env), "utf8")).v).toBe(1);
  });

  it("forgets only the record of that id and, with scopeOf, that scope (review 0.1.659-r2 N1)", () => {
    const key = { provider: "command", worktreeId: "w1" };
    const mine = machineRecord({ id: "cmd:1", scope: "host-a mnt:[1]" });
    const none = machineRecord({ id: "cmd:1" });
    const other = machineRecord({ id: "cmd:2", scope: "host-a mnt:[1]" });
    const ids = (records: readonly MachineRecord[]) => records.map((m) => [m.id, m.scope]);
    expect(forgetting(key, { id: "cmd:1", scopeOf: mine })([mine])).toEqual([]);
    expect(forgetting(key, { id: "cmd:1", scopeOf: none })([mine])).toEqual([mine]);
    expect(forgetting(key, { id: "cmd:1", scopeOf: none })([none])).toEqual([]);
    expect(ids(forgetting(key, { id: "cmd:1", scopeOf: mine })([other]))).toEqual(ids([other]));
    expect(forgetting(key, { id: "cmd:1" })([mine])).toEqual([]);
    expect(forgetting(key)([other])).toEqual([]);
  });

  it("names a file that is not its shape, and tracks none from it", () => {
    const env = fresh();
    mkdirSync(join(env.XDG_STATE_HOME, "squeal"), { recursive: true });
    writeFileSync(machinesPath(env), "{ nope");
    const read = readMachines(env);
    expect(read.machines).toEqual([]);
    expect(read.problem).toBe("is not a remote machines file");
  });
});

describe("shareable records' fields (row 026-45, spec 026 D15.2)", () => {
  /** The file as an older Squeal wrote it: no template, lastWorktreeId or lease. */
  function older(env: NodeJS.ProcessEnv, machines: unknown[]): void {
    mkdirSync(dirname(machinesPath(env)), { recursive: true });
    writeFileSync(machinesPath(env), JSON.stringify({ v: 1, machines }));
  }
  const agent37 = (over: Record<string, unknown>) => ({
    ...machineRecord({ provider: "agent37", scope: "host mnt:[1]", lastUsedAt: 50 }),
    state: { instanceId: "inst0old01", region: "eu", type: "vm", bootstrap: "git-bundle" },
    ...over,
  });

  it("reads an older record with lastWorktreeId its worktree, the template from its state, and a lease while awake or sleeping", () => {
    const env = fresh();
    older(env, [
      agent37({ id: "a:awake", worktreeId: "w1", status: "awake" }),
      agent37({ id: "a:sleeping", worktreeId: "w2", status: "sleeping" }),
      agent37({ id: "a:detached", worktreeId: "w3", status: "detached" }),
      agent37({
        id: "a:pinned",
        worktreeId: "w4",
        status: "deleting",
        state: { instanceId: "inst0old02", region: "us", type: "vm", template: "my-vm@2" },
      }),
      machineRecord({ id: "cmd:old", worktreeId: "w5", status: "awake", lastUsedAt: 7 }),
    ]);
    const read = readMachines(env).machines;
    expect(read.map((m) => [m.id, m.template, m.lastWorktreeId, m.lease])).toEqual([
      [
        "a:awake",
        "eu/vm",
        "w1",
        { worktreeId: "w1", worktreeRoot: "/repo", scope: "host mnt:[1]", leaseSeenAt: 50 },
      ],
      [
        "a:sleeping",
        "eu/vm",
        "w2",
        { worktreeId: "w2", worktreeRoot: "/repo", scope: "host mnt:[1]", leaseSeenAt: 50 },
      ],
      ["a:detached", "eu/vm", "w3", null],
      ["a:pinned", "my-vm@2", "w4", null],
      // A command machine's template is its acquire list, which its state does not keep; no scope: "".
      ["cmd:old", "", "w5", { worktreeId: "w5", worktreeRoot: "/repo", scope: "", leaseSeenAt: 7 }],
    ]);
  });

  it("keeps the fields a newer record has, and reads a malformed lease as none", () => {
    const env = fresh();
    const lease = { worktreeId: "w9", worktreeRoot: "/w9", scope: "s", leaseSeenAt: 3 };
    older(env, [
      agent37({ id: "a:new", template: "t1", lastWorktreeId: "w8", lease }),
      agent37({ id: "a:bad", worktreeId: "w2", lease: { worktreeId: 4 } }),
    ]);
    const [kept, bad] = readMachines(env).machines;
    expect([kept?.template, kept?.lastWorktreeId, kept?.lease]).toEqual(["t1", "w8", lease]);
    expect(bad?.lease).toBeNull();
  });

  it("keeps a worktree-keyed writer's lease coherent: awake leases it to its worktree, detached drops it", () => {
    const env = fresh();
    recordMachine(machineRecord({ status: "sleeping", lastUsedAt: 1 }), env);
    const key = { provider: "command", worktreeId: "w1" };
    updateMachine(key, { status: "awake", lastUsedAt: 99 }, env);
    expect(readMachines(env).machines[0]?.lease).toEqual({
      worktreeId: "w1",
      worktreeRoot: "/repo",
      scope: machineScope(),
      leaseSeenAt: 99,
    });
    updateMachine(key, { status: "detached", detachedAt: 100 }, env);
    expect(readMachines(env).machines[0]?.lease).toBeNull();
  });
});

describe("a machine's template (row 026-45, spec 026 D15.2)", () => {
  it("is agent37's named template, else <region>/<type>; a command lane's acquire list hashed", () => {
    expect(machineTemplate("agent37", { template: "my-vm@2", region: "us" })).toBe("my-vm@2");
    expect(machineTemplate("agent37", {})).toBe("eu/vm");
    expect(machineTemplate("agent37", { template: "agent37-base", type: "performance" })).toBe(
      "eu/performance",
    );
    const command = machineTemplate("command", { acquire: ["~/bin/lan-up", "--big"] });
    expect(command).toMatch(/^[0-9a-f]{64}$/);
    expect(machineTemplate("command", { acquire: ["~/bin/lan-up", "--big"] })).toBe(command);
    expect(machineTemplate("command", { acquire: ["~/bin/lan-up"] })).not.toBe(command);
    expect(machineTemplate("ssh", { target: "box" })).toBe("");
  });

  it("of an older agent37 record matches the lane's that made it", () => {
    const state = (over: Record<string, unknown>) => ({
      instanceId: "i",
      region: "eu",
      type: "vm",
      ...over,
    });
    expect(templateFromState("agent37", state({ template: "agent37-base" }))).toBe(
      machineTemplate("agent37", {}),
    );
    expect(templateFromState("agent37", state({ template: "x@1" }))).toBe(
      machineTemplate("agent37", { template: "x@1" }),
    );
    expect(templateFromState("command", { anything: 1 })).toBe("");
  });

  it("goes into a new record with its lease (recordOf)", () => {
    const record = recordOf(
      {
        id: "agent37:eu:vm:i",
        provider: "agent37",
        ssh: { destination: "node@i" },
        places: { node: "node", cache: "c" },
        capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
        state: { instanceId: "i", region: "eu", type: "performance" },
        wake: async () => {},
        sleep: async () => {},
        release: async () => {},
      },
      { worktreeId: "w1", worktreeRoot: "/w1", repositoryKey: "/repo" },
      5,
    );
    expect(record).toMatchObject({
      template: "eu/performance",
      lastWorktreeId: "w1",
      lease: { worktreeId: "w1", worktreeRoot: "/w1", scope: machineScope(), leaseSeenAt: 5 },
    });
    expect(shareable(record)).toBe(true);
    expect(
      shareable({
        provider: "command",
        capabilities: { ...record.capabilities, sleepOnIdle: false },
      }),
    ).toBe(false);
    expect(shareable({ provider: "ssh", capabilities: record.capabilities })).toBe(false);
  });
});

describe("a machine's pool (row 026-50, spec 026 D19.7)", () => {
  const machine = {
    id: "agent37:eu:vm:i",
    provider: "agent37",
    ssh: { destination: "node@i" },
    places: { node: "node", cache: "c" },
    capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
    wake: async () => {},
    sleep: async () => {},
    release: async () => {},
  };
  const request = { worktreeId: "w1", worktreeRoot: "/w1", repositoryKey: "/repo" } as const;

  it("goes into a record acquired for a named pool, and none for the anonymous pool (recordOf)", () => {
    expect(recordOf(machine, { ...request, pool: "cloud" }, 5).pool).toBe("cloud");
    expect("pool" in recordOf(machine, request, 5)).toBe(false);
  });

  it("is read back with a slot record's slotIndex, both unchanged", () => {
    const env = fresh();
    recordMachine({ ...recordOf(machine, { ...request, pool: "cloud" }, 5) }, env);
    recordMachine(
      machineRecord({ provider: "slot", id: "slot:lan:2", pool: "lan", slotIndex: 2 }),
      env,
    );
    const [pooled, slot] = readMachines(env).machines;
    expect(pooled).toMatchObject({ pool: "cloud" });
    expect(pooled?.slotIndex).toBeUndefined();
    expect(slot).toMatchObject({ pool: "lan", slotIndex: 2 });
  });
});
