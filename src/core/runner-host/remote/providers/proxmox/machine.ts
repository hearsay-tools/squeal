import { mkdirSync, rmSync } from "node:fs";
import { basename, dirname, isAbsolute, join } from "node:path";
import { isRecord } from "../../../../fs/json.js";
import { MachineGone } from "../../machine-gone.js";
import { machinesPath } from "../../machines-store.js";
import type { ReleaseReason, RemoteMachine } from "../../provider.js";
import type { SshTarget } from "../../ssh.js";
import type { GitKeeper } from "../bootstrap/git-keeper.js";
import { waitForSsh } from "../bootstrap/ssh-ready.js";
import { BOOTSTRAP_DEADLINES, type BootstrapDeadlines, pause } from "../bootstrap/timing.js";
import {
  createProxmoxApi,
  type GuestStatus,
  isRetryableRace,
  type PowerAction,
  type ProxmoxApi,
} from "./api.js";
import type { GuestType, ProxmoxSettings } from "./config.js";
import { discoverIp } from "./ip.js";
import { type Form, loadTrust } from "./tls.js";

/*
 * Spec 029 D7 (row 029-07): a Proxmox guest once acquired or reattached.
 * `wake` powers it on (resume a paused VM, start a stopped or hibernated
 * one), reads its address again and waits for SSH, so a guest that came
 * back on another DHCP address is reached there (D3). `sleep` hibernates,
 * pauses, shuts down or stops it as `providerConfig.sleep` says; a
 * `worktree-removed` or `unused` release stops and purges it. Every power
 * call awaits its task: the API answers before the guest moved.
 */

export const PROXMOX = "proxmox";

/** What `remote-machines.json` keeps of a Proxmox guest. */
export interface ProxmoxState {
  /** The Proxmox VE node (`pveNode`) the guest lives on. */
  readonly node: string;
  readonly vmid: number;
  readonly guestType: GuestType;
  readonly pool: string;
  /** This guest's own `known_hosts`, removed with it. */
  readonly knownHostsPath: string;
  readonly bootstrap: string;
}

export interface Jitter {
  readonly min: number;
  readonly max: number;
}

export interface Backoff {
  readonly first: number;
  readonly max: number;
}

/** D6, D7 waits and retries; tests shorten them. */
export interface ProxmoxTiming {
  /** How long a started guest may take to report an address. */
  readonly ipMs: Readonly<Record<GuestType, number>>;
  readonly ipPoll: Backoff;
  /** How long SSH may take to answer once the address is known. */
  readonly sshReadyMs: number;
  readonly sshPoll: Backoff;
  /** D6.3: clone attempts, with a random wait between them. */
  readonly cloneRetries: number;
  readonly cloneJitter: Jitter;
  /** D6.5, D7.4: config and power attempts on `can't lock file`. */
  readonly configRetries: number;
  readonly retryJitter: Jitter;
  /** D5.4 task polling: first wait, cap, and the whole wait's limit. */
  readonly taskPoll: Backoff & { readonly limit: number };
  readonly bootstrap: BootstrapDeadlines;
}

export const PROXMOX_TIMING: ProxmoxTiming = {
  ipMs: { lxc: 60_000, qemu: 120_000 },
  ipPoll: { first: 500, max: 2_000 },
  sshReadyMs: 120_000,
  sshPoll: { first: 500, max: 2_000 },
  cloneRetries: 6,
  cloneJitter: { min: 200, max: 1_500 },
  configRetries: 3,
  retryJitter: { min: 100, max: 500 },
  taskPoll: { first: 500, max: 2_000, limit: 600_000 },
  bootstrap: BOOTSTRAP_DEADLINES,
};

/**
 * The guest is no longer in its pool: deleted, or moved out of the token's
 * reach. Row 026-108 S1: a `MachineGone`, so the share acquires another.
 */
export class ProxmoxGoneError extends MachineGone {
  constructor(id: string, pool: string) {
    super(`Proxmox guest ${id} is gone (deleted, or no longer in pool "${pool}")`);
  }
}

export function stateOf(value: unknown): ProxmoxState | null {
  if (!isRecord(value)) return null;
  const { node, vmid, guestType, pool, knownHostsPath, bootstrap } = value;
  const text = (v: unknown): v is string => typeof v === "string" && v !== "";
  if (!text(node) || !text(pool) || !text(knownHostsPath) || !isAbsolute(knownHostsPath))
    return null;
  if (!Number.isInteger(vmid) || (vmid as number) < 1) return null;
  if (guestType !== "qemu" && guestType !== "lxc") return null;
  return {
    node,
    vmid: vmid as number,
    guestType,
    pool,
    knownHostsPath,
    bootstrap: typeof bootstrap === "string" ? bootstrap : "",
  };
}

/** D7.1: `proxmox:<node>:<guestType>:<vmid>`. */
export function machineId(state: Pick<ProxmoxState, "node" | "guestType" | "vmid">): string {
  return `${PROXMOX}:${state.node}:${state.guestType}:${state.vmid}`;
}

