import { createHash } from "node:crypto";
import { homedir } from "node:os";
import { join } from "node:path";
import { isRecord } from "../../../../fs/json.js";
import { plainString, unknownKey } from "../config.js";
import { type ProxyChoice, proxyChoiceOf, proxyKeysProblem } from "../proxy.js";

/*
 * Spec 029 D4 (row 029-06): a `proxmox` entry's `providerConfig`, from the
 * user's own `remote.json` only. The Proxmox VE node is `pveNode`: core
 * puts the remote Node binary in `node` and the cache in `cache` (the
 * coordinator, 2026-12-01, replacing the spec's `node` and `nodeBin`).
 * `null` on an optional key means unset, as in the spec's example.
 */

export const GUEST_TYPES = ["qemu", "lxc"] as const;
export const CLONE_MODES = ["linked", "full"] as const;
export const QEMU_SLEEPS = ["hibernate", "pause", "stop", "shutdown"] as const;
/** `lxc-checkpoint` fails on Proxmox VE, so an LXC never hibernates or pauses. */
export const LXC_SLEEPS = ["stop", "shutdown"] as const;
export const BOOTSTRAPS = ["git-bundle", "tree-sync"] as const;

export type GuestType = (typeof GUEST_TYPES)[number];
export type CloneMode = (typeof CLONE_MODES)[number];
export type SleepMode = (typeof QEMU_SLEEPS)[number];

/** How the client trusts the API's certificate (D5.2). */
export type ProxmoxTls =
  | { readonly mode: "system" }
  | { readonly mode: "ca"; readonly caFile: string; readonly serverName?: string }
  /** Upper-case hex pairs joined by `:`, as `X509Certificate.fingerprint256` writes it. */
  | { readonly mode: "fingerprint"; readonly fingerprint: string }
  | { readonly mode: "insecure" };

export interface ProxmoxSettings {
  /** Without a trailing `/`; the client appends `/api2/json`. */
  readonly apiUrl: string;
  readonly pveNode: string;
  /**
   * Row 026-100: unset only when the API may be reached through a proxy,
   * which then sends a placeholder an injecting proxy replaces (`api.ts`).
   */
  readonly tokenId?: string;
  readonly tokenSecretEnv: string;
  /** Row 026-100 (D5.6): the `proxy` and `proxyEnv` keys, for the API only. */
  readonly proxy: ProxyChoice;
  readonly tls: ProxmoxTls;
  readonly guestType: GuestType;
  /** A template's VMID, or its name, resolved on the node at acquire. */
  readonly template: number | string;
  readonly pool: string;
  readonly clone: CloneMode;
  readonly storage?: string;
  readonly cores?: number;
  readonly memoryMb?: number;
  readonly diskGb?: number;
  readonly cpu?: string;
  readonly sshUser: string;
  readonly sshKeyPath?: string;
  readonly sshPublicKeyPath?: string;
  readonly sshJumpHost?: string;
  readonly ipFilter?: string;
  readonly sleep: SleepMode;
  readonly bootstrap: (typeof BOOTSTRAPS)[number];
  readonly node: string;
  readonly cache: string;
}

export const PROXMOX_DEFAULTS = {
  tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
  guestType: "qemu",
  clone: "linked",
  bootstrap: "git-bundle",
  node: "node",
  cache: ".squeal-remote",
} as const;

/** The login when `sshUser` is unset: cloud images' `ubuntu`, an LXC template's `root`. */
export const DEFAULT_SSH_USER: Readonly<Record<GuestType, string>> = {
  qemu: "ubuntu",
  lxc: "root",
};
/** The sleep when `sleep` is unset: a VM hibernates (frees RAM, 3.9 s wake), an LXC stops. */
export const DEFAULT_SLEEP: Readonly<Record<GuestType, SleepMode>> = {
  qemu: "hibernate",
  lxc: "stop",
};

const KEYS = [
  "apiUrl",
  "pveNode",
  "tokenId",
  "tokenSecretEnv",
  "proxy",
  "proxyEnv",
  "tls",
  "guestType",
  "template",
  "pool",
  "clone",
  "storage",
  "cores",
  "memoryMb",
  "diskGb",
  "cpu",
  "sshUser",
  "sshKeyPath",
  "sshPublicKeyPath",
  "sshJumpHost",
  "ipFilter",
  "sleep",
  "bootstrap",
  "node",
  "cache",
] as const;

