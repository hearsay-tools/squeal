import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import type { CliIo } from "../../../../src/cli/main.js";
import { remoteCommand } from "../../../../src/cli/remote.js";
import {
  readMachines,
  recordMachine,
} from "../../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../../src/core/runner-host/remote/presence.js";
import type { MachineRecord } from "../../../../src/core/runner-host/remote/provider.js";
import { providerOf } from "../../../../src/core/runner-host/remote/providers/index.js";
import { knownHostsPathOf } from "../../../../src/core/runner-host/remote/providers/proxmox/machine.js";
import { remoteSettingsPath } from "../../../../src/core/runner-host/remote/settings.js";
import type { AbsolutePath, WorktreeId } from "../../../../src/core/types/common.js";
import { type GuestKind, ProxmoxMock } from "./proxmox-api-mock.js";

/*
 * Spec 029 D7.8, D9 (row 029-07): `squeal remote list`, `sleep` and
 * `prune` reach a Proxmox guest with no daemon, by `reattach` from its
 * record in `remote-machines.json` and its lane in `remote.json`, through
 * the API alone.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-proxmox-cli-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;

async function user(type: GuestKind = "qemu") {
  const dir = join(scratch, `u${++n}`);
  mkdirSync(dir);
  const mock = await ProxmoxMock.start({ dir });
  onTestFinished(() => mock.close());
  const env = {
    XDG_CONFIG_HOME: join(dir, "config"),
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: process.env.PATH,
    ...mock.env(),
  };
  mkdirSync(join(dir, "config", "squeal"), { recursive: true });
  const providerConfig = {
    apiUrl: mock.url,
    pveNode: "pve2",
    tokenId: mock.tokenId,
    tls: { caFile: mock.certificates.caFile, serverName: "pve2" },
    guestType: type,
    template: 9000,
    pool: "squeal",
  };
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({ repositories: { "/repo": { provider: "proxmox", providerConfig } } }),
  );
  const worktree = join(dir, "worktree");
  mkdirSync(worktree, { recursive: true });
  const track = (vmid: number, worktreeRoot: string, over: Partial<MachineRecord> = {}) => {
    const id = `proxmox:pve2:${type}:${vmid}`;
    const knownHostsPath = knownHostsPathOf(id, env);
    writeFileSync(knownHostsPath, `10.0.0.${vmid % 200} ssh-ed25519 AAAA\n`);
    recordMachine(
      {
        provider: "proxmox",
        id,
        worktreeId: `w${vmid}` as WorktreeId,
        worktreeRoot: worktreeRoot as AbsolutePath,
        repositoryKey: "/repo",
        destination: `ubuntu@10.0.0.${vmid % 200}`,
        sshArgs: ["-o", `UserKnownHostsFile=${knownHostsPath}`],
        places: { node: "node", cache: ".squeal-remote" },
        capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
        state: {
          node: "pve2",
          vmid,
          guestType: type,
          pool: "squeal",
          knownHostsPath,
          bootstrap: "git-bundle",
        },
        status: "awake",
        createdAt: 1,
        lastUsedAt: 2,
        template: providerOf("proxmox")?.template(providerConfig) ?? "",
        ...over,
      },
      env,
    );
    return knownHostsPath;
  };
  return { mock, env, worktree, gone: join(dir, "removed"), track };
}

async function remote(args: string[], env: NodeJS.ProcessEnv) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (t) => {
      stdout += t;
    },
    stderr: (t) => {
      stderr += t;
    },
    cwd: scratch,
    env,
  };
  const code = await remoteCommand(args, io, { ask: async () => null });
  return { code, stdout, stderr };
}

const writes = (mock: ProxmoxMock) =>
  mock.requests.filter((r) => r.method !== "GET").map((r) => `${r.method} ${r.path}`);

describe("squeal remote list|sleep|prune on proxmox (row 029-07)", () => {
  it("list names the provider and the guest", async () => {
    const u = await user();
    u.mock.addGuest({ vmid: 117, type: "qemu", status: "running" });
    u.track(117, u.worktree);
    const out = await remote(["list"], u.env);
    expect(out.code).toBe(0);
    expect(out.stdout).toContain("proxmox:pve2:qemu:117");
    expect(out.stdout).toContain("proxmox");
    expect(u.mock.requests).toEqual([]);
  });

  it("sleep hibernates the worktree's VM through the API, and records it", async () => {
    const u = await user();
    const guest = u.mock.addGuest({ vmid: 117, type: "qemu", status: "running" });
    u.track(117, u.worktree);
    const out = await remote(["sleep", u.worktree], u.env);
    expect(out).toEqual({ code: 0, stdout: "proxmox:pve2:qemu:117: asked to sleep\n", stderr: "" });
    expect(writes(u.mock)).toEqual(["POST /nodes/pve2/qemu/117/status/suspend"]);
    expect(guest.config.lock).toBe("suspended");
    expect(readMachines(u.env).machines[0]?.status).toBe("sleeping");
  });

  it("prune purges the unleased container of a removed worktree and forgets it; the other stays", async () => {
    const u = await user("lxc");
    u.mock.addGuest({ vmid: 120, type: "lxc", status: "running" });
    u.mock.addGuest({ vmid: 121, type: "lxc", status: "stopped" });
    const detached = (minutes: number): Partial<MachineRecord> => ({
      status: "detached",
      lastUsedAt: Date.now() - minutes * 60_000,
      detachedAt: Date.now() - minutes * 60_000,
      scope: machineScope(),
    });
    const removed = u.track(120, u.gone, detached(1));
    const kept = u.track(121, u.worktree, detached(30));
    const out = await remote(["prune"], u.env);
    expect(out.code).toBe(0);
    expect(out.stdout).toBe(
      `released proxmox:pve2:lxc:120 (proxmox) of removed worktree ${u.gone}, unleased, over keep 1 for its repository and template\n`,
    );
    expect(writes(u.mock)).toEqual([
      "POST /nodes/pve2/lxc/120/status/stop",
      "DELETE /nodes/pve2/lxc/120",
    ]);
    expect([...u.mock.guests.keys()]).toEqual([121]);
    expect(existsSync(removed)).toBe(false);
    expect(existsSync(kept)).toBe(true);
    expect(readMachines(u.env).machines.map((m) => m.id)).toEqual(["proxmox:pve2:lxc:121"]);
  });

  it("prune of a guest already gone from the pool forgets it and its known_hosts", async () => {
    const u = await user();
    const hosts = u.track(130, u.gone);
    const out = await remote(["prune"], u.env);
    expect(out.code).toBe(0);
    expect(writes(u.mock)).toEqual([]);
    expect(readMachines(u.env).machines).toEqual([]);
    expect(existsSync(hosts)).toBe(false);
  });

  it("reattach of a record naming no guest is unusable, and never throws", async () => {
    const u = await user();
    u.track(140, u.worktree, { state: { vmid: "x" } });
    const [record] = readMachines(u.env).machines;
    const machine = providerOf("proxmox")?.reattach(record as MachineRecord, {}, u.env);
    expect(machine?.provider).toBe("proxmox");
    await expect(machine?.sleep()).rejects.toThrow(
      "proxmox:pve2:qemu:140: its record names no Proxmox guest",
    );
    const out = await remote(["sleep", u.worktree], u.env);
    expect(out.code).not.toBe(0);
    expect(out.stderr).toContain("its record names no Proxmox guest");
  });
});
