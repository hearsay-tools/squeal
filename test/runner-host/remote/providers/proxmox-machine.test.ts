import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished, vi } from "vitest";
import { MachineGone } from "../../../../src/core/runner-host/remote/machine-gone.js";
import { machinesPath } from "../../../../src/core/runner-host/remote/machines-store.js";
import { proxmoxSettings } from "../../../../src/core/runner-host/remote/providers/proxmox/config.js";
import {
  discoverIp,
  fromLxc,
  fromQemu,
  net0Of,
  pickIp,
} from "../../../../src/core/runner-host/remote/providers/proxmox/ip.js";
import {
  apiOf,
  knownHostsPathOf,
  PROXMOX_TIMING,
  ProxmoxGoneError,
  type ProxmoxState,
  type ProxmoxTiming,
  proxmoxMachine,
  proxmoxSsh,
} from "../../../../src/core/runner-host/remote/providers/proxmox/machine.js";
import { fakeSshAt } from "./fake-ssh.js";
import { type GuestKind, ProxmoxMock } from "./proxmox-api-mock.js";

/*
 * Spec 029 D7 (row 029-07): a Proxmox guest's address, SSH target, sleep,
 * wake and release, against the stand-in API and a fake `ssh`.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-proxmox-machine-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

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

let n = 0;

async function world(type: GuestKind, config: Record<string, unknown> = {}) {
  const dir = join(scratch, `w${++n}`);
  mkdirSync(dir);
  const mock = await ProxmoxMock.start({ dir });
  onTestFinished(() => mock.close());
  const ssh = fakeSshAt(dir);
  const env = {
    ...mock.env(),
    PATH: `${ssh.bin}:${process.env.PATH}`,
    XDG_STATE_HOME: join(dir, "state"),
  };
  const settings = proxmoxSettings({
    apiUrl: mock.url,
    pveNode: "pve2",
    tokenId: mock.tokenId,
    tls: { fingerprint: mock.certificates.fingerprint },
    guestType: type,
    template: 9000,
    pool: "squeal",
    ...config,
  });
  const guest = mock.addGuest({ vmid: 117, type, status: "running", ip: "10.0.0.5" });
  const knownHostsPath = knownHostsPathOf(`proxmox:pve2:${type}:117`, env);
  writeFileSync(knownHostsPath, "10.0.0.5 ssh-ed25519 AAAA\n");
  const state: ProxmoxState = {
    node: "pve2",
    vmid: 117,
    guestType: type,
    pool: "squeal",
    knownHostsPath,
    bootstrap: "tree-sync",
  };
  const machine = proxmoxMachine({
    settings,
    state,
    env,
    ssh: proxmoxSsh(settings, "10.0.0.5", knownHostsPath, env),
    places: { node: "node", cache: ".squeal-remote" },
    hasGitRepository: false,
    git: null,
    timing: FAST,
  });
  const api = apiOf(settings, env, FAST);
  const writes = () =>
    mock.requests
      .filter((r) => r.method !== "GET")
      .map((r) => {
        const args = { ...r.query, ...r.form };
        return `${r.method} ${r.path}${Object.keys(args).length > 0 ? ` ${JSON.stringify(args)}` : ""}`;
      });
  return { mock, ssh, env, settings, guest, state, machine, api, knownHostsPath, writes };
}

const lxc = (name: string, inet?: string, hwaddr?: string) => ({
  name,
  ...(inet === undefined ? {} : { inet }),
  ...(hwaddr === undefined ? {} : { hwaddr }),
});

describe("pickIp (D7.2)", () => {
  it("leaves out loopback, Docker, bridge and veth interfaces and link-local addresses", () => {
    const found = fromLxc([
      lxc("lo", "127.0.0.1/8"),
      lxc("docker0", "172.17.0.1/16"),
      lxc("br-1a2b", "172.18.0.1/16"),
      lxc("veth9f", "172.19.0.1/16"),
      lxc("eth1", "169.254.3.4/16"),
      lxc("eth0", "10.0.0.5/24"),
    ]);
    expect(found.at(-1)).toEqual({ name: "eth0", addresses: ["10.0.0.5"] });
    expect(pickIp(found)).toBe("10.0.0.5");
  });

  it("takes the address inside ipFilter on any interface, and none when no address is inside", () => {
    const found = fromLxc([lxc("eth0", "10.0.0.5/24"), lxc("eth1", "192.168.7.20/24")]);
    expect(pickIp(found, "192.168.7.0/24")).toBe("192.168.7.20");
    expect(pickIp(found, "172.16.0.0/12")).toBeNull();
  });

  it("prefers net0's interface by its MAC, else the first usable one", () => {
    const found = fromQemu([
      {
        name: "ens19",
        "hardware-address": "bc:24:11:00:00:09",
        "ip-addresses": [{ "ip-address-type": "ipv4", "ip-address": "10.9.0.2" }],
      },
      {
        name: "ens18",
        "hardware-address": "bc:24:11:00:00:02",
        "ip-addresses": [
          { "ip-address-type": "ipv6", "ip-address": "fe80::1" },
          { "ip-address-type": "ipv4", "ip-address": "10.0.0.7" },
        ],
      },
    ]);
    expect(
      pickIp(found, undefined, net0Of({ net0: "virtio=BC:24:11:00:00:02,bridge=vmbr0" })),
    ).toBe("10.0.0.7");
    expect(pickIp(found)).toBe("10.9.0.2");
    expect(
      pickIp(
        fromQemu([
          {
            name: "lo",
            "ip-addresses": [{ "ip-address-type": "ipv4", "ip-address": "127.0.0.1" }],
          },
        ]),
      ),
    ).toBeNull();
  });

  it("reads net0 of a VM and of a container", () => {
    expect(net0Of({ net0: "virtio=BC:24:11:AA:BB:CC,bridge=vmbr0,firewall=1" })).toEqual({
      mac: "BC:24:11:AA:BB:CC",
    });
    expect(net0Of({ net0: "name=eth0,bridge=vmbr0,hwaddr=BC:24:11:00:00:01,ip=dhcp" })).toEqual({
      mac: "BC:24:11:00:00:01",
      name: "eth0",
    });
    expect(net0Of(null)).toEqual({});
  });
});

/**
 * A `Date.now` that stands still until `uncutUntilFirst`'s method first
 * resolves, then runs on from there; calls made while it stands get no
 * abort signal, so a deadline cannot cut them before it starts.
 */
