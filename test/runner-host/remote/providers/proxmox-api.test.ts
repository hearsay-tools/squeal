import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import {
  createProxmoxApi,
  isRetryableRace,
  type ProxmoxApi,
  ProxmoxTaskError,
} from "../../../../src/core/runner-host/remote/providers/proxmox/api.js";
import { ProxmoxError } from "../../../../src/core/runner-host/remote/providers/proxmox/tls.js";
import { ProxmoxMock } from "./proxmox-api-mock.js";

/*
 * Spec 029 D5.3 to D5.5 (row 029-06): the API client against the mock
 * PVE server, with Q1's behaviour: tasks with UPIDs, pool-scoped 403 for
 * a guest that is gone, the clone races, and task cancel.
 */

let dir: string;
let mock: ProxmoxMock;
let api: ProxmoxApi;
const NODE = "pve2";

function client(
  env: NodeJS.ProcessEnv = mock.env(),
  extra: { readonly logBudgetMs?: number } = {},
): ProxmoxApi {
  return createProxmoxApi({
    apiUrl: mock.url,
    tokenId: mock.tokenId,
    tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
    env,
    trust: { mode: "fingerprint", fingerprint: mock.certificates.fingerprint },
    callMs: 5_000,
    pollMs: { first: 20, max: 80, limit: 5_000 },
    ...extra,
  });
}

beforeAll(async () => {
  dir = mkdtempSync(join(tmpdir(), "sq029-api-"));
  mock = await ProxmoxMock.start({ dir });
});

afterAll(async () => {
  await mock.close();
  rmSync(dir, { recursive: true, force: true });
});

beforeEach(() => {
  mock.guests.clear();
  mock.tasks.clear();
  mock.injections.length = 0;
  mock.requests.length = 0;
  mock.taskMs = 0;
  mock.poolScoped = true;
  mock.includeLogTotal = true;
  api = client();
});

describe("authentication", () => {
  it("sends PVEAPIToken=<id>=<secret> on every call", async () => {
    await api.nextId();
    expect(mock.requests[0]?.authorization).toBe(`PVEAPIToken=${mock.tokenId}=${mock.secret}`);
  });

  it("names the missing environment variable, never a value", async () => {
    await expect(client({}).nextId()).rejects.toThrow(/"PROXMOX_TOKEN_SECRET" is not set/);
    expect(mock.requests).toHaveLength(0);
  });

  it("redacts the secret from an error the server reflects", async () => {
    mock.inject({ path: /^\/cluster\/nextid$/, status: 500, reason: `bad token ${mock.secret}` });
    const failed = api.nextId();
    await expect(failed).rejects.toBeInstanceOf(ProxmoxError);
    await expect(failed).rejects.toThrow(/bad token \[redacted\]/);
    await expect(failed).rejects.not.toThrow(mock.secret);
  });

  it("a wrong secret is a 401 ProxmoxError", async () => {
    const wrong = client({ PROXMOX_TOKEN_SECRET: "nope" });
    await expect(wrong.nextId()).rejects.toMatchObject({ status: 401 });
  });
});

describe("VMIDs and templates", () => {
  it("nextId gives the lowest free id, or the first free one above `after`", async () => {
    mock.addGuest({ vmid: 100, type: "qemu" });
    mock.addGuest({ vmid: 102, type: "qemu", pool: null });
    expect(await api.nextId()).toBe(101);
    expect(await api.nextId(101)).toBe(103);
    expect(await api.nextId(200)).toBe(201);
    expect(await api.nextId(50)).toBe(101);
  });

  it("resolveTemplate keeps a VMID and finds the one template of a name", async () => {
    mock.addTemplate(9000, "qemu", "ubuntu-tpl");
    mock.addTemplate(9001, "lxc", "ubuntu-tpl");
    mock.addGuest({ vmid: 150, type: "qemu", name: "ubuntu-tpl" });
    expect(await api.resolveTemplate(NODE, "qemu", 9000)).toBe(9000);
    expect(await api.resolveTemplate(NODE, "qemu", "ubuntu-tpl")).toBe(9000);
    expect(await api.resolveTemplate(NODE, "lxc", "ubuntu-tpl")).toBe(9001);
    await expect(api.resolveTemplate(NODE, "qemu", "other")).rejects.toThrow(
      /no qemu template named "other"/,
    );
    mock.addTemplate(9002, "qemu", "ubuntu-tpl");
    await expect(api.resolveTemplate(NODE, "qemu", "ubuntu-tpl")).rejects.toThrow(
      /2 qemu templates/,
    );
  });
});

