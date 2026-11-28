import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { claimLease } from "../../../src/core/runner-host/remote/lease.js";
import type { MachineShare } from "../../../src/core/runner-host/remote/machine-share.js";
import {
  changeMachinesSoon,
  readMachines,
} from "../../../src/core/runner-host/remote/machines-store.js";
import {
  type MachineRecord,
  machineTemplate,
} from "../../../src/core/runner-host/remote/provider.js";
import type { RemoteLane } from "../../../src/core/runner-host/remote/settings.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { until } from "./lane-fixture.js";
import { cloud, resetCloud } from "./share-fixture.js";

/*
 * Spec 026 D15.3 to D15.6 (row 026-46): a worktree's machine share on a
 * shareable machine claims a lease before any provider call and gives the
 * claimed record to `acquire`; renews it; lets it go at its idle sleep, so
 * a second worktree's share claims that machine; claims again at its next
 * reach; and at the exit lets it go `detached` and releases what the keep
 * cap evicts, within its bound. An `ssh` share keeps its worktree's
 * machine as before. The machines are a fake cloud's (`share-fixture.ts`).
 */

vi.mock("../../../src/core/runner-host/remote/providers/index.js", async () => {
  const { fakeProviderOf } = await import("./share-fixture.js");
  return { providerOf: fakeProviderOf, PROVIDER_KINDS: ["command", "ssh"] };
});