function heldClock() {
  const real = Date.now.bind(Date);
  const from = real();
  let shift: number | null = null;
  const spy = vi
    .spyOn(Date, "now")
    .mockImplementation(() => (shift === null ? from : real() - shift));
  onTestFinished(() => spy.mockRestore());
  return {
    uncutUntilFirst<T extends object>(api: T, method: keyof T): T {
      return new Proxy(api, {
        get(target, key, receiver) {
          const value = Reflect.get(target, key, receiver);
          if (typeof value !== "function") return value;
          return async (...args: unknown[]) => {
            if (shift !== null) return value.apply(target, args);
            const uncut = args.map((arg) => (arg instanceof AbortSignal ? undefined : arg));
            try {
              return await value.apply(target, uncut);
            } finally {
              if (key === method && shift === null) shift = real() - from;
            }
          };
        },
      });
    },
  };
}

describe("discoverIp (D7.2)", () => {
  it("waits for a VM's guest agent, then reads its address", async () => {
    const w = await world("qemu");
    w.guest.agent = false;
    let polls = 0;
    w.mock.onRequest = (r) => {
      if (r.path.endsWith("/agent/network-get-interfaces") && ++polls === 3) w.guest.agent = true;
    };
    expect(await discoverIp(w.api, w.settings, w.state, FAST)).toBe("10.0.0.5");
    expect(polls).toBe(3);
  });

  it("fails at its deadline naming the guest and ipFilter", async () => {
    const w = await world("lxc", { ipFilter: "192.168.1.0/24" });
    const timing = { ...FAST, ipMs: { lxc: 60, qemu: 60 } };
    // Row 029-11: the deadline starts once the mock's first interfaces reply
    // ended. Until then the clock holds and no read is cut, so a runner slow
    // to answer the first poll inside 60 ms (exact-main CI 48774877374)
    // still reaches the "no usable address" the test is about.
    const clock = heldClock();
    const api = clock.uncutUntilFirst(w.api, "lxcInterfaces");
    const started = Date.now();
    await expect(discoverIp(api, w.settings, w.state, timing)).rejects.toThrow(
      /^Proxmox lxc 117 on pve2 reported no IPv4 address inside ipFilter 192\.168\.1\.0\/24 within 60 ms \(no usable IPv4 address yet\)$/,
    );
    expect(Date.now() - started).toBeGreaterThanOrEqual(55);
  });

  it("stops at once when its signal aborts", async () => {
    const w = await world("qemu");
    w.guest.agent = false;
    const controller = new AbortController();
    setTimeout(() => controller.abort(new Error("exit")), 30);
    await expect(discoverIp(w.api, w.settings, w.state, FAST, controller.signal)).rejects.toThrow(
      "exit",
    );
  });

  it("bounds a stalled initial config read by the discovery deadline (review 0.1.707 B2)", async () => {
    const w = await world("lxc");
    const timing = { ...FAST, ipMs: { lxc: 60, qemu: 60 } };
    w.mock.onRequest = async (r) => {
      if (r.path.endsWith("/config")) await new Promise((resolve) => setTimeout(resolve, 250));
    };
    const started = Date.now();
    await expect(discoverIp(w.api, w.settings, w.state, timing)).rejects.toThrow(
      /^Proxmox lxc 117 on pve2 reported no IPv4 address within 60 ms \(the API did not answer in time\)$/,
    );
    const elapsed = Date.now() - started;
    expect(elapsed).toBeGreaterThanOrEqual(55);
    expect(elapsed).toBeLessThan(200);
    expect(w.mock.requests.some((r) => r.path.endsWith("/interfaces"))).toBe(false);
  });

  it("bounds a slow pool fallback during initial config read by the discovery deadline (review 0.1.707 B2)", async () => {
    const w = await world("lxc");
    const timing = { ...FAST, ipMs: { lxc: 60, qemu: 60 } };
    w.mock.inject({ method: "GET", path: /\/lxc\/117\/config$/, status: 403, reason: "forbidden" });
    w.mock.onRequest = async (r) => {
      if (r.path === "/pools/squeal") await new Promise((resolve) => setTimeout(resolve, 250));
    };
    const started = Date.now();
    await expect(discoverIp(w.api, w.settings, w.state, timing)).rejects.toThrow(
      /^Proxmox lxc 117 on pve2 reported no IPv4 address within 60 ms \(the API did not answer in time\)$/,
    );
    const elapsed = Date.now() - started;
    expect(elapsed).toBeGreaterThanOrEqual(55);
    expect(elapsed).toBeLessThan(200);
    expect(w.mock.requests.some((r) => r.path.endsWith("/interfaces"))).toBe(false);
  });

  it("aborts immediately during a stalled initial config read and fast-fails on 401 (review 0.1.707 B2)", async () => {
    const w = await world("lxc");
    w.mock.onRequest = async (r) => {
      if (r.path.endsWith("/config")) await new Promise((resolve) => setTimeout(resolve, 250));
    };
    const controller = new AbortController();
    setTimeout(() => controller.abort(new Error("daemon exit")), 25);
    const started = Date.now();
    await expect(discoverIp(w.api, w.settings, w.state, FAST, controller.signal)).rejects.toThrow(
      "daemon exit",
    );
    expect(Date.now() - started).toBeLessThan(180);
    expect(w.mock.requests.some((r) => r.path.endsWith("/interfaces"))).toBe(false);

    const w401 = await world("lxc");
    w401.mock.inject({
      method: "GET",
      path: /\/lxc\/117\/config$/,
      status: 401,
      reason: "authentication failure",
    });
    await expect(discoverIp(w401.api, w401.settings, w401.state, FAST)).rejects.toMatchObject({
      status: 401,
    });
    expect(w401.mock.requests.some((r) => r.path.endsWith("/interfaces"))).toBe(false);
  });
});