describe("clone and configure", () => {
  it("clones a VM with name, pool, description and no tags, then configures it", async () => {
    mock.addTemplate(9000, "qemu", "tpl");
    const upid = await api.clone(NODE, "qemu", 9000, {
      newid: 120,
      name: "squeal-abcd1234-x1y2z3",
      pool: "squeal",
      full: false,
      storage: "ignored-on-linked",
      description: "squeal-managed: id=m1 repo=abcd1234",
    });
    expect(upid).toMatch(/^UPID:pve2:/);
    const sent = mock.requests.at(-1);
    expect(sent?.form).toEqual({
      newid: "120",
      name: "squeal-abcd1234-x1y2z3",
      pool: "squeal",
      full: "0",
      description: "squeal-managed: id=m1 repo=abcd1234",
    });
    await api.waitTask(NODE, upid);
    expect(mock.guests.get(120)).toMatchObject({ pool: "squeal", name: "squeal-abcd1234-x1y2z3" });

    const keys = "ssh-ed25519 AAAAC3Nza key@host";
    const configured = await api.configureQemu(NODE, 120, {
      cores: 4,
      memory: 8192,
      ciuser: "ubuntu",
      sshkeys: keys,
      tags: "squeal",
    });
    expect(configured).not.toBeNull();
    await api.waitTask(NODE, configured as string);
    // Double-encoded on the wire: once by Proxmox's rule, once by the form.
    expect(mock.guests.get(120)?.config.sshkeys).toBe(encodeURIComponent(keys));
    expect(mock.guests.get(120)?.config).toMatchObject({
      cores: "4",
      memory: "8192",
      ciuser: "ubuntu",
      tags: "squeal",
    });
  });

  it("clones a container with hostname and configures it synchronously", async () => {
    mock.addTemplate(9001, "lxc", "ct-tpl");
    const upid = await api.clone(NODE, "lxc", 9001, {
      newid: 130,
      name: "squeal-ct",
      pool: "squeal",
      full: true,
      storage: "local-lvm",
      description: "squeal-managed",
    });
    expect(mock.requests.at(-1)?.form).toMatchObject({
      hostname: "squeal-ct",
      full: "1",
      storage: "local-lvm",
    });
    await api.waitTask(NODE, upid);
    await api.configureLxc(NODE, 130, { cores: 2, memory: 1024, tags: "squeal" });
    expect(mock.requests.at(-1)?.method).toBe("PUT");
    expect(mock.guests.get(130)?.config).toMatchObject({
      cores: "2",
      memory: "1024",
      tags: "squeal",
    });
    const resized = await api.resizeDisk(NODE, "lxc", 130, "rootfs", "40G");
    await api.waitTask(NODE, resized as string);
    expect(mock.guests.get(130)?.config.rootfs).toBe("size=40G");
  });

  it("a taken VMID and a locked LXC template are retryable races", async () => {
    mock.addTemplate(9000, "qemu", "tpl");
    mock.addTemplate(9001, "lxc", "ct");
    mock.addGuest({ vmid: 120, type: "qemu" });
    const options = { name: "n", pool: "squeal", full: false, description: "d" };
    const taken = await api
      .clone(NODE, "qemu", 9000, { ...options, newid: 120 })
      .catch((e: unknown) => e);
    expect(taken).toBeInstanceOf(ProxmoxError);
    expect((taken as ProxmoxError).reason).toMatch(/config file already exists/);
    expect(isRetryableRace(taken)).toBe(true);

    mock.taskMs = 1_000;
    await api.clone(NODE, "lxc", 9001, { ...options, newid: 131 });
    const locked = await api
      .clone(NODE, "lxc", 9001, { ...options, newid: 132 })
      .catch((e: unknown) => e);
    expect((locked as ProxmoxError).reason).toMatch(/CT 9001 is locked \(disk\)/);
    expect(isRetryableRace(locked)).toBe(true);
    expect(isRetryableRace(new Error("can't lock file"))).toBe(false);
  });
});