/** D7.3: the guest's own `known_hosts` beside `remote-machines.json`; its folder made `0700`. */
export function knownHostsPathOf(id: string, env: NodeJS.ProcessEnv): string {
  const dir = join(dirname(machinesPath(env)), "known-hosts");
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  return join(dir, id.replace(/[^A-Za-z0-9._-]/g, "_"));
}

/** Removes a guest's `known_hosts`; only a file in a `known-hosts` folder, whatever a record says. */
export function forgetHostKeys(path: string): void {
  if (basename(dirname(path)) === "known-hosts") rmSync(path, { force: true });
}

/** D7.3: how SSH reaches the guest at `ip`. */
export function proxmoxSsh(
  settings: ProxmoxSettings,
  ip: string,
  knownHostsPath: string,
  env?: NodeJS.ProcessEnv,
): SshTarget {
  if (basename(dirname(knownHostsPath)) === "known-hosts") {
    mkdirSync(dirname(knownHostsPath), { recursive: true, mode: 0o700 });
  }
  return {
    destination: `${settings.sshUser}@${ip}`,
    args: [
      ...["-o", "StrictHostKeyChecking=accept-new"],
      ...["-o", `UserKnownHostsFile=${knownHostsPath}`],
      ...["-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3"],
      ...["-o", "LogLevel=ERROR"],
      ...(settings.sshKeyPath === undefined
        ? []
        : ["-i", settings.sshKeyPath, "-o", "IdentitiesOnly=yes"]),
      ...(settings.sshJumpHost === undefined ? [] : ["-J", settings.sshJumpHost]),
    ],
    ...(env === undefined ? {} : { env }),
  };
}

export function apiOf(
  settings: ProxmoxSettings,
  env: NodeJS.ProcessEnv,
  timing: ProxmoxTiming,
): ProxmoxApi {
  return createProxmoxApi({
    apiUrl: settings.apiUrl,
    ...(settings.tokenId === undefined ? {} : { tokenId: settings.tokenId }),
    tokenSecretEnv: settings.tokenSecretEnv,
    proxy: settings.proxy,
    env,
    trust: loadTrust(settings.tls),
    pollMs: timing.taskPoll,
  });
}

/** A random wait within `jitter`. */
export function jitterMs(jitter: Jitter): number {
  return jitter.min + Math.floor(Math.random() * Math.max(0, jitter.max - jitter.min));
}

/** `run`, again after a random wait while it fails on a race another holder ends, `attempts` in all. */
export async function retrying<T>(
  attempts: number,
  jitter: Jitter,
  run: () => Promise<T>,
  signal?: AbortSignal,
): Promise<T> {
  for (let attempt = 1; ; attempt++) {
    try {
      return await run();
    } catch (error) {
      if (attempt >= attempts || !isRetryableRace(error) || signal?.aborted === true) throw error;
      await pause(jitterMs(jitter), signal);
    }
  }
}

/** A power action on the guest, awaited to its end; a lock another task holds is waited out. */
export function powerTask(
  api: ProxmoxApi,
  state: ProxmoxState,
  timing: ProxmoxTiming,
  action: PowerAction,
  form?: Form,
  signal?: AbortSignal,
  attempts = timing.configRetries,
): Promise<void> {
  return retrying(
    attempts,
    timing.retryJitter,
    async () => {
      signal?.throwIfAborted();
      const upid = await api.power(state.node, state.guestType, state.vmid, action, form);
      await api.waitTask(state.node, upid, signal);
    },
    signal,
  );
}

/** D7.4: the power action and form that puts the guest to sleep as `sleep` says. */
function sleepCall(type: GuestType, sleep: ProxmoxSettings["sleep"]): [PowerAction, Form] {
  if (type === "lxc") return sleep === "shutdown" ? ["shutdown", { timeout: 30 }] : ["stop", {}];
  if (sleep === "hibernate") return ["suspend", { todisk: 1 }];
  if (sleep === "pause") return ["suspend", { todisk: 0 }];
  if (sleep === "shutdown") return ["shutdown", { timeout: 30, forceStop: 1 }];
  return ["stop", {}];
}

function paused(status: GuestStatus): boolean {
  return status.status === "running" && status.qmpstatus === "paused";
}

/** D7.5: the power action that wakes the guest, `null` when it is up and not paused. */
function wakeCall(status: GuestStatus, config: Record<string, unknown>): PowerAction | null {
  if (paused(status)) return "resume";
  const hibernated = status.lock === "suspended" || config.lock === "suspended";
  if (status.status === "stopped" || hibernated || config.vmstate !== undefined) return "start";
  return null;
}

function sameTarget(a: SshTarget, b: SshTarget): boolean {
  const left = a.args ?? [];
  const right = b.args ?? [];
  return (
    a.destination === b.destination &&
    left.length === right.length &&
    left.every((arg, i) => arg === right[i])
  );
}

/**
 * D7.5: powers the guest on as it stands (resume a paused VM, start a
 * stopped or hibernated guest, nothing for a running one). Resolves its
 * config and the status it had; throws `ProxmoxGoneError` when gone.
 */
