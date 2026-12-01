import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { MachineShare } from "../../../src/core/runner-host/remote/machine-share.js";
import {
  changeMachinesSoon,
  readMachines,
} from "../../../src/core/runner-host/remote/machines-store.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { until } from "./lane-fixture.js";
import { resetCloud } from "./share-fixture.js";

/*
 * Spec 026 row 026-98 (research/remote-tree-owner.md): a machine share whose
 * lease was taken while a lane had a run in flight remembers that loss and
 * closes its lanes' channels at the first `activity()` once every lane is
 * free, so its next `reach()` claims a machine again.
 */

vi.mock("../../../src/core/runner-host/remote/providers/index.js", async () => {
  const { fakeProviderOf } = await import("./share-fixture.js");
  return { providerOf: fakeProviderOf, PROVIDER_KINDS: ["command", "ssh"] };
});

/** Each SSH master the share decided to close: the decision, no SSH (review 0.1.723 B1). */
const masterCloses: string[] = [];
vi.mock("../../../src/core/runner-host/remote/ssh.js", async (original) => ({
  ...(await original<typeof import("../../../src/core/runner-host/remote/ssh.js")>()),
  // The fake cloud's machines have an `ssh` of their own, which has no master: give them one.
  controlSocket: () => "/tmp/squeal-ssh-lease-lost-test",
  closeMaster: (_target: unknown, socket: string) => {
    masterCloses.push(socket);
    return Promise.resolve();
  },
}));