const NAME = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;
const TOKEN_ID = /^[A-Za-z0-9._-]+@[A-Za-z0-9._-]+![A-Za-z][A-Za-z0-9._-]*$/;
const ENV_NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;
const SSH_USER = /^[A-Za-z_][A-Za-z0-9._-]{0,63}$/;
const FINGERPRINT = /^(?:[0-9A-Fa-f]{2}:){31}[0-9A-Fa-f]{2}$|^[0-9A-Fa-f]{64}$/;
const HOST = /^[A-Za-z0-9]([A-Za-z0-9.-]*[A-Za-z0-9])?$/;
const CIDR = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\/(\d{1,2})$/;

type Config = Readonly<Record<string, unknown>>;

/** The value, with `null` read as unset. */
function given(config: Config, key: string): unknown {
  const value = config[key];
  return value === null ? undefined : value;
}

function guestTypeOf(config: Config): GuestType {
  return given(config, "guestType") === "lxc" ? "lxc" : "qemu";
}

function oneOf(config: Config, key: string, allowed: readonly string[]): string | null {
  const value = given(config, key);
  if (value === undefined || allowed.includes(value as string)) return null;
  return `"${key}" must be one of ${allowed.map((a) => `"${a}"`).join(", ")}`;
}

function integerAtLeast(config: Config, key: string, min: number): string | null {
  const value = given(config, key);
  if (value === undefined || (Number.isInteger(value) && (value as number) >= min)) return null;
  return min === 1
    ? `"${key}" must be a positive integer`
    : `"${key}" must be an integer of at least ${min}`;
}

function named(config: Config, key: string, required: boolean, pattern: RegExp, what: string) {
  const value = given(config, key);
  if (value === undefined && !required) return null;
  if (plainString(value) && pattern.test(value)) return null;
  return `"${key}" must be ${what}`;
}

function pathProblem(config: Config, key: string): string | null {
  const value = given(config, key);
  if (value === undefined || (plainString(value) && value !== "")) return null;
  return `"${key}" must be a non-empty path`;
}

function apiUrlProblem(config: Config): string | null {
  const problem =
    '"apiUrl" must be an https: URL with no credential, query or fragment, such as "https://pve.example:8006"';
  const value = config.apiUrl;
  if (!plainString(value)) return problem;
  try {
    const url = new URL(value);
    const clean =
      url.username === "" && url.password === "" && url.search === "" && url.hash === "";
    return url.protocol === "https:" && clean ? null : problem;
  } catch {
    return problem;
  }
}

/** Row 026-100: `tokenId` may be left to a proxy, except on `"proxy": false`, which is always direct. */
function tokenIdProblem(config: Config): string | null {
  const what = 'an API token id, such as "squeal@pve!runner"';
  if (given(config, "tokenId") === undefined && config.proxy === false) {
    return `"tokenId" must be ${what}; it is required with "proxy": false, since no proxy can add it`;
  }
  return named(config, "tokenId", false, TOKEN_ID, what);
}

function tokenSecretEnvProblem(config: Config): string | null {
  const name = given(config, "tokenSecretEnv");
  if (name === undefined || (plainString(name) && ENV_NAME.test(name))) return null;
  return '"tokenSecretEnv" must name an environment variable, such as "PROXMOX_TOKEN_SECRET" (never the secret itself)';
}

function tlsProblem(config: Config): string | null {
  const tls = given(config, "tls");
  if (tls === undefined) return null;
  const forms =
    '"tls" must be one of { "caFile", "serverName"? }, { "fingerprint" } or { "insecure": true }';
  if (!isRecord(tls)) return forms;
  const keys = Object.keys(tls).sort().join(",");
  if (keys === "caFile" || keys === "caFile,serverName") {
    if (!plainString(tls.caFile) || tls.caFile === "")
      return '"tls.caFile" must be a non-empty path';
    if (
      tls.serverName !== undefined &&
      !(plainString(tls.serverName) && HOST.test(tls.serverName))
    ) {
      return '"tls.serverName" must be a host name, such as "pve2"';
    }
    return null;
  }
  if (keys === "fingerprint") {
    if (plainString(tls.fingerprint) && FINGERPRINT.test(tls.fingerprint)) return null;
    return '"tls.fingerprint" must be a SHA-256 fingerprint: 64 hex digits, colons allowed';
  }
  if (keys === "insecure") return tls.insecure === true ? null : '"tls.insecure" must be true';
  return forms;
}

