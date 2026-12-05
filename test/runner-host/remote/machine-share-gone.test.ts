import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { MachineGone } from "../../../src/core/runner-host/remote/machine-gone.js";
import type { MachineShare } from "../../../src/core/runner-host/remote/machine-share.js";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import type { MachineRecord } from "../../../src/core/runner-host/remote/provider.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { cloud, resetCloud } from "./share-fixture.js";

/*
 * Row 026-108 S1 (#343; spec 026 D7.3.4, D15.3): a share keeps the machine
 * it reached. When that machine's wake proves it gone (`MachineGone`), the
 * share drops it and its record and lets its lease go, so its next reach
 * acquires another; before, every later reach woke the same deleted machine
 * and none acquired (`research/probes/issue-343/reach.mjs`: 3 wakes, 0
 * acquires). A wake that fails for another reason keeps the machine.
 */

vi.mock("../../../src/core/runner-host/remote/providers/index.js", async () => {
  const { fakeProviderOf } = await import("./share-fixture.js");
  return { providerOf: fakeProviderOf, PROVIDER_KINDS: ["command", "ssh"] };
});

const { shareMachine } = await import("../../../src/core/runner-host/remote/machine-share.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-share-gone-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const REPO = "git@example.test:team/repo.git";
let dir = "";
let env: NodeJS.ProcessEnv = {};

const records = (): readonly MachineRecord[] => readMachines(env).machines;
const recordOf = (id: string | undefined) => records().find((m) => m.id === id);

beforeEach(() => {
  dir = mkdtempSync(join(scratch, "w-"));
  env = { XDG_STATE_HOME: join(dir, "state"), HOME: dir, PATH: process.env.PATH };
  resetCloud((id) => recordOf(id)?.lease?.worktreeId ?? null);
});

/** Worktree `a`'s share on a `kind` lane: `command` machines are leased, `ssh` ones are not. */
function open(kind: "command" | "ssh"): { share: MachineShare; logs: string[] } {
  const root = join(dir, "a") as AbsolutePath;
  mkdirSync(root, { recursive: true });
  const logs: string[] = [];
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
  });
  onTestFinished(() => share.release());
  return { share, logs };
}

describe.each(["command", "ssh"] as const)("a %s machine whose wake proves it gone", (kind) => {
  it("is dropped with its record, and the next reach acquires another", async () => {
    const { share, logs } = open(kind);
    await share.reach();
    const first = share.current()?.id as string;
    expect(recordOf(first)).toBeDefined();
    // The lane lost it; the provider deleted it meanwhile.
    share.lost();
    cloud.gone.add(first);

    await expect(share.reach()).rejects.toBeInstanceOf(MachineGone);
    expect(share.current()).toBeNull();
    expect(recordOf(first)).toBeUndefined();
    expect(logs.some((l) => l.includes(`remote machine ${first} is gone`))).toBe(true);

    const { machine } = await share.reach();
    expect(machine.id).not.toBe(first);
    expect(cloud.calls.filter((c) => c === `wake ${first}`)).toHaveLength(1);
    expect(cloud.calls.at(-1)).toBe(`acquire ${machine.id}`);
    expect(recordOf(machine.id)).toMatchObject({ status: "awake" });
    if (kind === "command") expect(recordOf(machine.id)?.lease?.worktreeId).toBe("a");
  });

  it("is kept when its wake fails for another reason: the next reach wakes it again", async () => {
    const { share } = open(kind);
    await share.reach();
    const first = share.current()?.id as string;
    share.lost();
    cloud.unwakeable.add(first);

    await expect(share.reach()).rejects.toThrow("HTTP 502");
    expect(share.current()?.id).toBe(first);
    expect(recordOf(first)).toBeDefined();

    cloud.unwakeable.delete(first);
    const { machine } = await share.reach();
    expect(machine.id).toBe(first);
    expect(cloud.calls.filter((c) => c.startsWith("acquire"))).toHaveLength(1);
    expect(cloud.calls.filter((c) => c === `wake ${first}`)).toHaveLength(2);
  });
});