describe("UPID tasks", () => {
  it("waitTask polls a running task until it stops OK", async () => {
    mock.taskMs = 150;
    mock.addGuest({ vmid: 140, type: "qemu" });
    const upid = await api.power(NODE, "qemu", 140, "start");
    await api.waitTask(NODE, upid);
    const polls = mock.requests.filter(
      (r) => r.path.endsWith("/status") && r.path.includes("/tasks/"),
    );
    expect(polls.length).toBeGreaterThan(1);
    expect(mock.guests.get(140)?.status).toBe("running");
  });

  it("a failed task throws its exit status and the log tail", async () => {
    mock.addGuest({ vmid: 140, type: "qemu" });
    mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "can't lock file '/var/lock/qemu-server/lock-140.conf' - got timeout",
      taskLog: ["trying to acquire lock..."],
    });
    const upid = await api.power(NODE, "qemu", 140, "start");
    const failed = await api.waitTask(NODE, upid).catch((e: unknown) => e);
    expect(failed).toBeInstanceOf(ProxmoxTaskError);
    expect((failed as ProxmoxTaskError).exitstatus).toMatch(/can't lock file/);
    expect((failed as ProxmoxTaskError).logTail).toContain("trying to acquire lock...");
    expect(isRetryableRace(failed)).toBe(true);
    expect(mock.guests.get(140)?.status).toBe("stopped");
  });

  it("a WARNINGS task exit rejects with its status and log tail (review 0.1.698 B1)", async () => {
    mock.addGuest({ vmid: 140, type: "qemu" });
    mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "WARNINGS: 1",
      taskLog: ["warning: bridge mtu mismatch"],
    });
    const upid = await api.power(NODE, "qemu", 140, "start");
    const failed = await api.waitTask(NODE, upid).catch((e: unknown) => e);
    expect(failed).toBeInstanceOf(ProxmoxTaskError);
    expect((failed as ProxmoxTaskError).exitstatus).toBe("WARNINGS: 1");
    expect((failed as ProxmoxTaskError).logTail).toContain("warning: bridge mtu mismatch");
  });

  it("logTail jumps directly to the final lines via `total` on logs >500 lines (review 0.1.698 B2)", async () => {
    mock.addGuest({ vmid: 140, type: "qemu" });
    const longLog = Array.from({ length: 600 }, (_, i) =>
      i === 599 ? "can't lock file: diagnostic at line 600" : `line ${i + 1}`,
    );
    mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "ERROR: task failed",
      taskLog: longLog,
    });
    const upid = await api.power(NODE, "qemu", 140, "start");
    const failed = await api.waitTask(NODE, upid).catch((e: unknown) => e);
    expect(failed).toBeInstanceOf(ProxmoxTaskError);
    const tail = (failed as ProxmoxTaskError).logTail;
    expect(tail).toHaveLength(20);
    expect(tail).toContain("line 582");
    expect(tail).toContain("can't lock file: diagnostic at line 600");
    expect(tail).not.toContain("line 500");
    expect(isRetryableRace(failed)).toBe(true);
    const logPages = mock.requests.filter((r) => r.path.endsWith("/log"));
    expect(logPages.map((r) => r.query.start)).toEqual(["0", "582"]);
  });

  it("logTail obtains the true end beyond 10,000 lines in two calls when `total` is present (review 0.1.698-r2 B2)", async () => {
    mock.addGuest({ vmid: 140, type: "qemu" });
    const hugeLog = Array.from({ length: 10_001 }, (_, i) =>
      i === 10_000 ? "can't lock file: diagnostic at line 10001" : `line ${i + 1}`,
    );
    mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "ERROR: task failed",
      taskLog: hugeLog,
    });
    const upid = await api.power(NODE, "qemu", 140, "start");
    const failed = await api.waitTask(NODE, upid).catch((e: unknown) => e);
    expect(failed).toBeInstanceOf(ProxmoxTaskError);
    const tail = (failed as ProxmoxTaskError).logTail;
    expect(tail).toHaveLength(20);
    expect(tail[0]).toBe("line 9983");
    expect(tail).toContain("can't lock file: diagnostic at line 10001");
    expect(tail.at(-1)).toBe("TASK ERROR: ERROR: task failed");
    expect(isRetryableRace(failed)).toBe(true);
    const logPages = mock.requests.filter((r) => r.path.endsWith("/log"));
    expect(logPages.map((r) => r.query.start)).toEqual(["0", "9983"]);
  });

  it("logTail pages to completion past 10,000 lines when `total` is absent (review 0.1.698-r2 B2)", async () => {
    mock.includeLogTotal = false;
    mock.addGuest({ vmid: 140, type: "qemu" });
    const hugeLog = Array.from({ length: 10_001 }, (_, i) =>
      i === 10_000 ? "can't lock file: diagnostic at line 10001" : `line ${i + 1}`,
    );
    mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "ERROR: task failed",
      taskLog: hugeLog,
    });
    const upid = await api.power(NODE, "qemu", 140, "start");
    const failed = await api.waitTask(NODE, upid).catch((e: unknown) => e);
    expect(failed).toBeInstanceOf(ProxmoxTaskError);
    const tail = (failed as ProxmoxTaskError).logTail;
    expect(tail).toHaveLength(20);
    expect(tail[0]).toBe("line 9983");
    expect(tail).toContain("can't lock file: diagnostic at line 10001");
    expect(tail.at(-1)).toBe("TASK ERROR: ERROR: task failed");
    expect(isRetryableRace(failed)).toBe(true);
    const logPages = mock.requests.filter((r) => r.path.endsWith("/log"));
    expect(logPages.length).toBe(21);
    expect(logPages.at(-1)?.query.start).toBe("10000");
  });

  it("logTail marks truncation explicitly when fallback paging hits its time budget (review 0.1.698-r2 B2)", async () => {
    mock.includeLogTotal = false;
    mock.addGuest({ vmid: 140, type: "qemu" });
    const hugeLog = Array.from({ length: 10_001 }, (_, i) => `line ${i + 1}`);
    mock.inject({
      method: "POST",
      path: /\/status\/start$/,
      taskExit: "ERROR: task failed",
      taskLog: hugeLog,
    });
    const tight = client(mock.env(), { logBudgetMs: 1 });
    const upid = await tight.power(NODE, "qemu", 140, "start");
    const failed = await tight.waitTask(NODE, upid).catch((e: unknown) => e);
    expect(failed).toBeInstanceOf(ProxmoxTaskError);
    const tail = (failed as ProxmoxTaskError).logTail;
    expect(tail.at(-1)).toBe("[task log truncated before end]");
    expect(tail.length).toBeLessThanOrEqual(20);
  });

  it("waitTask stops waiting when its signal aborts", async () => {
    mock.taskMs = 10_000;
    mock.addGuest({ vmid: 140, type: "qemu" });
    const upid = await api.power(NODE, "qemu", 140, "start");
    const controller = new AbortController();
    setTimeout(() => controller.abort(new Error("daemon exit")), 50);
    await expect(api.waitTask(NODE, upid, controller.signal)).rejects.toThrow("daemon exit");
  });

  it("stopTask cancels a running clone: no guest, the template unlocked", async () => {
    mock.taskMs = 10_000;
    mock.addTemplate(9001, "lxc", "ct");
    const upid = await api.clone(NODE, "lxc", 9001, {
      newid: 133,
      name: "n",
      pool: "squeal",
      full: true,
      description: "d",
    });
    const stopped = await api.stopTask(NODE, upid);
    expect(stopped).toEqual({ status: "stopped", exitstatus: "interrupted by signal" });
    expect(
      mock.requests.some((r) => r.method === "DELETE" && r.path === `/nodes/pve2/tasks/${upid}`),
    ).toBe(true);
    expect(mock.guests.has(133)).toBe(false);
    expect(await api.existsInPool("squeal", 133)).toBe(false);
    expect(mock.guests.get(9001)?.config.lock).toBeUndefined();
  });

  it("stopTask on a finished task gives how it ended", async () => {
    mock.addGuest({ vmid: 140, type: "qemu" });
    const upid = await api.power(NODE, "qemu", 140, "start");
    await api.waitTask(NODE, upid);
    expect(await api.stopTask(NODE, upid)).toEqual({ status: "stopped", exitstatus: "OK" });
  });
});