export async function wakeGuest(
  api: ProxmoxApi,
  state: ProxmoxState,
  timing: ProxmoxTiming,
  signal?: AbortSignal,
): Promise<{ readonly before: GuestStatus; readonly config: Record<string, unknown> }> {
  const { node, guestType: type, vmid, pool } = state;
  const before = await api.inspectStatus(node, type, vmid, pool, signal);
  const config = before === null ? null : await api.inspectConfig(node, type, vmid, pool, signal);
  if (before === null || config === null) throw new ProxmoxGoneError(machineId(state), pool);
  const action = wakeCall(before, config);
  if (action !== null) await powerTask(api, state, timing, action, {}, signal);
  return { before, config };
}

/** D7.2, D7.3: the running guest's address, then SSH there once it answers. */
export async function reachGuest(
  api: ProxmoxApi,
  settings: ProxmoxSettings,
  state: ProxmoxState,
  timing: ProxmoxTiming,
  env: NodeJS.ProcessEnv | undefined,
  signal?: AbortSignal,
  config?: Record<string, unknown>,
): Promise<SshTarget> {
  const ip = await discoverIp(api, settings, state, timing, signal, config);
  const target = proxmoxSsh(settings, ip, state.knownHostsPath, env);
  await waitForSsh(target, {
    deadlineMs: timing.sshReadyMs,
    pauseMs: timing.sshPoll.first,
    maxPauseMs: timing.sshPoll.max,
    ...(signal === undefined ? {} : { signal }),
  });
  return target;
}

/**
 * D7.6: stops the guest when it runs or is hibernated, deletes it with
 * `purge=1` (never `destroy-unreferenced-disks`, Q1) and removes its
 * `known_hosts`. A guest already gone from its pool needs only the latter.
 */
export async function destroyGuest(
  api: ProxmoxApi,
  state: ProxmoxState,
  timing: ProxmoxTiming,
  signal?: AbortSignal,
): Promise<void> {
  const { node, guestType: type, vmid, pool } = state;
  if (await api.existsInPool(pool, vmid, type, signal)) {
    const status = await api.inspectStatus(node, type, vmid, pool, signal);
    if (status !== null && (status.status === "running" || status.lock === "suspended")) {
      // One retry on a lock: a sleep or wake task may still hold it.
      await powerTask(api, state, timing, "stop", {}, signal, 2);
    }
    signal?.throwIfAborted();
    const upid = await api.destroy(node, type, vmid);
    await api.waitTask(node, upid, signal);
  }
  forgetHostKeys(state.knownHostsPath);
}

export interface MachineParts {
  readonly settings: ProxmoxSettings;
  readonly state: ProxmoxState;
  readonly env: NodeJS.ProcessEnv;
  readonly ssh: SshTarget;
  readonly places: RemoteMachine["places"];
  readonly hasGitRepository: boolean;
  /** The `.git` the machine keeps current; `null`: none (`tree-sync`). */
  readonly git: GitKeeper | null;
  readonly timing: ProxmoxTiming;
  /** The API client; made on first use when absent, so a reattach never throws. */
  readonly api?: ProxmoxApi;
}

export function proxmoxMachine(parts: MachineParts): RemoteMachine {
  const { settings, state, timing, git, env } = parts;
  const id = machineId(state);
  const { node, guestType: type, vmid, pool } = state;
  let made = parts.api;
  const api = () => {
    made ??= apiOf(settings, env, timing);
    return made;
  };
  let current = parts.ssh;

  const sleep = async () => {
    const status = await api().inspectStatus(node, type, vmid, pool);
    if (status === null) throw new ProxmoxGoneError(id, pool);
    const asleep =
      status.status === "stopped" || (settings.sleep === "pause" && status.qmpstatus === "paused");
    if (asleep) return;
    const [action, form] = sleepCall(type, settings.sleep);
    await powerTask(api(), state, timing, action, form);
  };

  return {
    id,
    provider: PROXMOX,
    get ssh() {
      return current;
    },
    places: parts.places,
    capabilities: {
      hasGitRepository: parts.hasGitRepository,
      sleepOnIdle: true,
      ephemeralHostKey: true,
    },
    state,
    ...(git === null
      ? {}
      : { gitCurrent: () => git.current(), syncGit: (ssh, signal) => git.sync(ssh, signal) }),
    wake: async (signal) => {
      const { config } = await wakeGuest(api(), state, timing, signal);
      const next = await reachGuest(api(), settings, state, timing, current.env, signal, config);
      // Asleep or lost meanwhile: the worktree's Git state may have moved.
      await git?.sync(next, signal);
      const moved = !sameTarget(next, current);
      current = next;
      return moved ? next : undefined;
    },
    sleep,
    release: async (reason: ReleaseReason, signal?: AbortSignal) => {
      if (reason === "worktree-removed" || reason === "unused") {
        return destroyGuest(api(), state, timing, signal);
      }
      // Idle or the daemon's exit: asleep, kept for a fast wake. One already gone needs nothing.
      await sleep().catch((error: unknown) => {
        if (!(error instanceof ProxmoxGoneError)) throw error;
      });
    },
  };
}