function templateProblem(config: Config): string | null {
  const template = config.template;
  if (Number.isInteger(template) && (template as number) >= 100) return null;
  if (plainString(template) && NAME.test(template)) return null;
  return '"template" must be a template VMID (100 or more) or a template name';
}

function storageProblem(config: Config): string | null {
  const problem = named(config, "storage", false, NAME, 'a storage name, such as "local-lvm"');
  if (problem !== null) return problem;
  if (given(config, "storage") !== undefined && given(config, "clone") !== "full") {
    return '"storage" applies to "clone": "full" only; a linked clone stays on its template\'s storage';
  }
  return null;
}

function qemuOnly(config: Config, key: string, why: string): string | null {
  if (given(config, key) === undefined || guestTypeOf(config) === "qemu") return null;
  return `"${key}" applies to "guestType": "qemu" only; ${why}`;
}

function cpuProblem(config: Config): string | null {
  const cpu = given(config, "cpu");
  if (cpu !== undefined && !(plainString(cpu) && /^[^\s]+$/.test(cpu))) {
    return '"cpu" must be a CPU model, such as "host"';
  }
  return qemuOnly(config, "cpu", "a container uses the host's CPU");
}

function jumpHostProblem(config: Config): string | null {
  const host = given(config, "sshJumpHost");
  if (host === undefined || (plainString(host) && /^[^\s-][^\s]*$/.test(host))) return null;
  return '"sshJumpHost" must be an SSH destination, such as "user@bastion"';
}

function ipFilterProblem(config: Config): string | null {
  const filter = given(config, "ipFilter");
  if (filter === undefined) return null;
  const parts = plainString(filter) ? CIDR.exec(filter) : null;
  const numbers = parts?.slice(1).map(Number) ?? [];
  if (parts !== null && numbers.slice(0, 4).every((n) => n <= 255) && (numbers[4] ?? 99) <= 32) {
    return null;
  }
  return '"ipFilter" must be an IPv4 CIDR, such as "192.168.1.0/24"';
}

function sleepProblem(config: Config): string | null {
  if (guestTypeOf(config) === "qemu") return oneOf(config, "sleep", QEMU_SLEEPS);
  const problem = oneOf(config, "sleep", LXC_SLEEPS);
  if (problem === null) return null;
  return `${problem} on "guestType": "lxc" (a container cannot hibernate or pause on Proxmox VE)`;
}

function placeProblem(config: Config, key: "node" | "cache"): string | null {
  const value = config[key];
  if (value === undefined || (plainString(value) && value !== "")) return null;
  return `"${key}" must be a non-empty string`;
}

/** Each check of a `proxmox` config, in the order its problem is reported. */
const CHECKS: readonly ((config: Config) => string | null)[] = [
  (config) => unknownKey(config, KEYS),
  apiUrlProblem,
  (config) => named(config, "pveNode", true, NAME, 'the Proxmox VE node name, such as "pve2"'),
  tokenIdProblem,
  tokenSecretEnvProblem,
  proxyKeysProblem,
  tlsProblem,
  (config) => oneOf(config, "guestType", GUEST_TYPES),
  templateProblem,
  (config) =>
    named(
      config,
      "pool",
      true,
      NAME,
      'the Proxmox VE pool the token is scoped to, such as "squeal"',
    ),
  (config) => oneOf(config, "clone", CLONE_MODES),
  storageProblem,
  (config) => integerAtLeast(config, "cores", 1),
  (config) => integerAtLeast(config, "memoryMb", 512),
  (config) => integerAtLeast(config, "diskGb", 1),
  cpuProblem,
  (config) => named(config, "sshUser", false, SSH_USER, 'a login name, such as "ubuntu"'),
  (config) => pathProblem(config, "sshKeyPath"),
  (config) => pathProblem(config, "sshPublicKeyPath"),
  (config) =>
    qemuOnly(
      config,
      "sshPublicKeyPath",
      "the Proxmox VE API cannot put SSH keys into an LXC clone, so bake the public key into the LXC template",
    ),
  jumpHostProblem,
  ipFilterProblem,
  sleepProblem,
  (config) => oneOf(config, "bootstrap", BOOTSTRAPS),
  (config) => placeProblem(config, "node"),
  (config) => placeProblem(config, "cache"),
];