describe("proxmox SSH target (D7.3)", () => {
  it("pins the guest's own known_hosts, keeps the connection alive, and adds the key and jump host", async () => {
    const w = await world("qemu", { sshKeyPath: "/keys/squeal", sshJumpHost: "me@bastion" });
    expect(dirname(w.knownHostsPath)).toBe(join(dirname(machinesPath(w.env)), "known-hosts"));
    expect(w.knownHostsPath.endsWith("proxmox_pve2_qemu_117")).toBe(true);
    expect(statSync(dirname(w.knownHostsPath)).mode & 0o777).toBe(0o700);
    expect(proxmoxSsh(w.settings, "10.0.0.5", w.knownHostsPath)).toEqual({
      destination: "ubuntu@10.0.0.5",
      args: [
        ...["-o", "StrictHostKeyChecking=accept-new"],
        ...["-o", `UserKnownHostsFile=${w.knownHostsPath}`],
        ...["-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3", "-o", "LogLevel=ERROR"],
        ...["-i", "/keys/squeal", "-o", "IdentitiesOnly=yes", "-J", "me@bastion"],
      ],
    });
  });
});

describe("proxmox sleep (D7.4)", () => {
  it.each([
    ["qemu", "hibernate", 'POST /nodes/pve2/qemu/117/status/suspend {"todisk":"1"}'],
    ["qemu", "pause", 'POST /nodes/pve2/qemu/117/status/suspend {"todisk":"0"}'],
    [
      "qemu",
      "shutdown",
      'POST /nodes/pve2/qemu/117/status/shutdown {"timeout":"30","forceStop":"1"}',
    ],
    ["qemu", "stop", "POST /nodes/pve2/qemu/117/status/stop"],
    ["lxc", "stop", "POST /nodes/pve2/lxc/117/status/stop"],
    ["lxc", "shutdown", 'POST /nodes/pve2/lxc/117/status/shutdown {"timeout":"30"}'],
  ] as const)("%s %s calls %s and awaits its task", async (type, sleep, call) => {
    const w = await world(type, { sleep });
    await w.machine.sleep();
    expect(w.writes()).toEqual([call]);
    expect(w.mock.requests.at(-1)?.path).toMatch(/\/tasks\/UPID:.*\/status$/);
  });

  it("does nothing on a stopped guest, or a paused VM when sleep pauses", async () => {
    const w = await world("qemu", { sleep: "pause" });
    w.guest.qmpstatus = "paused";
    await w.machine.sleep();
    w.guest.status = "stopped";
    await w.machine.sleep();
    expect(w.writes()).toEqual([]);
  });

  it("tries again on a lock another task holds", async () => {
    const w = await world("qemu");
    w.mock.inject({
      method: "POST",
      path: /\/status\/suspend$/,
      taskExit: "can't lock file '/var/lock/qemu-server/lock-117.conf' - got timeout",
    });
    await w.machine.sleep();
    expect(w.writes()).toHaveLength(2);
    expect(w.guest.config.lock).toBe("suspended");
  });

  it("is ProxmoxGoneError on a guest gone from the pool; an idle release ignores it", async () => {
    const w = await world("qemu");
    w.mock.guests.delete(117);
    await expect(w.machine.sleep()).rejects.toBeInstanceOf(ProxmoxGoneError);
    await expect(w.machine.release("idle")).resolves.toBeUndefined();
    await expect(w.machine.release("daemon-exit")).resolves.toBeUndefined();
  });
});