const { shareMachine } = await import("../../../src/core/runner-host/remote/machine-share.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-share-lease-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const REPO = "git@example.test:team/repo.git";
const TEMPLATE = machineTemplate("command", {});
let dir = "";
let env: NodeJS.ProcessEnv = {};

const records = (): readonly MachineRecord[] => readMachines(env).machines;
const recordOf = (id: string | undefined) => records().find((m) => m.id === id);

beforeEach(() => {
  dir = mkdtempSync(join(scratch, "w-"));
  env = { XDG_STATE_HOME: join(dir, "state"), HOME: dir, PATH: process.env.PATH };
  resetCloud((id) => recordOf(id)?.lease?.worktreeId ?? null);
});

interface Opened {
  readonly share: MachineShare;
  readonly logs: string[];
  readonly idle: number[];
  readonly root: AbsolutePath;
}

/** Worktree `name`'s share on a `kind` lane, with `extra` lane fields and share options. */
function open(
  name: string,
  extra: Partial<RemoteLane> = {},
  more: { heartbeatMs?: number; evictMs?: number; kind?: string; now?: () => number } = {},
): Opened {
  const root = join(dir, name) as AbsolutePath;
  mkdirSync(root, { recursive: true });
  const kind = more.kind ?? "command";
  const logs: string[] = [];
  const idle: number[] = [];
  const share = shareMachine({
    lane: {
      provider: kind,
      providerConfig: {},
      runners: ["vitest"],
      lanes: ["background"],
      planning: "local",
      coverage: "off",
      environmentMode: "match-local",
      diskCheck: { enabled: false, maxWriteMs: 10, onSlowDisk: "warn" },
      whenLost: "not-run",
      node: "node",
      cache: ".cache",
      idleSleepMinutes: 0,
      ...extra,
    },
    request: {
      repositoryKey: REPO,
      worktreeId: name as WorktreeId,
      worktreeRoot: root,
      commonDir: join(root, ".git") as AbsolutePath,
      remoteUrls: [],
      nodeVersion: "v24.0.0",
      log: (line) => logs.push(line),
      env,
    },
    env,
    // A holder's daemon is never confirmed here: leases expire by age alone.
    daemonLive: () => "unknown",
    idleReleased: (minutes) => idle.push(minutes),
    ...(more.heartbeatMs === undefined ? {} : { heartbeatMs: more.heartbeatMs }),
    ...(more.evictMs === undefined ? {} : { evictMs: more.evictMs }),
    ...(more.now === undefined ? {} : { now: more.now }),
  });
  onTestFinished(() => share.release());
  return { share, logs, idle, root };
}

/** An unleased machine of the repository's group, slept by an earlier daemon of `last`. */
async function seed(id: string, last: string): Promise<void> {
  const root = join(dir, last) as AbsolutePath;
  const record: MachineRecord = {
    provider: "command",
    id,
    worktreeId: last as WorktreeId,
    worktreeRoot: root,
    repositoryKey: REPO,
    destination: id,
    sshArgs: [],
    places: { node: "node", cache: ".cache" },
    capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
    status: "sleeping",
    createdAt: 1,
    lastUsedAt: Date.now() - 1000,
    detachedAt: Date.now() - 1000,
    template: TEMPLATE,
    lastWorktreeId: last as WorktreeId,
    lease: null,
  };
  await changeMachinesSoon(env, (machines) => [...machines, record]);
}

const idOf = (o: Opened) => o.share.current()?.id;
const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

describe("the claim before the provider (D15.3)", () => {
  it("leases a free machine of the repository first and gives it to acquire as claimed", async () => {
    await seed("command:old", "gone-worktree");
    const a = open("a");
    await a.share.reach();
    expect(cloud.calls).toEqual(["acquire command:old claimed"]);
    // The lease was in the registry before the provider was called.
    expect(cloud.leasedAtAcquire).toEqual(["a"]);
    expect(recordOf("command:old")).toMatchObject({
      status: "awake",
      lastWorktreeId: "a",
      worktreeId: "a",
      lease: { worktreeId: "a" },
    });
    expect(records()).toHaveLength(1);
  });

  it("acquires a new machine when none is free, and records it leased, with its template", async () => {
    const a = open("a");
    await a.share.reach();
    const id = idOf(a);
    expect(cloud.calls).toEqual([`acquire ${id}`]);
    expect(recordOf(id)).toMatchObject({
      template: TEMPLATE,
      lastWorktreeId: "a",
      lease: { worktreeId: "a" },
    });
  });
});

describe("the idle sleep lets the lease go (D15.5, D17.1)", () => {
  it("lets a second worktree claim the machine, and the first claims another at its next reach", async () => {
    // 0.005 minutes: 300 ms.
    const a = open("a", { idleSleepMinutes: 0.005 });
    await a.share.reach();
    const first = idOf(a);
    await until(() => recordOf(first)?.status === "sleeping", 5_000);
    expect(recordOf(first)?.lease).toBeNull();
    expect(recordOf(first)?.detachedAt).toBeGreaterThan(0);
    await until(() => a.idle.length === 1);
    expect(a.idle).toEqual([0.005]);

    const b = open("b");
    await b.share.reach();
    expect(idOf(b)).toBe(first);
    expect(cloud.calls).toEqual([`acquire ${first}`, `sleep ${first}`, `acquire ${first} claimed`]);
    expect(recordOf(first)?.lease?.worktreeId).toBe("b");

    // The first worktree's next run: its machine is the second's now, so it gets another.
    await a.share.reach();
    const second = idOf(a);
    expect(second).not.toBe(first);
    expect(cloud.calls.at(-1)).toBe(`acquire ${second}`);
    expect(recordOf(first)?.lease?.worktreeId).toBe("b");
    expect(recordOf(second)?.lease?.worktreeId).toBe("a");
  });

  it("wakes the same machine at the next reach while it is still free", async () => {
    const a = open("a", { idleSleepMinutes: 0.005 });
    await a.share.reach();
    const id = idOf(a);
    await until(() => recordOf(id)?.status === "sleeping", 5_000);
    await a.share.reach();
    expect(cloud.calls).toEqual([`acquire ${id}`, `sleep ${id}`, `wake ${id}`]);
    expect(recordOf(id)).toMatchObject({ status: "awake", lease: { worktreeId: "a" } });
  });
});

/** A daemon of worktree `name` in `scope`, another host's or mount namespace's, claiming. */
const claimFrom = (name: string, scope: string, at = Date.now()) =>
  claimLease(
    {
      provider: "command",
      repositoryKey: REPO,
      template: TEMPLATE,
      worktreeId: name as WorktreeId,
      worktreeRoot: join(dir, name) as AbsolutePath,
      scope,
    },
    { env, at, daemonLive: () => "unknown" },
  );

describe("a lease of the same worktree ID in another scope (review 0.1.670 B1)", () => {
  it("is never taken while fresh: the other scope's claim finds no machine", async () => {
    const a = open("a");
    await a.share.reach();
    const id = idOf(a);
    // Equal paths in two scopes: the same worktree ID, another daemon and store.
    expect(await claimFrom("a", "foreign-host mnt:[9]")).toBeNull();
    expect(recordOf(id)?.lease?.scope).not.toBe("foreign-host mnt:[9]");
    // The share still holds it: its exit lets it go.
    await a.share.release();
    expect(recordOf(id)).toMatchObject({ status: "detached", lease: null });
  });
});

describe("a reach after a pause longer than the heartbeat (review 0.1.670 B2)", () => {
  const MINUTE = 60_000;
  /** Worktree `a`'s share on a clock the test moves, as a suspended host's would jump. */
  async function paused() {
    let clock = Date.now();
    const a = open("a", {}, { now: () => clock });
    await a.share.reach();
    const first = idOf(a) as string;
    // 11 minutes pass with no heartbeat delivered: the timer is still pending.
    clock += 11 * MINUTE;
    return { a, first, at: () => clock, move: (ms: number) => (clock += ms) };
  }

  it("claims another machine when another scope took the expired lease meanwhile", async () => {
    const { a, first, at } = await paused();
    const taken = await claimFrom("b", "foreign-host mnt:[9]", at());
    expect(taken?.id).toBe(first);
    expect(a.share.awake()).toBe(true);
    const { machine } = await a.share.reach();
    expect(machine.id).not.toBe(first);
    expect(cloud.calls).toEqual([`acquire ${first}`, `acquire ${machine.id}`]);
    expect(recordOf(first)?.lease).toMatchObject({ worktreeId: "b" });
    expect(recordOf(machine.id)?.lease).toMatchObject({ worktreeId: "a" });
    expect(a.logs).toContainEqual(expect.stringMatching(/is no longer this worktree's/));
  });

  it("claims another machine when a prune is deleting its machine", async () => {
    const { a, first } = await paused();
    await changeMachinesSoon(env, (machines) =>
      machines.map((m) => (m.id === first ? { ...m, status: "deleting" } : m)),
    );
    const { machine } = await a.share.reach();
    expect(machine.id).not.toBe(first);
    expect(cloud.calls).toEqual([`acquire ${first}`, `acquire ${machine.id}`]);
    // The prune that claimed it releases it.
    expect(recordOf(first)?.status).toBe("deleting");
  });

  it("keeps its machine after the pause while its lease still stands, renewed by the claim", async () => {
    const { a, first, at } = await paused();
    const { machine } = await a.share.reach();
    expect(machine.id).toBe(first);
    expect(cloud.calls).toEqual([`acquire ${first}`]);
    expect(recordOf(first)?.lease?.leaseSeenAt).toBe(at());
  });

  it("reads no registry for a reach within the heartbeat of the last claim or renewal", async () => {
    let clock = Date.now();
    const a = open("a", {}, { now: () => clock });
    await a.share.reach();
    const id = idOf(a);
    const seen = recordOf(id)?.lastUsedAt;
    clock += 30_000;
    await a.share.reach();
    // No claim was written: the record is as the first reach left it.
    expect(recordOf(id)?.lastUsedAt).toBe(seen);
    expect(cloud.calls).toEqual([`acquire ${id}`]);
  });
});

describe("the heartbeat (D15.4)", () => {
  it("renews the lease, and a taken lease makes the next reach claim another machine", async () => {
    const a = open("a", {}, { heartbeatMs: 40 });
    await a.share.reach();
    const first = idOf(a) as string;
    const seen = recordOf(first)?.lease?.leaseSeenAt ?? 0;
    await until(() => (recordOf(first)?.lease?.leaseSeenAt ?? 0) > seen, 5_000);

    // Another worktree's daemon took it, as after this host was suspended past the lease's expiry.
    await changeMachinesSoon(env, (machines) =>
      machines.map((m) =>
        m.id === first
          ? {
              ...m,
              lease: {
                worktreeId: "x" as WorktreeId,
                worktreeRoot: join(dir, "x") as AbsolutePath,
                scope: "",
                leaseSeenAt: Date.now(),
              },
            }
          : m,
      ),
    );
    await until(() => a.logs.some((line) => /its lease was taken/.test(line)), 5_000);
    expect(a.share.awake()).toBe(false);
    await a.share.reach();
    const second = idOf(a);
    expect(second).not.toBe(first);
    expect(cloud.calls).toEqual([`acquire ${first}`, `acquire ${second}`]);
    expect(recordOf(first)?.lease?.worktreeId).toBe("x");
  });
});

describe("the daemon's exit (D15.6, D15.7)", () => {
  /** Three worktrees' shares on three machines, each exiting in turn. */
  async function threeExits(extra: Partial<RemoteLane>) {
    const opened = ["a", "b", "c"].map((name) => open(name, extra));
    for (const o of opened) await o.share.reach();
    const ids = opened.map(idOf);
    expect(new Set(ids).size).toBe(3);
    for (const o of opened) {
      await o.share.release();
      await pause(5);
    }
    return ids;
  }

  it("lets the lease go detached and, under keep 1, releases the two older machines unused at once", async () => {
    const [m1, m2, m3] = await threeExits({ keep: 1 });
    const unused = cloud.calls.filter((call) => call.endsWith(" unused"));
    expect(unused).toEqual([`release ${m1} unused`, `release ${m2} unused`]);
    expect(cloud.calls.filter((call) => call.endsWith(" daemon-exit"))).toHaveLength(3);
    expect(records().map((m) => [m.id, m.status, m.lease])).toEqual([[m3, "detached", null]]);
  });

  it("releases all three under keep 0", async () => {
    const ids = await threeExits({ keep: 0 });
    const unused = cloud.calls.filter((call) => call.endsWith(" unused"));
    expect(unused).toEqual(ids.map((id) => `release ${id} unused`));
    expect(records()).toEqual([]);
  });

  it("returns at its bound while an eviction is slower, which stays deleting for the next prune", async () => {
    cloud.unusedMs = 3_000;
    const a = open("a", { keep: 0 }, { evictMs: 100 });
    await a.share.reach();
    const id = idOf(a);
    const began = Date.now();
    await a.share.release();
    expect(Date.now() - began).toBeLessThan(2_000);
    expect(cloud.calls).toContain(`release ${id} unused`);
    expect(recordOf(id)?.status).toBe("deleting");
    expect(a.logs).toContainEqual(expect.stringMatching(/left deleting for the next prune/));
  });

  it("keeps a machine whose worktree is gone under keep 1, unleased (D15.8)", async () => {
    const a = open("a");
    await a.share.reach();
    const id = idOf(a);
    rmSync(a.root, { recursive: true, force: true });
    await a.share.release();
    expect(cloud.calls).toEqual([`acquire ${id}`, `release ${id} daemon-exit`]);
    expect(recordOf(id)).toMatchObject({ status: "detached", lease: null });
  });
});

describe("a machine that is not shared (D15.1)", () => {
  it("leaves an ssh share keyed by its worktree: no claim, no keep cap", async () => {
    const a = open("a", { keep: 0 }, { kind: "ssh" });
    await a.share.reach();
    const id = idOf(a);
    expect(cloud.calls).toEqual([`acquire ${id}`]);
    expect(cloud.leasedAtAcquire).toEqual([]);
    await a.share.release();
    expect(cloud.calls).toEqual([`acquire ${id}`, `release ${id} daemon-exit`]);
    expect(records().map((m) => [m.id, m.worktreeId, m.status])).toEqual([[id, "a", "detached"]]);
  });
});
