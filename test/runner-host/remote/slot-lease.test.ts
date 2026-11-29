import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { afterAll, beforeEach, describe, expect, it, vi } from "vitest";
import {
  type LeaseOwner,
  releaseLease,
  renewLease,
} from "../../../src/core/runner-host/remote/lease.js";
import * as store from "../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../src/core/runner-host/remote/presence.js";
import type { MachineRecord } from "../../../src/core/runner-host/remote/provider.js";
import type { Liveness } from "../../../src/core/runner-host/remote/prune-unused.js";
import {
  claimSlot,
  isSlot,
  releaseSlot,
  renewSlot,
  SLOT_PROVIDER,
  type SlotClaimant,
  slotId,
  slotsOf,
} from "../../../src/core/runner-host/remote/slot-lease.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../../src/core/types/common.js";

/*
 * Spec 026 D19.2 to D19.6 (row 026-50): a capped pool's leases as slot
 * records in `remote-machines.json`. Every case names its own state
 * directory; `daemonLive` stands for the store's daemon record of each
 * worktree. `changeMachinesSoon` is wrapped (it still writes) so a case
 * can count registry writes.
 */

vi.mock("../../../src/core/runner-host/remote/machines-store.js", async (original) => {
  const real = await original<typeof store>();
  return { ...real, changeMachinesSoon: vi.fn(real.changeMachinesSoon) };
});

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-slot-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
beforeEach(() => {
  vi.mocked(store.changeMachinesSoon).mockClear();
});

const MINUTE = 60_000;
const NOW = Date.UTC(2026, 10, 29, 12);
const HERE = machineScope();
const FOREIGN = "other-host mnt:[9]";
let n = 0;

function fresh(): NodeJS.ProcessEnv {
  const dir = join(scratch, `s${++n}`);
  return { XDG_STATE_HOME: join(dir, "state"), HOME: join(dir, "home") };
}

const claimant = (worktree: string, pool = "lan", scope = HERE): SlotClaimant => ({
  pool,
  repositoryKey: "/repo",
  worktreeId: worktree as WorktreeId,
  worktreeRoot: `/w/${worktree}` as AbsolutePath,
  scope,
});

const owner = (worktree: string, scope = HERE): LeaseOwner => ({
  worktreeId: worktree as WorktreeId,
  scope,
});

interface Claim {
  readonly at?: number;
  readonly cap?: number | undefined;
  readonly pool?: string;
  readonly scope?: string;
  readonly live?: (root: AbsolutePath) => Liveness;
}

const claim = (env: NodeJS.ProcessEnv, who: string, over: Claim = {}) =>
  claimSlot(claimant(who, over.pool, over.scope), {
    env,
    at: over.at ?? NOW,
    daemonLive: over.live ?? (() => "unknown"),
    maxLeases: () => ("cap" in over ? over.cap : 2),
  });

const indexOf = async (claimed: ReturnType<typeof claim>) => {
  const answer = await claimed;
  return answer.kind === "held" ? answer.slot.slotIndex : answer;
};

const slots = (env: NodeJS.ProcessEnv) => store.readMachines(env).machines.filter(isSlot);

