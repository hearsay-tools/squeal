import { describe, expect, it } from "vitest";
import {
  proxmoxSettings,
  proxmoxTemplate,
  validateProxmox,
} from "../../../../src/core/runner-host/remote/providers/proxmox/config.js";

/*
 * Spec 029 D4 (row 029-06): a `proxmox` entry's `providerConfig`. Core
 * adds `node` (the remote Node binary) and `cache` before validation
 * (settings.ts `machineOf`), so every config here carries them.
 */

const BASE = {
  node: "node",
  cache: ".squeal-remote",
  apiUrl: "https://pve.example:8006",
  pveNode: "pve2",
  tokenId: "squeal@pve!runner",
  template: 9000,
  pool: "squeal",
};

const config = (over: Record<string, unknown> = {}) => ({ ...BASE, ...over });

describe("validateProxmox", () => {
  it("accepts the minimal entry and the spec's full example with nulls for unset keys", () => {
    expect(validateProxmox(config())).toBeNull();
    const full = config({
      tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
      tls: { caFile: "~/.config/squeal/pve-root-ca.pem", serverName: "pve2" },
      guestType: "qemu",
      clone: "linked",
      storage: null,
      cores: 4,
      memoryMb: 8192,
      diskGb: null,
      cpu: null,
      sshUser: null,
      sshKeyPath: "~/.ssh/squeal_ed25519",
      sshPublicKeyPath: null,
      sshJumpHost: null,
      ipFilter: null,
      sleep: "hibernate",
      bootstrap: "git-bundle",
    });
    expect(validateProxmox(full)).toBeNull();
  });

  it.each([
    [{ extra: 1 }, 'unknown key "extra"'],
    [{ nodeBin: "node" }, 'unknown key "nodeBin"'],
    [{ apiUrl: "http://pve.example:8006" }, '"apiUrl" must be an https: URL'],
    [{ apiUrl: "https://root:pw@pve.example:8006" }, '"apiUrl" must be an https: URL'],
    [{ apiUrl: "https://pve.example:8006/?x=1" }, '"apiUrl" must be an https: URL'],
    [{ apiUrl: undefined }, '"apiUrl" must be an https: URL'],
    [{ pveNode: undefined }, '"pveNode" must be the Proxmox VE node name'],
    [{ pveNode: "pve 2" }, '"pveNode" must be the Proxmox VE node name'],
    [{ tokenId: "squeal@pve" }, '"tokenId" must be an API token id'],
    [
      { tokenSecretEnv: "1234abcd-5678-90ef-1234-567890abcdef" },
      '"tokenSecretEnv" must name an environment variable',
    ],
    [{ tls: { caFile: "/ca.pem", fingerprint: "AB" } }, '"tls" must be one of'],
    [{ tls: { insecure: false } }, '"tls.insecure" must be true'],
    [{ tls: { fingerprint: "AB:CD" } }, '"tls.fingerprint" must be a SHA-256 fingerprint'],
    [{ tls: { caFile: "/ca.pem", serverName: "-bad" } }, '"tls.serverName" must be a host name'],
    [{ guestType: "kvm" }, '"guestType" must be one of "qemu", "lxc"'],
    [{ template: 99 }, '"template" must be a template VMID'],
    [{ template: "" }, '"template" must be a template VMID'],
    [{ pool: undefined }, '"pool" must be the Proxmox VE pool'],
    [{ clone: "copy" }, '"clone" must be one of "linked", "full"'],
    [{ storage: "local-lvm" }, '"storage" applies to "clone": "full" only'],
    [{ cores: 0 }, '"cores" must be a positive integer'],
    [{ memoryMb: 256 }, '"memoryMb" must be an integer of at least 512'],
    [{ diskGb: 1.5 }, '"diskGb" must be a positive integer'],
    [{ guestType: "lxc", cpu: "host" }, '"cpu" applies to "guestType": "qemu" only'],
    [{ sshUser: "bad user" }, '"sshUser" must be a login name'],
    [{ sshKeyPath: "" }, '"sshKeyPath" must be a non-empty path'],
    [
      { guestType: "lxc", sshPublicKeyPath: "~/.ssh/k.pub" },
      "bake the public key into the LXC template",
    ],
    [{ sshJumpHost: "-oProxyCommand=x" }, '"sshJumpHost" must be an SSH destination'],
    [{ ipFilter: "10.0.0.0/33" }, '"ipFilter" must be an IPv4 CIDR'],
    [{ ipFilter: "300.0.0.0/8" }, '"ipFilter" must be an IPv4 CIDR'],
    [{ guestType: "lxc", sleep: "hibernate" }, 'on "guestType": "lxc"'],
    [{ guestType: "lxc", sleep: "pause" }, 'on "guestType": "lxc"'],
    [{ sleep: "nap" }, '"sleep" must be one of "hibernate", "pause", "stop", "shutdown"'],
    [{ bootstrap: "rsync" }, '"bootstrap" must be one of'],
    [{ node: "" }, '"node" must be a non-empty string'],
  ])("rejects %j", (over, problem) => {
    expect(validateProxmox(config(over))).toContain(problem);
  });

  it.each([
    [{ tls: { fingerprint: "ab".repeat(32) } }],
    [{ tls: { fingerprint: Array(32).fill("AB").join(":") } }],
    [{ tls: { insecure: true } }],
    [{ tls: { caFile: "/etc/pve/pve-root-ca.pem" } }],
    [{ template: "ubuntu-2404-tpl", guestType: "lxc", sleep: "shutdown" }],
    [{ clone: "full", storage: "local-lvm" }],
    [{ ipFilter: "192.168.1.0/24", sshJumpHost: "user@bastion", cpu: "x86-64-v3" }],
  ])("accepts %j", (over) => {
    expect(validateProxmox(config(over))).toBeNull();
  });
});