const { shareMachine } = await import("../../../src/core/runner-host/remote/machine-share.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-share-lease-lost-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const REPO = "git@example.test:team/repo.git";
let dir = "";
let env: NodeJS.ProcessEnv = {};

const recordOf = (id: string | undefined) => readMachines(env).machines.find((m) => m.id === id);

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

beforeEach(() => {
  dir = mkdtempSync(join(scratch, "w-"));
  env = { XDG_STATE_HOME: join(dir, "state"), HOME: dir, PATH: process.env.PATH };
  resetCloud((id) => recordOf(id)?.lease?.worktreeId ?? null);
});

interface Opened {
  readonly share: MachineShare;
  readonly logs: string[];
}

function open(more: { now?: () => number } = {}): Opened {
  const root = join(dir, "a") as AbsolutePath;
  mkdirSync(root, { recursive: true });
  const logs: string[] = [];
  const share = shareMachine({
    lane: {
      provider: "command",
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
    },
    request: {
      repositoryKey: REPO,
      worktreeId: "a" as WorktreeId,
      worktreeRoot: root,
      commonDir: join(root, ".git") as AbsolutePath,
      remoteUrls: [],
      nodeVersion: "v24.0.0",
      log: (line) => logs.push(line),
      env,
    },
    env,
    daemonLive: () => "unknown",
    idleReleased: () => {},
    heartbeatMs: 40,
    ...(more.now === undefined ? {} : { now: more.now }),
  });
  onTestFinished(() => share.release());
  return { share, logs };
}

/** Rewrite machine `id`'s lease in the registry to worktree `x`, as another daemon's claim does. */
async function takeLease(id: string): Promise<void> {
  await changeMachinesSoon(env, (machines) =>
    machines.map((m) =>
      m.id === id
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
}

describe("a daemon that lost its lease while busy lets go when the run ends (row 026-98)", () => {
  it("closes the lane's channel on the first free activity() and claims another machine on the next reach()", async () => {
    const { share, logs } = open();
    let busy: string | null = "a remote run in flight";
    const sleeps: number[] = [];
    share.join({
      busy: () => busy,
      sleep: async (inner) => {
        sleeps.push(Date.now());
        await inner();
        return "slept";
      },
    });
    await share.reach();
    const first = share.current()?.id as string;

    await takeLease(first);
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    await pause(50);
    expect(sleeps).toHaveLength(0);

    // Still busy: activity() retries but closes nothing.
    share.activity();
    await pause(50);
    expect(sleeps).toHaveLength(0);

    // Run ends: the first free activity() closes the lane's channel once.
    busy = null;
    share.activity();
    await until(() => sleeps.length === 1, 1_000);
    expect(sleeps).toHaveLength(1);

    // Further activity() after it closed does not close again.
    share.activity();
    await pause(50);
    expect(sleeps).toHaveLength(1);

    // The next reach claims another machine.
    await share.reach();
    expect(share.current()?.id).not.toBe(first);
    expect(logs.some((l) => l.includes("no longer this worktree's; reaching another"))).toBe(true);
    expect(recordOf(first)?.lease?.worktreeId).toBe("x");
    expect(recordOf(share.current()?.id)?.lease?.worktreeId).toBe("a");
  });

  it("pin 1: activity() reads every lane's busy() only while a loss is remembered, and no extra clock calls", async () => {
    let nowCalls = 0;
    const { share, logs } = open({
      now: () => {
        nowCalls++;
        return Date.now();
      },
    });
    let busyA: string | null = "run in flight";
    let busyACalls = 0;
    let busyBCalls = 0;
    let sleepsA = 0;
    let sleepsB = 0;
    share.join({
      busy: () => {
        busyACalls++;
        return busyA;
      },
      sleep: async (inner) => {
        sleepsA++;
        await inner();
        return "slept";
      },
    });
    share.join({
      busy: () => {
        busyBCalls++;
        return null;
      },
      sleep: async (inner) => {
        sleepsB++;
        await inner();
        return "slept";
      },
    });
    await share.reach();
    const first = share.current()?.id as string;

    // With no loss remembered, activity() reads neither lane's busy() and calls now() once.
    busyACalls = 0;
    busyBCalls = 0;
    nowCalls = 0;
    share.activity();
    expect(nowCalls).toBe(1);
    await pause(30);
    expect(busyACalls).toBe(0);
    expect(busyBCalls).toBe(0);

    await takeLease(first);
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    await pause(50);

    // With a loss remembered, activity() reads every lane's busy() and only `last = now()`.
    busyACalls = 0;
    busyBCalls = 0;
    nowCalls = 0;
    share.activity();
    expect(nowCalls).toBe(1);
    await pause(50);
    expect(busyACalls).toBe(1);
    expect(busyBCalls).toBe(1);
    expect(sleepsA).toBe(0);
    expect(sleepsB).toBe(0);

    // Once free, activity() closes both lanes and drops the remembered loss.
    busyA = null;
    share.activity();
    await until(() => sleepsA === 1 && sleepsB === 1, 1_000);
    await pause(30);

    // After the loss is dropped, activity() reads nothing new again.
    busyACalls = 0;
    busyBCalls = 0;
    nowCalls = 0;
    share.activity();
    expect(nowCalls).toBe(1);
    await pause(30);
    expect(busyACalls).toBe(0);
    expect(busyBCalls).toBe(0);
  });

  it("pin 2: a reach that makes the share awake on the same machine again drops the memory", async () => {
    const { share, logs } = open();
    let busy: string | null = "a remote run in flight";
    let busyCalls = 0;
    const sleeps: number[] = [];
    share.join({
      busy: () => {
        busyCalls++;
        return busy;
      },
      sleep: async (inner) => {
        sleeps.push(Date.now());
        await inner();
        return "slept";
      },
    });
    await share.reach();
    const first = share.current()?.id as string;

    await takeLease(first);
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    await pause(50);
    expect(share.awake()).toBe(false);
    expect(sleeps).toHaveLength(0);

    // The lease becomes free again before the run ends, and a reach claims the same machine.
    await changeMachinesSoon(env, (machines) =>
      machines.map((m) => (m.id === first ? { ...m, lease: null, status: "sleeping" } : m)),
    );
    await share.reach();
    expect(share.current()?.id).toBe(first);
    expect(share.awake()).toBe(true);

    // The run ends: the remembered loss is dropped and activity() closes nothing.
    busy = null;
    busyCalls = 0;
    share.activity();
    await pause(50);
    expect(busyCalls).toBe(0);
    expect(sleeps).toHaveLength(0);
    expect(share.awake()).toBe(true);
  });

  it("closes at once when no lane is busy at the lease loss", async () => {
    const { share, logs } = open();
    let busyCalls = 0;
    const sleeps: number[] = [];
    share.join({
      busy: () => {
        busyCalls++;
        return null;
      },
      sleep: async (inner) => {
        sleeps.push(Date.now());
        await inner();
        return "slept";
      },
    });
    await share.reach();
    const first = share.current()?.id as string;

    await takeLease(first);
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    await until(() => sleeps.length === 1, 1_000);
    expect(sleeps).toHaveLength(1);

    // Nothing was remembered for activity().
    busyCalls = 0;
    share.activity();
    await pause(50);
    expect(busyCalls).toBe(0);
    expect(sleeps).toHaveLength(1);
  });

  it("runs only one retry in flight at a time and retries after a rejection", async () => {
    const { share, logs } = open();
    let attempts = 0;
    let secondEntered = false;
    let finishSecond: () => void = () => {};
    share.join({
      busy: () => null,
      sleep: async (inner) => {
        attempts++;
        if (attempts === 1) throw new Error("transient close failure");
        secondEntered = true;
        await new Promise<void>((done) => {
          finishSecond = done;
        });
        await inner();
        return "slept";
      },
    });
    await share.reach();
    const first = share.current()?.id as string;

    // First attempt inside leaseLost rejects; the loss is remembered.
    await takeLease(first);
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    await until(() => attempts === 1, 1_000);
    await pause(30);

    // Two activity() calls while the second attempt is in flight start only one retry.
    share.activity();
    await until(() => secondEntered, 1_000);
    share.activity();
    await pause(30);
    expect(attempts).toBe(2);

    finishSecond();
    await pause(50);

    // Settled as slept: later activity() does not retry again.
    share.activity();
    await pause(30);
    expect(attempts).toBe(2);
  });
  /*
   * Review 0.1.723 B1: the close of a lost lease runs over the lanes one after
   * another, and a lane's own close takes time (`lane.ts` awaits its host's
   * close). A reach that claims and wakes the same machine meanwhile makes the
   * rest of that close stale: it closes no further lane and not the master.
   */
  it("closes no further lane and no master once a reach claimed the same machine while the retry's close waited", async () => {
    const { share, logs } = open();
    let busy: string | null = "a remote run in flight";
    let entered = false;
    let resume: () => void = () => {};
    let finished = false;
    const laterSleeps: number[] = [];
    // Lanes close in the order they joined: the second one only after the first one's slow close.
    share.join({
      busy: () => busy,
      sleep: async (inner) => {
        entered = true;
        await new Promise<void>((done) => {
          resume = done;
        });
        await inner();
        finished = true;
        return "slept";
      },
    });
    share.join({
      busy: () => null,
      sleep: async (inner) => {
        laterSleeps.push(Date.now());
        await inner();
        return "slept";
      },
    });
    await share.reach();
    const first = share.current()?.id as string;
    await takeLease(first);
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    await pause(30);
    busy = null;
    share.activity();
    await until(() => entered, 1_000);

    // The lease is free again and a reach claims and wakes the same machine while the close waits.
    await changeMachinesSoon(env, (machines) =>
      machines.map((m) => (m.id === first ? { ...m, lease: null, status: "sleeping" } : m)),
    );
    await share.reach();
    expect(share.current()?.id).toBe(first);
    expect(share.awake()).toBe(true);
    expect(recordOf(first)?.lease?.worktreeId).toBe("a");

    const before = masterCloses.length;
    resume();
    await until(() => finished, 1_000);
    await pause(30);
    expect(masterCloses.length - before).toBe(0);
    expect(laterSleeps).toEqual([]);
    expect(share.awake()).toBe(true);
  });

  it("still closes every lane and the master when no reach came while the retry's close waited", async () => {
    const { share, logs } = open();
    let busy: string | null = "a remote run in flight";
    let resume: () => void = () => {};
    let entered = false;
    const laterSleeps: number[] = [];
    share.join({
      busy: () => busy,
      sleep: async (inner) => {
        entered = true;
        await new Promise<void>((done) => {
          resume = done;
        });
        await inner();
        return "slept";
      },
    });
    share.join({
      busy: () => null,
      sleep: async (inner) => {
        laterSleeps.push(Date.now());
        await inner();
        return "slept";
      },
    });
    await share.reach();
    const first = share.current()?.id as string;
    await takeLease(first);
    await until(() => logs.some((l) => /its lease was taken/.test(l)), 5_000);
    await pause(30);
    busy = null;
    const before = masterCloses.length;
    share.activity();
    await until(() => entered, 1_000);
    resume();
    await until(() => laterSleeps.length === 1, 1_000);
    await until(() => masterCloses.length - before === 1, 1_000);
    expect(share.awake()).toBe(false);
  });
});