describe("proxmox wake (D7.5)", () => {
  it("resumes a paused VM, and reports no new target at the same address", async () => {
    const w = await world("qemu", { sleep: "pause" });
    await w.machine.sleep();
    expect(await w.machine.wake()).toBeUndefined();
    expect(w.writes().at(-1)).toBe("POST /nodes/pve2/qemu/117/status/resume");
    expect(w.guest.qmpstatus).toBe("running");
    // SSH answered at the guest's address before the wake resolved.
    expect(w.ssh.argv().at(-1)).toContain("ubuntu@10.0.0.5");
  });

  it("starts a hibernated VM that came back on another address, and returns that target", async () => {
    const w = await world("qemu");
    await w.machine.sleep();
    expect(w.guest.config.vmstate).toBeDefined();
    w.guest.ip = "10.0.0.6";
    const next = await w.machine.wake();
    expect(w.writes().at(-1)).toBe("POST /nodes/pve2/qemu/117/status/start");
    expect(next).toEqual(proxmoxSsh(w.settings, "10.0.0.6", w.knownHostsPath, w.env));
    expect(w.machine.ssh.destination).toBe("ubuntu@10.0.0.6");
    expect(w.guest.config.vmstate).toBeUndefined();
    expect(await w.machine.wake()).toBeUndefined();
  });

  it("starts a stopped container; a running one gets no power call", async () => {
    const w = await world("lxc");
    await w.machine.sleep();
    expect(await w.machine.wake()).toBeUndefined();
    expect(w.writes()).toEqual([
      "POST /nodes/pve2/lxc/117/status/stop",
      "POST /nodes/pve2/lxc/117/status/start",
    ]);
    await w.machine.wake();
    expect(w.writes()).toHaveLength(2);
  });

  it("is ProxmoxGoneError on a guest gone from the pool", async () => {
    const w = await world("lxc");
    w.guest.pool = null;
    await expect(w.machine.wake()).rejects.toBeInstanceOf(ProxmoxGoneError);
    // Row 026-108 S1: typed, so the share drops it and acquires another.
    await expect(w.machine.wake()).rejects.toBeInstanceOf(MachineGone);
  });
});