describe("power, inspect and destroy", () => {
  it("reads a paused and a hibernated VM", async () => {
    mock.addGuest({ vmid: 150, type: "qemu", status: "running" });
    await api.waitTask(NODE, await api.power(NODE, "qemu", 150, "suspend", { todisk: 0 }));
    expect(await api.inspectStatus(NODE, "qemu", 150, "squeal")).toMatchObject({
      status: "running",
      qmpstatus: "paused",
    });
    await api.waitTask(NODE, await api.power(NODE, "qemu", 150, "resume"));
    await api.waitTask(NODE, await api.power(NODE, "qemu", 150, "suspend", { todisk: 1 }));
    expect(mock.requests.at(-2)?.form).toEqual({ todisk: "1" });
    expect(await api.inspectStatus(NODE, "qemu", 150, "squeal")).toMatchObject({
      status: "stopped",
      lock: "suspended",
    });
    expect(await api.inspectConfig(NODE, "qemu", 150, "squeal")).toMatchObject({
      lock: "suspended",
      vmstate: expect.any(String),
    });
  });

  it("destroys with purge=1 and never destroy-unreferenced-disks", async () => {
    mock.addGuest({ vmid: 160, type: "lxc" });
    await api.waitTask(NODE, await api.destroy(NODE, "lxc", 160));
    const sent = mock.requests.find((r) => r.method === "DELETE");
    expect(sent?.query).toEqual({ purge: "1" });
    expect(mock.guests.has(160)).toBe(false);
  });

  it("reads LXC interfaces and QEMU agent interfaces, null while the agent is down", async () => {
    mock.addGuest({ vmid: 170, type: "lxc", status: "running", ip: "10.1.2.3" });
    const ct = await api.lxcInterfaces(NODE, 170);
    expect(ct.map((i) => i.inet)).toContain("10.1.2.3/24");
    const vm = mock.addGuest({
      vmid: 171,
      type: "qemu",
      status: "running",
      ip: "10.1.2.4",
      agent: false,
    });
    expect(await api.qemuAgentInterfaces(NODE, 171)).toBeNull();
    vm.agent = true;
    const found = await api.qemuAgentInterfaces(NODE, 171);
    expect(found?.flatMap((i) => i["ip-addresses"] ?? []).map((a) => a["ip-address"])).toContain(
      "10.1.2.4",
    );
  });
});

