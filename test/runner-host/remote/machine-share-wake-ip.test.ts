import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished, vi } from "vitest";
import type { RemoteMachine } from "../../../src/core/runner-host/remote/provider.js";
import type { SshTarget } from "../../../src/core/runner-host/remote/ssh.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/*
 * Spec 029 D3 (row 029-03): a machine whose wake moved it (a guest that
 * came back at a new address) is reached at the new address from then on:
 * the shared connection to the old one is closed, the next `ssh` names the
 * new one, and `remote-machines.json` records it, for a machine of one
 * worktree and for a leased one alike. A wake that did not move it closes
 * nothing and writes no target. `lost()` closes the shared connection.
 *
 * The machines' targets use the user's `ssh` (no `ssh` program named), so
 * they are multiplexed; a fake `ssh` first on the targets' PATH logs each
 * call, and the test makes the master's socket file it checks for.
 */

const fakes = vi.hoisted(() => {
  /** The targets each wake resolves, in turn; `undefined`: not moved. */
  const wakes: (SshTarget | undefined)[] = [];
  const machine = (kind: string, id: string, ssh: SshTarget, liveGetter = false): RemoteMachine => {
    let current = ssh;
    return {
      id,
      provider: kind,
      get ssh() {
        return current;
      },
      places: { node: "node", cache: ".cache" },
      capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
      wake: async () => {
        const next = wakes.shift();
        if (liveGetter && next !== undefined) current = next;
        return next;
      },
      sleep: async () => {},
      release: async () => {},
    };
  };
  const first: { ssh: SshTarget } = { ssh: { destination: "10.0.0.1" } };
  const provider = (kind: string, sharing: "always" | "never", liveGetter = false) => ({
    kind,
    sharing,
    template: () => "t",
    defaults: { start: "eager" as const, onSlowDisk: "warn" as const },
    replaceOnSlowDisk: false,
    validate: () => null,
    acquire: async (request: { worktreeId: string; claimed?: { id: string } }) =>
      machine(kind, request.claimed?.id ?? `${kind}:${request.worktreeId}`, first.ssh, liveGetter),
    reattach: () => {
      throw new Error("no reattach here");
    },
  });
  return {
    wakes,
    first,
    providers: {
      "fake-own": provider("fake-own", "never"),
      "fake-leased": provider("fake-leased", "always"),
      "fake-live-getter": provider("fake-live-getter", "always", true),
    } as Record<string, ReturnType<typeof provider>>,
  };
});

vi.mock("../../../src/core/runner-host/remote/providers/index.js", () => ({
  providerOf: (kind: string) => fakes.providers[kind] ?? null,
  PROVIDER_KINDS: Object.keys(fakes.providers),
}));

const { shareMachine } = await import("../../../src/core/runner-host/remote/machine-share.js");
const { readMachines } = await import("../../../src/core/runner-host/remote/machines-store.js");
const { controlSocket } = await import("../../../src/core/runner-host/remote/ssh.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-wake-ip-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;

function share(kind: "fake-own" | "fake-leased" | "fake-live-getter") {
  const dir = mkdtempSync(join(scratch, "w-"));
  const calls = join(dir, "ssh-calls");
  writeFileSync(join(dir, "ssh"), `#!/bin/sh\necho "$*" >> ${JSON.stringify(calls)}\n`);
  chmodSync(join(dir, "ssh"), 0o755);
  const sshEnv = { PATH: `${dir}:${process.env.PATH ?? ""}` };
  fakes.first.ssh = { destination: "10.0.0.1", args: ["-p", "22"], env: sshEnv };
  fakes.wakes.length = 0;
  const env = { XDG_STATE_HOME: join(dir, "state"), HOME: dir, PATH: process.env.PATH };
  const worktreeId = `w${++n}`;
  const s = shareMachine({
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
    },
    request: {
      repositoryKey: dir,
      worktreeId: worktreeId as never,
      worktreeRoot: dir as AbsolutePath,
      commonDir: join(dir, ".git") as AbsolutePath,
      remoteUrls: [],
      nodeVersion: "v24.0.0",
      log: () => {},
      env,
    },
    env,
  });
  const id = `${kind}:${worktreeId}`;
  const socket = controlSocket(fakes.first.ssh, id, dir);
  if (socket === null) throw new Error("no ControlMaster socket on this platform");
  onTestFinished(async () => {
    await s.release();
    rmSync(socket, { force: true });
  });
  return {
    share: s,
    id,
    socket,
    sshEnv,
    /** The shared connection's socket, as an open master leaves it. */
    master: () => writeFileSync(socket, ""),
    calls: () => (existsSync(calls) ? readFileSync(calls, "utf8").trim().split("\n") : []),
    record: () => readMachines(env).machines.find((m) => m.id === id),
  };
}

const exitOf = (destination: string, args: string[], socket: string) =>
  [...args, "-o", `ControlPath=${socket}`, "-O", "exit", destination].join(" ");

describe.each(["fake-own", "fake-leased", "fake-live-getter"] as const)(
  "a wake that moved a %s machine (spec 029 D3.2)",
  (kind) => {
    it("closes the old master, reaches the new address and records it", async () => {
      const s = share(kind);
      const first = await s.share.reach();
      expect(first.ssh.destination).toBe("10.0.0.1");
      expect(s.record()?.destination).toBe("10.0.0.1");
      expect(await s.share.sleep()).toMatchObject({ kind: "slept" });
      // The sleep closed the master; one is open again before the wake, as a guest's would linger.
      s.master();
      const before = s.calls().length;
      const moved: SshTarget = { destination: "10.0.0.2", args: ["-p", "2222"], env: s.sshEnv };
      fakes.wakes.push(moved);
      const second = await s.share.reach();
      expect(second.ssh.destination).toBe("10.0.0.2");
      expect(second.ssh.args?.slice(0, 2)).toEqual(["-p", "2222"]);
      // The same socket: it is keyed by machine and worktree, not by address.
      expect(second.ssh.args).toContain(`ControlPath=${s.socket}`);
      expect(s.calls().slice(before)).toEqual([exitOf("10.0.0.1", ["-p", "22"], s.socket)]);
      const record = s.record();
      expect(record?.destination).toBe("10.0.0.2");
      expect(record?.sshArgs).toEqual(["-p", "2222"]);
      expect(record?.status).toBe("awake");
    });

    it("closes nothing and keeps the record when the wake did not move it", async () => {
      const s = share(kind);
      await s.share.reach();
      expect(await s.share.sleep()).toMatchObject({ kind: "slept" });
      s.master();
      const before = s.calls().length;
      // Resolved as acquired: the same address and flags are no move.
      fakes.wakes.push({ destination: "10.0.0.1", args: ["-p", "22"], env: s.sshEnv });
      const again = await s.share.reach();
      expect(again.ssh.destination).toBe("10.0.0.1");
      expect(s.calls().slice(before)).toEqual([]);
      expect(s.record()).toMatchObject({ destination: "10.0.0.1", sshArgs: ["-p", "22"] });
    });
  },
);

describe("a lost machine (spec 029 D3.3)", () => {
  it("closes its shared connection, and the next reach waits for the close", async () => {
    const s = share("fake-own");
    await s.share.reach();
    s.master();
    s.share.lost();
    expect(s.share.awake()).toBe(false);
    await vi.waitFor(() => expect(s.calls()).toEqual([exitOf("10.0.0.1", ["-p", "22"], s.socket)]));
    const again = await s.share.reach();
    expect(again.ssh.destination).toBe("10.0.0.1");
    expect(s.share.awake()).toBe(true);
  });
});
