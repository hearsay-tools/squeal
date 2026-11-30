import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { DiskProbe } from "../../../src/core/runner-host/remote/disk-check.js";
import { DiskRefusal } from "../../../src/core/runner-host/remote/disk-recheck.js";
import {
  FreshMachine,
  type MachineShare,
} from "../../../src/core/runner-host/remote/machine-share.js";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { disk } from "./command-machine-fixture.js";
import { cloud, resetCloud } from "./share-fixture.js";

/*
 * Review 0.1.676 B1 (row 026-59; spec 026 D15.3, D15.5): a slow machine
 * whose removal failed is removed again at the exit only through this
 * worktree's registry claim on it. Once its idle sleep let the lease go,
 * another worktree may claim it; that worktree's record and machine then
 * survive every exit of the first. The machines are a fake cloud's.
 */

vi.mock("../../../src/core/runner-host/remote/providers/index.js", async () => {
  const { fakeProviderOf } = await import("./share-fixture.js");
  return { providerOf: fakeProviderOf, PROVIDER_KINDS: ["command", "ssh"] };
});

const { shareMachine } = await import("../../../src/core/runner-host/remote/machine-share.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-removal-fence-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let dir = "";
let env: NodeJS.ProcessEnv = {};

const recordOf = (id: string | undefined) => readMachines(env).machines.find((m) => m.id === id);

beforeEach(() => {
  dir = mkdtempSync(join(scratch, "w-"));
  env = { XDG_STATE_HOME: join(dir, "state"), HOME: dir, PATH: process.env.PATH };
  resetCloud((id) => recordOf(id)?.lease?.worktreeId ?? null);
});

/** Worktree `name`'s share of a `command` lane that refuses a slow disk; its disk answers `disks` in turn. */
function open(name: string, disks: readonly DiskProbe[] = [disk(0.5)]) {
  const root = join(dir, name) as AbsolutePath;
  mkdirSync(root, { recursive: true });
  const share: MachineShare = shareMachine({
    lane: {
      provider: "command",
      providerConfig: {},
      runners: ["vitest"],
      lanes: ["background"],
      planning: "remote",
      coverage: "off",
      environmentMode: "match-local",
      diskCheck: { enabled: true, maxWriteMs: 10, onSlowDisk: "refuse" },
      whenLost: "not-run",
      node: "node",
      cache: ".cache",
      idleSleepMinutes: 0,
    },
    request: {
      repositoryKey: "git@example.test:team/repo.git",
      worktreeId: name as WorktreeId,
      worktreeRoot: root,
      commonDir: join(root, ".git") as AbsolutePath,
      remoteUrls: [],
      nodeVersion: "v24.0.0",
      log: () => {},
      env,
    },
    env,
    daemonLive: () => "unknown",
  });
  onTestFinished(() => share.release());
  let probes = 0;
  const probe = async () => disks[Math.min(++probes, disks.length) - 1] as DiskProbe;
  return {
    share,
    /** Reaches the machine and checks its disk: the machine's id and the check's rejection. */
    check: async () => {
      const { machine } = await share.reach();
      const error = await share.checkDisk(machine, probe).then(
        () => null,
        (e: unknown) => e,
      );
      return { id: machine.id, error };
    },
  };
}

const kept = (error: unknown) => error instanceof DiskRefusal && !(error instanceof FreshMachine);

/** A's machine: healthy at acquire, slow at the wake after an idle release, its removal failing then. */
async function failedRemovalAfterWake() {
  const a = open("a", [disk(0.5), disk(40)]);
  const first = await a.check();
  expect(first.error).toBeNull();
  expect((await a.share.sleep()).kind).toBe("slept");
  cloud.removalFails = 1;
  const woken = await a.check();
  expect(woken.id).toBe(first.id);
  expect(kept(woken.error)).toBe(true);
  expect(cloud.calls).toContain(`release ${first.id} worktree-removed`);
  return { a, id: first.id };
}

describe("a failed removal's retry is fenced by the registry (review 0.1.676 B1)", () => {
  it("never removes or forgets a machine another worktree claimed after the idle sleep", async () => {
    const { a, id } = await failedRemovalAfterWake();
    expect((await a.share.sleep()).kind).toBe("slept");
    expect(recordOf(id)).toMatchObject({ status: "sleeping", lease: null });
    // B claims the machine A let go, and has work there.
    const b = open("b");
    expect(await b.check()).toEqual({ id, error: null });
    expect(recordOf(id)?.lease?.worktreeId).toBe("b");
    const before = cloud.calls.length;
    await a.share.release();
    expect(cloud.calls.slice(before)).toEqual([]);
    expect(recordOf(id)).toMatchObject({ status: "awake", lease: { worktreeId: "b" } });
    expect(b.share.current()?.id).toBe(id);
  });

  it("removes and forgets it at the exit while the worktree still holds its lease", async () => {
    const { a, id } = await failedRemovalAfterWake();
    await a.share.release();
    expect(cloud.calls.filter((c) => c === `release ${id} worktree-removed`)).toHaveLength(2);
    expect(recordOf(id)).toBeUndefined();
  });

  it("removes it at the exit after the idle sleep while no other worktree took it", async () => {
    const { a, id } = await failedRemovalAfterWake();
    expect((await a.share.sleep()).kind).toBe("slept");
    await a.share.release();
    expect(cloud.calls.filter((c) => c === `release ${id} worktree-removed`)).toHaveLength(2);
    expect(recordOf(id)).toBeUndefined();
  });

  it("keeps it claimed deleting when the exit's removal fails too, for the next prune", async () => {
    const { a, id } = await failedRemovalAfterWake();
    cloud.removalFails = 1;
    await a.share.release();
    expect(recordOf(id)).toMatchObject({ status: "deleting" });
    // No other worktree claims a machine claimed for deletion.
    const b = open("b");
    expect((await b.check()).id).not.toBe(id);
  });

  it("drops the removal when a later measure of the same machine finds its disk healthy", async () => {
    const a = open("a", [disk(40), disk(0.5)]);
    cloud.removalFails = 1;
    const slow = await a.check();
    expect(kept(slow.error)).toBe(true);
    expect((await a.share.sleep()).kind).toBe("slept");
    expect(await a.check()).toEqual({ id: slow.id, error: null });
    await a.share.release();
    expect(cloud.calls.filter((c) => c.endsWith("worktree-removed"))).toHaveLength(1);
    expect(cloud.calls.at(-1)).toBe(`release ${slow.id} daemon-exit`);
    expect(recordOf(slow.id)).toMatchObject({ status: "detached", lease: null });
  });
});