describe("proxmox release (D7.6)", () => {
  it.each([["worktree-removed"], ["unused"]] as const)(
    "%s stops a running guest, purges it and removes its known_hosts",
    async (reason) => {
      const w = await world("qemu");
      await w.machine.release(reason);
      expect(w.writes()).toEqual([
        "POST /nodes/pve2/qemu/117/status/stop",
        'DELETE /nodes/pve2/qemu/117 {"purge":"1"}',
      ]);
      expect(w.mock.guests.has(117)).toBe(false);
      expect(existsSync(w.knownHostsPath)).toBe(false);
    },
  );

  it("stops a hibernated VM before purging it, and never asks to destroy unreferenced disks", async () => {
    const w = await world("qemu");
    await w.machine.sleep();
    await w.machine.release("worktree-removed");
    expect(w.writes().slice(1)).toEqual([
      "POST /nodes/pve2/qemu/117/status/stop",
      'DELETE /nodes/pve2/qemu/117 {"purge":"1"}',
    ]);
    expect(JSON.stringify(w.mock.requests)).not.toContain("destroy-unreferenced-disks");
  });

  it("purges a stopped container with no stop, and of a guest already gone removes only its known_hosts", async () => {
    const w = await world("lxc");
    w.guest.status = "stopped";
    await w.machine.release("worktree-removed");
    expect(w.writes()).toEqual(['DELETE /nodes/pve2/lxc/117 {"purge":"1"}']);
    writeFileSync(w.knownHostsPath, "x");
    w.mock.requests.length = 0;
    await w.machine.release("worktree-removed");
    expect(w.writes()).toEqual([]);
    expect(existsSync(w.knownHostsPath)).toBe(false);
  });
});