describe("pool-scoped missing-guest detection (D5.5)", () => {
  it("a guest gone from the pool reads null, though the API answered 403", async () => {
    const raw = await api.power(NODE, "qemu", 999, "start").catch((e: unknown) => e);
    expect(raw).toMatchObject({ status: 403 });
    expect(await api.inspectStatus(NODE, "qemu", 999, "squeal")).toBeNull();
    expect(await api.inspectConfig(NODE, "qemu", 999, "squeal")).toBeNull();
    expect(mock.requests.some((r) => r.path === "/pools/squeal")).toBe(true);
  });

  it("a guest outside the pool reads null too: it is not ours", async () => {
    mock.addGuest({ vmid: 180, type: "qemu", pool: null });
    expect(await api.existsInPool("squeal", 180)).toBe(false);
    expect(await api.inspectStatus(NODE, "qemu", 180, "squeal")).toBeNull();
  });

  it("a 403 for a guest still in the pool is a real permission failure", async () => {
    mock.addGuest({ vmid: 181, type: "qemu" });
    mock.inject({
      method: "GET",
      path: /\/qemu\/181\/status\/current$/,
      status: 403,
      reason: "Permission check failed (/vms/181, VM.Audit)",
    });
    await expect(api.inspectStatus(NODE, "qemu", 181, "squeal")).rejects.toMatchObject({
      status: 403,
    });
  });

  it("a 401 is never read as a missing guest", async () => {
    const wrong = client({ PROXMOX_TOKEN_SECRET: "nope" });
    await expect(wrong.inspectStatus(NODE, "qemu", 999, "squeal")).rejects.toMatchObject({
      status: 401,
    });
  });

  it("an unscoped token's 500 does not exist reads null the same way", async () => {
    mock.poolScoped = false;
    expect(await api.inspectStatus(NODE, "lxc", 998, "squeal")).toBeNull();
  });

  it("existsInPool matches the guest type when given", async () => {
    mock.addGuest({ vmid: 190, type: "lxc" });
    expect(await api.existsInPool("squeal", 190)).toBe(true);
    expect(await api.existsInPool("squeal", 190, "lxc")).toBe(true);
    expect(await api.existsInPool("squeal", 190, "qemu")).toBe(false);
  });
});