describe("a slot claim (D19.2, D19.3)", () => {
  it("writes the record of D19.2 under the reserved provider, never the pool's", async () => {
    const env = fresh();
    const answer = await claim(env, "w1");
    expect(answer.kind).toBe("held");
    expect(slots(env)).toEqual([
      {
        provider: SLOT_PROVIDER,
        id: "slot:lan:0",
        pool: "lan",
        slotIndex: 0,
        worktreeId: "w1",
        worktreeRoot: "/w/w1",
        repositoryKey: "/repo",
        scope: HERE,
        status: "awake",
        createdAt: NOW,
        lastUsedAt: NOW,
        lease: { worktreeId: "w1", worktreeRoot: "/w/w1", scope: HERE, leaseSeenAt: NOW },
        destination: "",
        sshArgs: [],
        places: { node: "", cache: "" },
        capabilities: { hasGitRepository: false, sleepOnIdle: false, ephemeralHostKey: false },
        template: "",
        lastWorktreeId: "w1",
      },
    ]);
    expect(slotId("lan", 3)).toBe("slot:lan:3");
  });

  it("takes the lowest free slotIndex, keeps it while held, and refuses at the cap with the counts", async () => {
    const env = fresh();
    expect(await indexOf(claim(env, "w1", { cap: 3 }))).toBe(0);
    expect(await indexOf(claim(env, "w2", { cap: 3 }))).toBe(1);
    expect(await indexOf(claim(env, "w3", { cap: 3 }))).toBe(2);
    expect(await indexOf(claim(env, "w4", { cap: 3 }))).toEqual({
      kind: "full",
      leased: 3,
      maxLeases: 3,
    });
    expect(
      await releaseSlot({ provider: SLOT_PROVIDER, id: "slot:lan:1" }, owner("w2"), {
        env,
        at: NOW,
      }),
    ).toBe(true);
    // Held: the same index again, its heartbeat written; created as before.
    expect(await indexOf(claim(env, "w3", { cap: 3, at: NOW + MINUTE }))).toBe(2);
    expect(slots(env).find((m) => m.slotIndex === 2)).toMatchObject({
      createdAt: NOW,
      lease: { leaseSeenAt: NOW + MINUTE },
    });
    // The lowest free one, 1, not the next after the highest.
    expect(await indexOf(claim(env, "w5", { cap: 3 }))).toBe(1);
    expect(
      slots(env)
        .map((m) => m.slotIndex)
        .sort(),
    ).toEqual([0, 1, 2]);
  });

  it("reads the cap at each claim; a lowered cap removes no slot and refuses until below it", async () => {
    const env = fresh();
    expect(await indexOf(claim(env, "w1", { cap: 3 }))).toBe(0);
    expect(await indexOf(claim(env, "w2", { cap: 3 }))).toBe(1);
    expect(await indexOf(claim(env, "w3", { cap: 1 }))).toEqual({
      kind: "full",
      leased: 2,
      maxLeases: 1,
    });
    // Its own slot is kept past the lowered cap.
    expect(await indexOf(claim(env, "w2", { cap: 1 }))).toBe(1);
    expect(slots(env)).toHaveLength(2);
    await releaseSlot({ provider: SLOT_PROVIDER, id: "slot:lan:0" }, owner("w1"), { env, at: NOW });
    expect((await claim(env, "w3", { cap: 1 })).kind).toBe("full");
    await releaseSlot({ provider: SLOT_PROVIDER, id: "slot:lan:1" }, owner("w2"), { env, at: NOW });
    expect(await indexOf(claim(env, "w3", { cap: 1 }))).toBe(0);
  });

  it("writes no slot for a pool with no cap", async () => {
    const env = fresh();
    expect(await claim(env, "w1", { cap: undefined })).toEqual({ kind: "uncapped" });
    expect(slots(env)).toEqual([]);
  });

  it("removes a holder's slot once its pool has no cap (review 0.1.671 S1)", async () => {
    const env = fresh();
    expect(await indexOf(claim(env, "w1", { cap: 1 }))).toBe(0);
    expect(await claim(env, "w1", { cap: undefined })).toEqual({ kind: "uncapped" });
    expect(slots(env)).toEqual([]);
  });

  it("counts a slot whose lease is absent from the file as expired (review 0.1.671 S2)", async () => {
    const env = fresh();
    expect(await indexOf(claim(env, "w1", { cap: 1 }))).toBe(0);
    const path = store.machinesPath(env);
    const file = JSON.parse(readFileSync(path, "utf8")) as { machines: Record<string, unknown>[] };
    for (const m of file.machines) delete m.lease;
    writeFileSync(path, JSON.stringify(file));
    expect(await indexOf(claim(env, "w2", { cap: 1 }))).toBe(0);
    expect(slots(env).map((m) => m.worktreeId)).toEqual(["w2"]);
  });

  it("counts each pool's slots apart, and leaves machine records alone", async () => {
    const env = fresh();
    store.recordMachine(
      {
        provider: "agent37",
        id: "agent37:eu:vm:i",
        worktreeId: "w9" as WorktreeId,
        worktreeRoot: "/w/w9" as AbsolutePath,
        repositoryKey: "/repo",
        destination: "node@i",
        sshArgs: [],
        places: { node: "node", cache: "c" },
        capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
        status: "sleeping",
        createdAt: 1,
        lastUsedAt: 1,
        pool: "lan",
      },
      env,
    );
    expect(await indexOf(claim(env, "w1", { cap: 1 }))).toBe(0);
    expect(await indexOf(claim(env, "w2", { cap: 1, pool: "cloud" }))).toBe(0);
    expect((await claim(env, "w3", { cap: 1 })).kind).toBe("full");
    expect(store.readMachines(env).machines).toHaveLength(3);
  });
});

