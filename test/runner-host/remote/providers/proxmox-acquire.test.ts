import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import {
  repositoryHash,
  repositoryTreeDir,
  treeDir,
} from "../../../../src/core/runner-host/remote/connect.js";
import { recordMachine } from "../../../../src/core/runner-host/remote/machines-store.js";
import {
  type MachineRequest,
  type RemoteMachine,
  recordOf,
} from "../../../../src/core/runner-host/remote/provider.js";
import { BootstrapAborted } from "../../../../src/core/runner-host/remote/providers/bootstrap/abort.js";
import { providerOf } from "../../../../src/core/runner-host/remote/providers/index.js";
import { createProxmoxProvider } from "../../../../src/core/runner-host/remote/providers/proxmox/index.js";
import {
  PROXMOX_TIMING,
  type ProxmoxState,
  type ProxmoxTiming,
} from "../../../../src/core/runner-host/remote/providers/proxmox/machine.js";
import type { AbsolutePath, WorktreeId } from "../../../../src/core/types/common.js";
import { fakeSshAt } from "./fake-ssh.js";
import { type GuestKind, type MockRequest, ProxmoxMock } from "./proxmox-api-mock.js";

/*
 * Spec 029 D6 (row 029-07): `proxmox` acquire against the stand-in API
 * and a fake `ssh` whose "guest" is a directory here. The git bundle is
 * real: made from a real repository, unpacked by real Git.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-proxmox-acquire-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const NODE_VERSION = "v99.1.2";
const FAST: ProxmoxTiming = {
  ...PROXMOX_TIMING,
  ipMs: { lxc: 2_000, qemu: 2_000 },
  ipPoll: { first: 5, max: 20 },
  sshReadyMs: 5_000,
  sshPoll: { first: 5, max: 20 },
  cloneJitter: { min: 1, max: 5 },
  retryJitter: { min: 1, max: 5 },
  taskPoll: { first: 5, max: 20, limit: 5_000 },
};
const provider = createProxmoxProvider(FAST);
const NAME = /^squeal-[0-9a-f]{8}-[a-z0-9]{6}$/;

let n = 0;

function repository(dir: string): AbsolutePath {
  const root = join(dir, "worktree");
  mkdirSync(join(root, "src"), { recursive: true });
  writeFileSync(join(root, "src", "a.ts"), "export const a = 1;\n");
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, "-c", "user.name=t", "-c", "user.email=t@t", ...args], {
      stdio: "pipe",
    });
  git("init", "-q");
  git("add", ".");
  git("commit", "-q", "-m", "first");
  return root as AbsolutePath;
}

async function setup(type: GuestKind, config: Record<string, unknown> = {}) {
  const dir = join(scratch, `s${++n}`);
  mkdirSync(dir);
  const mock = await ProxmoxMock.start({ dir });
  onTestFinished(() => mock.close());
  mock.defaultIp = "10.0.0.5";
  const template = mock.addTemplate(9000, type, "squeal-tpl");
  template.config[type === "qemu" ? "scsi0" : "rootfs"] = "local-lvm:base-9000-disk-0,size=8G";
  const ssh = fakeSshAt(dir);
  const env = {
    ...mock.env(),
    PATH: `${ssh.bin}:${process.env.PATH}`,
    HOME: join(dir, "no-home"),
    XDG_STATE_HOME: join(dir, "state"),
  };
  const log: string[] = [];
  const root = repository(dir);
  const node = join(ssh.bin, "remote-node");
  writeFileSync(node, `#!/bin/sh\necho ${NODE_VERSION}\n`, { mode: 0o755 });
  const request: MachineRequest = {
    repositoryKey: root,
    worktreeId: `wt-${n}` as WorktreeId,
    worktreeRoot: root,
    commonDir: join(root, ".git") as AbsolutePath,
    remoteUrls: [],
    nodeVersion: NODE_VERSION,
    log: (line) => log.push(line),
    env,
  };
  const full = {
    apiUrl: mock.url,
    pveNode: "pve2",
    tokenId: mock.tokenId,
    tls: { fingerprint: mock.certificates.fingerprint },
    guestType: type,
    template: 9000,
    pool: "squeal",
    node,
    cache: ".squeal-remote",
    ...config,
  };
  const writes = () =>
    mock.requests
      .filter((r) => r.method !== "GET")
      .map((r) => `${r.method} ${r.path.replace(/UPID:[^/]+/, "UPID")}`);
  const sent = (method: string, path: RegExp): MockRequest | undefined =>
    mock.requests.find((r) => r.method === method && path.test(r.path));
  return { dir, mock, ssh, env, log, request, config: full, writes, sent, template };
}

const stateOf = (machine: RemoteMachine) => machine.state as ProxmoxState;

describe("proxmox provider (D1, D9)", () => {
  it("is registered with its traits", () => {
    const p = providerOf("proxmox");
    expect(p).toMatchObject({
      kind: "proxmox",
      sharing: "always",
      defaults: { start: "on-demand", onSlowDisk: "warn" },
      replaceOnSlowDisk: false,
    });
    expect(p?.validate({ apiUrl: "https://pve:8006" })).toBe(
      '"pveNode" must be the Proxmox VE node name, such as "pve2"',
    );
  });
});

describe("proxmox acquire, fresh clone (D6.2 to D6.6)", () => {
  it("clones a QEMU VM, configures it with cloud-init, starts it and sends the git history", async () => {
    const s = await setup("qemu", { sshKeyPath: "KEY", cores: 4, memoryMb: 4096, cpu: "host" });
    const key = join(s.dir, "id_ed25519");
    writeFileSync(`${key}.pub`, "ssh-ed25519 AAAAC3Nz squeal@test\n");
    const machine = await provider.acquire(s.request, { ...s.config, sshKeyPath: key });
    const clone = s.sent("POST", /\/clone$/);
    expect(clone?.path).toBe("/nodes/pve2/qemu/9000/clone");
    expect(clone?.form).toEqual({
      newid: "100",
      name: expect.stringMatching(NAME),
      pool: "squeal",
      full: "0",
      description: `squeal-managed: id=proxmox:pve2:qemu:100 repo=${repositoryHash(s.request.repositoryKey).slice(0, 8)}`,
    });
    expect(clone?.form.name?.slice(7, 15)).toBe(
      repositoryHash(s.request.repositoryKey).slice(0, 8),
    );
    const config = s.sent("POST", /\/qemu\/100\/config$/)?.form;
    expect(config).toEqual({
      cores: "4",
      memory: "4096",
      cpu: "host",
      ciuser: "ubuntu",
      sshkeys: encodeURIComponent("ssh-ed25519 AAAAC3Nz squeal@test"),
      tags: "squeal",
    });
    expect(s.writes()).toEqual([
      "POST /nodes/pve2/qemu/9000/clone",
      "POST /nodes/pve2/qemu/100/config",
      "POST /nodes/pve2/qemu/100/status/start",
    ]);
    expect(machine.id).toBe("proxmox:pve2:qemu:100");
    expect(machine.provider).toBe("proxmox");
    expect(stateOf(machine)).toEqual({
      node: "pve2",
      vmid: 100,
      guestType: "qemu",
      pool: "squeal",
      knownHostsPath: join(s.dir, "state", "squeal", "known-hosts", "proxmox_pve2_qemu_100"),
      bootstrap: "git-bundle",
    });
    expect(machine.capabilities).toEqual({
      hasGitRepository: true,
      sleepOnIdle: true,
      ephemeralHostKey: true,
    });
    expect(machine.places).toEqual({
      node: join(s.ssh.bin, "remote-node"),
      cache: ".squeal-remote",
      tree: repositoryTreeDir(".squeal-remote", s.request.repositoryKey),
    });
    expect(machine.ssh.destination).toBe("ubuntu@10.0.0.5");
    expect(machine.ssh.args).toContain(`UserKnownHostsFile=${stateOf(machine).knownHostsPath}`);
    const remote = join(s.ssh.home, treeDir(machine.places, s.request.worktreeRoot), "root");
    const head = (root: string) =>
      execFileSync("git", ["-C", root, "rev-parse", "HEAD"]).toString();
    expect(head(remote)).toBe(head(s.request.worktreeRoot));
    expect(machine.gitCurrent?.()).toBe(true);
    expect(s.log).toEqual([
      "Proxmox guest proxmox:pve2:qemu:100 cloned from template 9000 (linked)",
      expect.stringMatching(
        /^Proxmox guest proxmox:pve2:qemu:100: git history sent at [0-9a-f]{40}$/,
      ),
    ]);
    for (const argv of s.ssh.argv()) expect(argv.join(" ")).not.toContain(s.mock.secret);
  });

  it("clones a container in full onto a storage, by template name, with no tags in the clone and no key", async () => {
    const s = await setup("lxc", {
      template: "squeal-tpl",
      clone: "full",
      storage: "local-lvm",
      bootstrap: "tree-sync",
    });
    const machine = await provider.acquire(s.request, s.config);
    expect(s.sent("POST", /\/clone$/)?.form).toMatchObject({
      hostname: expect.stringMatching(NAME),
      full: "1",
      storage: "local-lvm",
    });
    expect(s.sent("POST", /\/clone$/)?.form.tags).toBeUndefined();
    expect(s.sent("PUT", /\/lxc\/100\/config$/)?.form).toEqual({ tags: "squeal" });
    expect(s.mock.guests.get(100)?.config.tags).toBe("squeal");
    expect(machine.ssh.destination).toBe("root@10.0.0.5");
    expect(machine.capabilities.hasGitRepository).toBe(false);
    expect(machine.gitCurrent).toBeUndefined();
  });

  it.each([
    ["qemu", "scsi0"],
    ["lxc", "rootfs"],
  ] as const)("grows a %s root disk (%s) only when diskGb is larger", async (type, disk) => {
    const s = await setup(type, { diskGb: 20 });
    await provider.acquire(s.request, s.config);
    expect(s.sent("PUT", /\/resize$/)?.form).toEqual({ disk, size: "20G" });
    const small = await setup(type, { diskGb: 8 });
    await provider.acquire(small.request, small.config);
    expect(small.sent("PUT", /\/resize$/)).toBeUndefined();
  });

  it("ignores non-disk boot-order entries like net0 when resizing a QEMU clone (review 0.1.707 B1)", async () => {
    const grow = await setup("qemu", { diskGb: 20, bootstrap: "tree-sync" });
    const tpl = grow.mock.guests.get(9000);
    if (tpl !== undefined) {
      tpl.config = {
        ...tpl.config,
        boot: "order=net0;scsi0",
        net0: "virtio=BC:24:11:00:00:02,bridge=vmbr0",
        scsi0: "local-lvm:base-9000-disk-0,size=8G",
      };
    }
    const grown = await provider.acquire(grow.request, grow.config);
    expect(grown.id).toBe("proxmox:pve2:qemu:100");
    expect(grow.sent("PUT", /\/resize$/)?.form).toEqual({ disk: "scsi0", size: "20G" });
    expect(grow.mock.guests.has(100)).toBe(true);

    const keep = await setup("qemu", { diskGb: 8, bootstrap: "tree-sync" });
    const keepTpl = keep.mock.guests.get(9000);
    if (keepTpl !== undefined) {
      keepTpl.config = {
        ...keepTpl.config,
        boot: "order=ide2;net0;virtio0",
        ide2: "local-lvm:vm-9000-cloudinit,media=cdrom",
        net0: "virtio=BC:24:11:00:00:02,bridge=vmbr0",
        virtio0: "local-lvm:base-9000-disk-0,size=8G",
      };
      delete keepTpl.config.scsi0;
    }
    const kept = await provider.acquire(keep.request, keep.config);
    expect(kept.id).toBe("proxmox:pve2:qemu:100");
    expect(keep.sent("PUT", /\/resize$/)).toBeUndefined();
    expect(keep.mock.guests.has(100)).toBe(true);
  });

  it("warns once when TLS is not verified", async () => {
    const s = await setup("lxc", { tls: { insecure: true }, bootstrap: "tree-sync" });
    await provider.acquire(s.request, s.config);
    expect(s.log[0]).toBe(
      `Proxmox API ${s.mock.url}: TLS certificate not verified ("tls.insecure")`,
    );
  });
});

describe("proxmox acquire races (D6.3, D6.5)", () => {
  it("takes the next VMID when another clone took this one", async () => {
    const s = await setup("qemu", { bootstrap: "tree-sync" });
    s.mock.inject({
      method: "POST",
      path: /\/clone$/,
      status: 500,
      reason: "unable to create VM 100: config file already exists",
    });
    const machine = await provider.acquire(s.request, s.config);
    expect(machine.id).toBe("proxmox:pve2:qemu:101");
    expect(s.mock.requests.filter((r) => r.path === "/cluster/nextid").map((r) => r.query)).toEqual(
      [{}, {}, { vmid: "101" }],
    );
    expect(s.log[0]).toMatch(
      /^Proxmox clone to VMID 100 raced another \(.*config file already exists\); trying again$/,
    );
  });

  it("tries again while another clone holds the container template's lock, then gives up", async () => {
    const s = await setup("lxc", { bootstrap: "tree-sync" });
    s.mock.inject({ method: "POST", path: /\/clone$/, taskExit: "CT 9000 is locked (disk)" });
    expect((await provider.acquire(s.request, s.config)).id).toBe("proxmox:pve2:lxc:101");
    const t = await setup("lxc", { bootstrap: "tree-sync" });
    t.mock.inject({
      method: "POST",
      path: /\/clone$/,
      taskExit: "CT 9000 is locked (disk)",
      times: 6,
    });
    await expect(provider.acquire(t.request, t.config)).rejects.toThrow("CT 9000 is locked (disk)");
    expect(t.writes().filter((w) => w.endsWith("/clone"))).toHaveLength(6);
    expect(t.mock.guests.size).toBe(1);
  });

  it("does not retry a clone failure that is not a race", async () => {
    const s = await setup("qemu");
    s.mock.inject({
      method: "POST",
      path: /\/clone$/,
      status: 403,
      reason: "Permission check failed",
    });
    await expect(provider.acquire(s.request, s.config)).rejects.toThrow("Permission check failed");
    expect(s.writes()).toEqual(["POST /nodes/pve2/qemu/9000/clone"]);
  });

  it("configures again on a config lock", async () => {
    const s = await setup("qemu", { bootstrap: "tree-sync" });
    s.mock.inject({
      method: "POST",
      path: /\/qemu\/100\/config$/,
      taskExit: "can't lock file '/var/lock/qemu-server/lock-100.conf' - got timeout",
    });
    await provider.acquire(s.request, s.config);
    expect(s.writes().filter((w) => w.endsWith("/config"))).toHaveLength(2);
    expect(s.mock.guests.get(100)?.config.tags).toBe("squeal");
  });
});

describe("proxmox acquire cleanup and abort (D6.4, D6.6)", () => {
  it("cancels a clone in flight through its task when the exit begins, leaving no guest", async () => {
    const s = await setup("qemu");
    s.mock.taskMs = 60_000;
    const exit = new AbortController();
    s.mock.onRequest = (r) => {
      if (r.path.endsWith("/clone")) exit.abort();
    };
    await expect(
      provider.acquire({ ...s.request, signal: exit.signal }, s.config),
    ).rejects.toBeInstanceOf(BootstrapAborted);
    expect(s.writes()).toEqual([
      "POST /nodes/pve2/qemu/9000/clone",
      "DELETE /nodes/pve2/tasks/UPID",
    ]);
    expect(s.mock.guests.has(100)).toBe(false);
    expect(existsSync(join(s.dir, "state", "squeal", "known-hosts", "proxmox_pve2_qemu_100"))).toBe(
      false,
    );
    expect(s.log).toEqual([
      "Proxmox clone to proxmox:pve2:qemu:100 cancelled: the daemon's exit began",
    ]);
  });

  it("deletes a guest the clone made anyway before the exit was seen", async () => {
    const s = await setup("lxc");
    const exit = new AbortController();
    s.mock.onRequest = (r) => {
      if (/\/tasks\/.*vzclone.*\/status$/.test(r.path)) exit.abort();
    };
    await expect(provider.acquire({ ...s.request, signal: exit.signal }, s.config)).rejects.toThrow(
      "proxmox acquire stopped: the daemon's exit began",
    );
    expect(s.writes()).toEqual([
      "POST /nodes/pve2/lxc/9000/clone",
      "DELETE /nodes/pve2/tasks/UPID",
      "DELETE /nodes/pve2/lxc/100",
    ]);
    expect(s.sent("DELETE", /^\/nodes\/pve2\/lxc\/100$/)?.query).toEqual({ purge: "1" });
    expect(s.mock.guests.has(100)).toBe(false);
  });

  it("stops and purges a fresh guest whose start fails, and rejects with the failure", async () => {
    const s = await setup("qemu");
    s.mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "start failed: QEMU exited with code 1",
    });
    await expect(provider.acquire(s.request, s.config)).rejects.toThrow(
      "start failed: QEMU exited with code 1",
    );
    expect(s.writes().at(-1)).toBe("DELETE /nodes/pve2/qemu/100");
    expect(s.mock.guests.has(100)).toBe(false);
  });

  it("stops and purges a fresh guest when the exit begins during its bootstrap", async () => {
    const s = await setup("qemu");
    const exit = new AbortController();
    s.mock.onRequest = (r) => {
      if (r.path.endsWith("/agent/network-get-interfaces")) exit.abort();
    };
    await expect(
      provider.acquire({ ...s.request, signal: exit.signal }, s.config),
    ).rejects.toBeInstanceOf(BootstrapAborted);
    expect(s.writes().slice(-2)).toEqual([
      "POST /nodes/pve2/qemu/100/status/stop",
      "DELETE /nodes/pve2/qemu/100",
    ]);
    expect(s.mock.guests.has(100)).toBe(false);
    expect(s.log.at(-1)).toBe(
      "Proxmox guest proxmox:pve2:qemu:100: the daemon's exit began; deleted",
    );
  });
});

describe("proxmox acquire of the claimed guest (D6.1)", () => {
  async function claimed(type: GuestKind) {
    const s = await setup(type);
    const first = await provider.acquire(s.request, s.config);
    const record = recordOf(first, s.request, Date.now());
    recordMachine(record, s.env);
    s.mock.requests.length = 0;
    s.log.length = 0;
    return { ...s, first, claiming: { ...s.request, claimed: record } };
  }

  it("wakes a hibernated VM on its new address, with no clone and no second bundle", async () => {
    const s = await claimed("qemu");
    await s.first.sleep();
    const guest = s.mock.guests.get(100);
    if (guest !== undefined) guest.ip = "10.0.0.9";
    const sshBefore = s.ssh.argv().length;
    const again = await provider.acquire(s.claiming, s.config);
    expect(again.id).toBe(s.first.id);
    expect(again.ssh.destination).toBe("ubuntu@10.0.0.9");
    expect(s.writes()).toEqual([
      "POST /nodes/pve2/qemu/100/status/suspend",
      "POST /nodes/pve2/qemu/100/status/start",
    ]);
    const after = s.ssh
      .argv()
      .slice(sshBefore)
      .map((a) => a.at(-1) ?? "");
    expect(after.some((c) => c.includes("bundle unbundle"))).toBe(false);
    expect(s.log.at(-1)).toBe("Proxmox guest proxmox:pve2:qemu:100 reused (stopped before)");
  });

  it("clones another when the claimed guest is gone from its pool", async () => {
    const s = await claimed("lxc");
    s.mock.guests.delete(100);
    const again = await provider.acquire(s.claiming, s.config);
    expect(again.id).toBe("proxmox:pve2:lxc:100");
    expect(s.log[0]).toBe(
      'Proxmox guest proxmox:pve2:lxc:100 is gone from pool "squeal"; cloning another',
    );
    expect(s.writes()[0]).toBe("POST /nodes/pve2/lxc/9000/clone");
  });

  it("never deletes the claimed guest when its wake fails or the exit begins", async () => {
    const s = await claimed("lxc");
    await s.first.sleep();
    s.mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "startup for container '100' failed",
    });
    await expect(provider.acquire(s.claiming, s.config)).rejects.toThrow("startup for container");
    const exit = new AbortController();
    s.mock.onRequest = (r) => {
      if (r.path.endsWith("/status/start")) exit.abort();
    };
    await expect(
      provider.acquire({ ...s.claiming, signal: exit.signal }, s.config),
    ).rejects.toBeInstanceOf(BootstrapAborted);
    expect(s.writes().filter((w) => w.startsWith("DELETE /nodes/pve2/lxc"))).toEqual([]);
    expect(s.mock.guests.has(100)).toBe(true);
  });
});