/** The first problem of `config` as a `proxmox` entry, or `null`. */
export function validateProxmox(config: Config): string | null {
  for (const check of CHECKS) {
    const problem = check(config);
    if (problem !== null) return problem;
  }
  return null;
}

/** `~` or `~/...` under `home`; any other path as it is. */
export function expandHome(path: string, home: string = homedir()): string {
  if (path === "~") return home;
  return path.startsWith("~/") ? join(home, path.slice(2)) : path;
}

/** Upper-case hex pairs joined by `:`, whichever way the user wrote them. */
export function normalFingerprint(fingerprint: string): string {
  const hex = fingerprint.replace(/:/g, "").toUpperCase();
  return (hex.match(/../g) ?? []).join(":");
}

function tlsOf(tls: unknown, home: string): ProxmoxTls {
  if (!isRecord(tls)) return { mode: "system" };
  if (typeof tls.caFile === "string") {
    return {
      mode: "ca",
      caFile: expandHome(tls.caFile, home),
      ...(typeof tls.serverName === "string" ? { serverName: tls.serverName } : {}),
    };
  }
  if (typeof tls.fingerprint === "string") {
    return { mode: "fingerprint", fingerprint: normalFingerprint(tls.fingerprint) };
  }
  return tls.insecure === true ? { mode: "insecure" } : { mode: "system" };
}

/** `config`, validated, with every default filled in and `~` expanded. */
export function proxmoxSettings(config: Config, home: string = homedir()): ProxmoxSettings {
  const guestType = guestTypeOf(config);
  const optional = (key: string) => {
    const value = given(config, key);
    return value === undefined ? {} : { [key]: value };
  };
  const path = (key: string) => {
    const value = given(config, key);
    return typeof value === "string" ? { [key]: expandHome(value, home) } : {};
  };
  return {
    apiUrl: (config.apiUrl as string).replace(/\/+$/, ""),
    pveNode: config.pveNode as string,
    ...optional("tokenId"),
    tokenSecretEnv:
      (given(config, "tokenSecretEnv") as string | undefined) ?? PROXMOX_DEFAULTS.tokenSecretEnv,
    proxy: proxyChoiceOf(config),
    tls: tlsOf(given(config, "tls"), home),
    guestType,
    template: config.template as number | string,
    pool: config.pool as string,
    clone: (given(config, "clone") as CloneMode | undefined) ?? PROXMOX_DEFAULTS.clone,
    ...optional("storage"),
    ...optional("cores"),
    ...optional("memoryMb"),
    ...optional("diskGb"),
    ...optional("cpu"),
    sshUser: (given(config, "sshUser") as string | undefined) ?? DEFAULT_SSH_USER[guestType],
    ...path("sshKeyPath"),
    ...path("sshPublicKeyPath"),
    ...optional("sshJumpHost"),
    ...optional("ipFilter"),
    sleep: (given(config, "sleep") as SleepMode | undefined) ?? DEFAULT_SLEEP[guestType],
    bootstrap:
      (given(config, "bootstrap") as ProxmoxSettings["bootstrap"] | undefined) ??
      PROXMOX_DEFAULTS.bootstrap,
    node: (config.node as string | undefined) ?? PROXMOX_DEFAULTS.node,
    cache: (config.cache as string | undefined) ?? PROXMOX_DEFAULTS.cache,
  };
}

/**
 * D4 template key: SHA-256 over the canonical JSON of what makes one guest
 * fit a lane (defaults filled, `null` for unset, fixed key order), so a
 * changed template, guest type, clone mode, size or login never reuses an
 * incompatible guest. The token, TLS, proxy, sleep and SSH key do not
 * change the guest, so they do not change the key.
 */
export function proxmoxTemplate(config: Config): string {
  const s = proxmoxSettings(config, "~");
  const canonical = {
    apiUrl: s.apiUrl,
    pveNode: s.pveNode,
    guestType: s.guestType,
    template: s.template,
    pool: s.pool,
    clone: s.clone,
    storage: s.storage ?? null,
    cores: s.cores ?? null,
    memoryMb: s.memoryMb ?? null,
    diskGb: s.diskGb ?? null,
    cpu: s.cpu ?? null,
    sshUser: s.sshUser,
    bootstrap: s.bootstrap,
  };
  return createHash("sha256").update(JSON.stringify(canonical)).digest("hex");
}