describe("proxmoxSettings", () => {
  it("fills defaults by guest type and expands ~", () => {
    const vm = proxmoxSettings(
      config({ apiUrl: "https://pve.example:8006/", sshKeyPath: "~/.ssh/k" }),
      "/home/u",
    );
    expect(vm).toMatchObject({
      apiUrl: "https://pve.example:8006",
      tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
      tls: { mode: "system" },
      guestType: "qemu",
      clone: "linked",
      sshUser: "ubuntu",
      sleep: "hibernate",
      bootstrap: "git-bundle",
      node: "node",
      cache: ".squeal-remote",
      sshKeyPath: "/home/u/.ssh/k",
    });
    expect(vm).not.toHaveProperty("storage");
    const ct = proxmoxSettings(config({ guestType: "lxc", storage: null }), "/home/u");
    expect(ct).toMatchObject({ sshUser: "root", sleep: "stop" });
    expect(ct).not.toHaveProperty("storage");
  });

  it("normalizes each TLS form", () => {
    const home = "/home/u";
    expect(
      proxmoxSettings(config({ tls: { caFile: "~/ca.pem", serverName: "pve2" } }), home).tls,
    ).toEqual({
      mode: "ca",
      caFile: "/home/u/ca.pem",
      serverName: "pve2",
    });
    expect(proxmoxSettings(config({ tls: { fingerprint: "ab".repeat(32) } }), home).tls).toEqual({
      mode: "fingerprint",
      fingerprint: Array(32).fill("AB").join(":"),
    });
    expect(proxmoxSettings(config({ tls: { insecure: true } }), home).tls).toEqual({
      mode: "insecure",
    });
  });
});

describe("proxmoxTemplate", () => {
  it("is a SHA-256 hex key equal for configs that make the same guest", () => {
    const key = proxmoxTemplate(config());
    expect(key).toMatch(/^[0-9a-f]{64}$/);
    // Defaults written out, nulls, token, TLS, sleep and SSH key do not change the guest.
    const same = config({
      clone: "linked",
      guestType: "qemu",
      sshUser: "ubuntu",
      bootstrap: "git-bundle",
      storage: null,
      tokenId: "other@pve!t",
      tls: { insecure: true },
      sleep: "stop",
      sshKeyPath: "~/.ssh/other",
      apiUrl: "https://pve.example:8006/",
    });
    expect(proxmoxTemplate(same)).toBe(key);
  });

  it.each([
    [{ template: 9001 }],
    [{ guestType: "lxc" }],
    [{ clone: "full" }],
    [{ cores: 8 }],
    [{ memoryMb: 4096 }],
    [{ diskGb: 40 }],
    [{ cpu: "host" }],
    [{ sshUser: "dev" }],
    [{ bootstrap: "tree-sync" }],
    [{ pool: "other" }],
    [{ pveNode: "pve3" }],
    [{ apiUrl: "https://pve2.example:8006" }],
  ])("changes with %j", (over) => {
    expect(proxmoxTemplate(config(over))).not.toBe(proxmoxTemplate(config()));
  });
});