describe("a slot's expiry (D19.4)", () => {
  const hold = async (env: NodeJS.ProcessEnv, scope: string) => {
    await claim(env, "w1", { cap: 1, scope, at: NOW - 60 * MINUTE });
    return (live: Liveness, minutesLater: number) =>
      claim(env, "w2", { cap: 1, at: NOW - 60 * MINUTE + minutesLater * MINUTE, live: () => live });
  };

  it("in the claimant's own scope: an absent holder's slot is free at once, a live one's never", async () => {
    const env = fresh();
    const next = await hold(env, HERE);
    expect((await next("alive", 600)).kind).toBe("full");
    expect((await next("unknown", 9)).kind).toBe("full");
    expect(await indexOf(next("absent", 0))).toBe(0);
    expect(slots(env).map((m) => m.worktreeId)).toEqual(["w2"]);
  });

  it("of another scope: free 10 minutes after its last heartbeat, whatever its daemon reads", async () => {
    const env = fresh();
    const next = await hold(env, FOREIGN);
    expect((await next("absent", 10)).kind).toBe("full");
    expect(await indexOf(next("alive", 11))).toBe(0);
  });

  it("slotsOf answers only the unexpired slots of the pool", async () => {
    const env = fresh();
    // w1 after w2, so no claim of the pool drops its slot once expired.
    await claim(env, "w2");
    await claim(env, "w1", { at: NOW - 20 * MINUTE });
    await claim(env, "w3", { pool: "cloud" });
    const clock = { now: NOW, here: HERE, daemonLive: (): Liveness => "unknown" };
    expect(
      slotsOf(store.readMachines(env).machines, "lan", clock).map((m) => m.worktreeId),
    ).toEqual(["w2"]);
  });

  it("two claimant processes racing for the last lease: exactly one gets it", {
    timeout: 60_000,
  }, async () => {
    const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
    const CLAIMANT = resolve(import.meta.dirname, "slot-claim-entry.ts");
    const env = fresh();
    await claim(env, "w1", { cap: 3, at: Date.now() });
    await claim(env, "w2", { cap: 3, at: Date.now() });
    const startAt = Date.now() + 3_000;
    const run = promisify(execFile);
    const claimantRun = (name: string) =>
      run(
        process.execPath,
        ["--import", TSX, CLAIMANT, env.XDG_STATE_HOME as string, name, "1", "3", String(startAt)],
        { timeout: 50_000 },
      ).then(({ stdout }) => JSON.parse(stdout) as number[]);
    const [a, b] = await Promise.all([claimantRun("a"), claimantRun("b")]);
    expect([...(a ?? []), ...(b ?? [])]).toEqual([2]);
    expect(
      slots(env)
        .map((m) => m.slotIndex)
        .sort(),
    ).toEqual([0, 1, 2]);
  });
});

describe("a slot's heartbeat and release (D19.5, D19.6)", () => {
  const SLOT = { provider: SLOT_PROVIDER, id: "slot:cloud:0" };
  const MACHINE = { provider: "agent37", id: "agent37:eu:vm:i" };

  /** A capped cloud pool: w1 holds slot 0 and machine i, both seen at `NOW`. */
  async function bound(): Promise<NodeJS.ProcessEnv> {
    const env = fresh();
    await claim(env, "w1", { pool: "cloud" });
    const lease = {
      worktreeId: "w1" as WorktreeId,
      worktreeRoot: "/w/w1" as AbsolutePath,
      scope: HERE,
      leaseSeenAt: NOW,
    };
    const machine: MachineRecord = {
      provider: "agent37",
      id: MACHINE.id,
      worktreeId: "w1" as WorktreeId,
      worktreeRoot: "/w/w1" as AbsolutePath,
      repositoryKey: "/repo",
      destination: "node@i",
      sshArgs: [],
      places: { node: "node", cache: "c" },
      capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
      scope: HERE,
      status: "awake",
      createdAt: NOW,
      lastUsedAt: NOW,
      template: "eu/vm",
      lease,
      pool: "cloud",
    };
    store.recordMachine(machine, env);
    vi.mocked(store.changeMachinesSoon).mockClear();
    return env;
  }

  const seen = (env: NodeJS.ProcessEnv) =>
    store.readMachines(env).machines.map((m) => [m.id, m.lease?.leaseSeenAt ?? null]);

  it("renews a slot and a machine lease in one registry write", async () => {
    const env = await bound();
    const renewed = await renewLease(MACHINE, owner("w1"), { env, at: NOW + MINUTE, slot: SLOT });
    expect(renewed).toEqual({ machine: true, slot: true });
    expect(store.changeMachinesSoon).toHaveBeenCalledTimes(1);
    expect(seen(env)).toEqual([
      [SLOT.id, NOW + MINUTE],
      [MACHINE.id, NOW + MINUTE],
    ]);
  });

  it("answers both outcomes for options held in a variable (review 0.1.671 S3)", async () => {
    const env = await bound();
    const options = { env, at: (NOW + MINUTE) as EpochMs, slot: SLOT };
    const renewed = await renewLease(MACHINE, owner("w1"), options);
    expect([renewed.machine, renewed.slot]).toEqual([true, true]);
  });

  it("says which of the two is gone; renews a slot held alone; not another scope's", async () => {
    const env = await bound();
    await releaseSlot(SLOT, owner("w1"), { env, at: NOW });
    expect(await renewLease(MACHINE, owner("w1"), { env, at: NOW + MINUTE, slot: SLOT })).toEqual({
      machine: true,
      slot: false,
    });
    await claim(env, "w1", { pool: "cloud" });
    expect(await renewSlot(SLOT, owner("w1", FOREIGN), { env, at: NOW + 2 * MINUTE })).toBe(false);
    expect(await renewSlot(SLOT, owner("w2"), { env, at: NOW + 2 * MINUTE })).toBe(false);
    expect(await renewSlot(SLOT, owner("w1"), { env, at: NOW + 2 * MINUTE })).toBe(true);
    expect(seen(env)).toContainEqual([SLOT.id, NOW + 2 * MINUTE]);
  });

  it("lets the slot go with the machine lease at an idle release, in one write", async () => {
    const env = await bound();
    const { released, slot } = await releaseLease(MACHINE, owner("w1"), {
      env,
      at: NOW + MINUTE,
      status: "sleeping",
      cap: { keep: 1, keepHours: 8 },
      daemonLive: () => "unknown",
      slot: SLOT,
    });
    expect(store.changeMachinesSoon).toHaveBeenCalledTimes(1);
    expect(slot).toBe(true);
    expect(released).toMatchObject({ status: "sleeping", lease: null, pool: "cloud" });
    expect(slots(env)).toEqual([]);
  });

  it("removes the slot at exit only for its holder", async () => {
    const env = await bound();
    expect(await releaseSlot(SLOT, owner("w2"), { env, at: NOW })).toBe(false);
    expect(await releaseSlot(SLOT, owner("w1", FOREIGN), { env, at: NOW })).toBe(false);
    expect(slots(env)).toHaveLength(1);
    expect(await releaseSlot(SLOT, owner("w1"), { env, at: NOW })).toBe(true);
    expect(slots(env)).toEqual([]);
    expect(store.readMachines(env).machines.map((m) => m.id)).toEqual([MACHINE.id]);
  });
});
