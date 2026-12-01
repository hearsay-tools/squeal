import { randomBytes } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { repositoryHash, repositoryTreeDir } from "../../connect.js";
import type { MachineRequest, RemoteMachine } from "../../provider.js";
import type { SshTarget } from "../../ssh.js";
import { BootstrapAborted } from "../bootstrap/abort.js";
import { type GitKeeper, gitKeeper, gitPlace } from "../bootstrap/git-keeper.js";
import { ensureGitTree } from "../bootstrap/git-tree.js";
import { ensureNode } from "../bootstrap/node.js";
import { pause } from "../bootstrap/timing.js";
import { isRetryableRace, type ProxmoxApi } from "./api.js";
import { type ProxmoxSettings, proxmoxSettings } from "./config.js";
import { growDisk } from "./disk.js";
import {
  apiOf,
  destroyGuest,
  forgetHostKeys,
  jitterMs,
  knownHostsPathOf,
  machineId,
  PROXMOX,
  type ProxmoxState,
  type ProxmoxTiming,
  powerTask,
  proxmoxMachine,
  reachGuest,
  retrying,
  stateOf,
  wakeGuest,
} from "./machine.js";

/*
 * Spec 029 D6 (row 029-07): a guest for one worktree. The guest the core
 * claimed (`MachineRequest.claimed`) is woken and reused while it is still
 * in its pool; else a new one is cloned from the template, named
 * `squeal-<repository hash 8>-<random 6>` and marked as Squeal's in its
 * `description` (the one field a pool-scoped token can set at clone, Q1).
 * Concurrent clones race for a VMID or the template's lock: such a clone
 * is tried again on the next VMID after a random wait (D6.3).
 *
 * Row 026-20 (lessons O1) as Agent37 keeps it: `request.signal` aborts at
 * the daemon's exit. A clone in flight is cancelled through its task and
 * a guest it made anyway is deleted (D6.4); a fresh guest that fails or is
 * aborted while it is configured, started or bootstrapped is deleted
 * before `acquire` rejects (D6.6), so no untracked guest is left. A
 * claimed guest stays tracked: it is never deleted here.
 */

type Stop = () => void;

/** A step's failure: `BootstrapAborted` once the exit began (`stop` throws it), else the error itself. */
function aborted(stop: Stop): (error: unknown) => never {
  return (error) => {
    stop();
    throw error;
  };
}

/** D6.3: a new guest's name, `squeal-<repository hash 8>-<random 6>`, lower-case and DNS-safe. */
export function guestName(repositoryKey: string): string {
  const random = randomBytes(6)
    .toString("base64url")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "0");
  return `squeal-${repositoryHash(repositoryKey).slice(0, 8)}-${random.slice(0, 6)}`;
}

/** D6.5: the public key cloud-init puts on a VM: `sshPublicKeyPath`, else `<sshKeyPath>.pub` when present. */
export function publicKeyOf(settings: ProxmoxSettings): string | undefined {
  const path =
    settings.sshPublicKeyPath ??
    (settings.sshKeyPath !== undefined && existsSync(`${settings.sshKeyPath}.pub`)
      ? `${settings.sshKeyPath}.pub`
      : undefined);
  if (path === undefined) return undefined;
  try {
    return readFileSync(path, "utf8").trim();
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code ?? "unreadable";
    throw new Error(`Proxmox SSH public key ${path} cannot be read (${code})`);
  }
}

/**
 * D6.4: the clone of `upid` stopped by the exit. Its task is stopped (not
 * aborted itself, so it completes), and a guest it made anyway, found by
 * its unique name, is deleted.
 */
async function cancelClone(
  api: ProxmoxApi,
  state: ProxmoxState,
  upid: string,
  name: string,
  timing: ProxmoxTiming,
  log: (line: string) => void,
): Promise<void> {
  const { node, guestType, vmid, pool } = state;
  try {
    await api.stopTask(node, upid);
    if (await api.existsInPool(pool, vmid, guestType)) {
      const config = await api.inspectConfig(node, guestType, vmid, pool);
      // Another clone may hold this VMID after a race: only ours, by its random name, is deleted.
      if (config !== null && (config.name ?? config.hostname) === name) {
        await destroyGuest(api, state, timing);
      }
    }
    log(`Proxmox clone to ${machineId(state)} cancelled: the daemon's exit began`);
  } catch (error) {
    log(
      `Proxmox clone to ${machineId(state)} may have left guest ${name}: ${(error as Error).message}`,
    );
  }
}

/** D6.3, D6.4: a new guest cloned from the template, retried on a race; its state. */
async function cloneGuest(
  request: MachineRequest,
  api: ProxmoxApi,
  settings: ProxmoxSettings,
  timing: ProxmoxTiming,
  env: NodeJS.ProcessEnv,
  stop: Stop,
): Promise<ProxmoxState> {
  const { signal } = request;
  const { pveNode: node, guestType, pool } = settings;
  const template = await api
    .resolveTemplate(node, guestType, settings.template, signal)
    .catch(aborted(stop));
  const repo = repositoryHash(request.repositoryKey).slice(0, 8);
  let tried: number | undefined;
  for (let attempt = 1; ; attempt++) {
    stop();
    const vmid = await api.nextId(tried, signal).catch(aborted(stop));
    tried = vmid;
    const id = machineId({ node, guestType, vmid });
    const state: ProxmoxState = {
      node,
      vmid,
      guestType,
      pool,
      knownHostsPath: knownHostsPathOf(id, env),
      bootstrap: settings.bootstrap,
    };
    const name = guestName(request.repositoryKey);
    try {
      stop();
      // Never aborted in flight: its UPID is the only handle that cancels the clone.
      const upid = await api.clone(node, guestType, template, {
        newid: vmid,
        name,
        pool,
        full: settings.clone === "full",
        ...(settings.clone === "full" && settings.storage !== undefined
          ? { storage: settings.storage }
          : {}),
        description: `squeal-managed: id=${id} repo=${repo}`,
      });
      await api.waitTask(node, upid, signal).catch(async (error: unknown) => {
        if (signal?.aborted !== true) throw error;
        await cancelClone(api, state, upid, name, timing, request.log);
        throw new BootstrapAborted(PROXMOX);
      });
      if (signal?.aborted === true) {
        await destroyGuest(api, state, timing).catch(() => {});
        request.log(`Proxmox guest ${id} cloned after the daemon's exit began; deleted`);
        throw new BootstrapAborted(PROXMOX);
      }
      request.log(`Proxmox guest ${id} cloned from template ${template} (${settings.clone})`);
      return state;
    } catch (error) {
      if (error instanceof BootstrapAborted) throw error;
      if (attempt >= timing.cloneRetries || !isRetryableRace(error)) throw error;
      const why = (error as Error).message.split("\n")[0];
      request.log(`Proxmox clone to VMID ${vmid} raced another (${why}); trying again`);
      await pause(jitterMs(timing.cloneJitter), signal).catch(aborted(stop));
    }
  }
}

/** D6.5: size, login and key, and the `squeal` tag (a pool token can set it after the clone). */
async function configure(
  api: ProxmoxApi,
  settings: ProxmoxSettings,
  state: ProxmoxState,
  timing: ProxmoxTiming,
  signal?: AbortSignal,
): Promise<void> {
  const { node, vmid } = state;
  const sshkeys = state.guestType === "qemu" ? publicKeyOf(settings) : undefined;
  await retrying(
    timing.configRetries,
    timing.retryJitter,
    async () => {
      signal?.throwIfAborted();
      if (state.guestType === "lxc") {
        await api.configureLxc(node, vmid, {
          ...(settings.cores === undefined ? {} : { cores: settings.cores }),
          ...(settings.memoryMb === undefined ? {} : { memory: settings.memoryMb }),
          tags: "squeal",
        });
        return;
      }
      const upid = await api.configureQemu(node, vmid, {
        ...(settings.cores === undefined ? {} : { cores: settings.cores }),
        ...(settings.memoryMb === undefined ? {} : { memory: settings.memoryMb }),
        ...(settings.cpu === undefined ? {} : { cpu: settings.cpu }),
        ciuser: settings.sshUser,
        ...(sshkeys === undefined ? {} : { sshkeys }),
        tags: "squeal",
      });
      if (upid !== null) await api.waitTask(node, upid, signal);
    },
    signal,
  );
  if (settings.diskGb !== undefined) {
    await growDisk(api, state, settings.diskGb, timing, signal);
  }
}

/** D6.6: Node at the local version and, for `git-bundle`, the worktree's `.git` there. */
async function bootstrap(
  request: MachineRequest,
  api: ProxmoxApi,
  settings: ProxmoxSettings,
  state: ProxmoxState,
  ssh: SshTarget,
  timing: ProxmoxTiming,
): Promise<RemoteMachine> {
  const { signal } = request;
  const id = machineId(state);
  const node = await ensureNode(
    ssh,
    settings.node,
    request.nodeVersion,
    timing.bootstrap.nodeMs,
    signal,
  );
  // Spec 026 D16.1: one tree per repository, warm across its worktrees.
  const places = {
    node,
    cache: settings.cache,
    tree: repositoryTreeDir(settings.cache, request.repositoryKey),
  };
  let keeper: GitKeeper | null = null;
  if (settings.bootstrap === "git-bundle") {
    const place = gitPlace(places, request.worktreeRoot, timing.bootstrap, request.log);
    const git = await ensureGitTree(ssh, place.tree, place.root, timing.bootstrap, signal);
    if (git.kind === "sent") request.log(`Proxmox guest ${id}: git history sent at ${git.commit}`);
    if (git.kind === "none") request.log(`Proxmox guest ${id}: no git history (${git.why})`);
    keeper = gitKeeper(place, git.kind === "none" ? null : git.state);
  }
  return proxmoxMachine({
    settings,
    state,
    env: request.env ?? process.env,
    ssh,
    places,
    hasGitRepository: keeper !== null,
    git: keeper,
    timing,
    api,
  });
}

/** D6.1: the claimed guest, woken and bootstrapped; `null` when it is gone from its pool. */
async function reuse(
  request: MachineRequest,
  api: ProxmoxApi,
  settings: ProxmoxSettings,
  tracked: ProxmoxState,
  timing: ProxmoxTiming,
  stop: Stop,
): Promise<RemoteMachine | null> {
  const { signal } = request;
  const id = machineId(tracked);
  const present = await api
    .existsInPool(tracked.pool, tracked.vmid, tracked.guestType, signal)
    .catch(aborted(stop));
  if (!present) {
    request.log(`Proxmox guest ${id} is gone from pool "${tracked.pool}"; cloning another`);
    forgetHostKeys(tracked.knownHostsPath);
    return null;
  }
  // A claimed guest stays tracked: an abort or a failure leaves it to the record and `remote prune`.
  try {
    const { before, config } = await wakeGuest(api, tracked, timing, signal);
    stop();
    const ssh = await reachGuest(api, settings, tracked, timing, request.env, signal, config);
    stop();
    const machine = await bootstrap(request, api, settings, tracked, ssh, timing);
    const was = before.qmpstatus === "paused" ? "paused" : before.status;
    request.log(`Proxmox guest ${id} reused (${was} before)`);
    return machine;
  } catch (error) {
    return aborted(stop)(error);
  }
}

export async function acquireProxmox(
  request: MachineRequest,
  config: Readonly<Record<string, unknown>>,
  timing: ProxmoxTiming,
): Promise<RemoteMachine> {
  const env = request.env ?? process.env;
  const settings = proxmoxSettings(
    config,
    env.HOME !== undefined && env.HOME !== "" ? env.HOME : undefined,
  );
  const { signal } = request;
  const stop: Stop = () => {
    if (signal?.aborted === true) throw new BootstrapAborted(PROXMOX);
  };
  stop();
  if (settings.tls.mode === "insecure") {
    request.log(`Proxmox API ${settings.apiUrl}: TLS certificate not verified ("tls.insecure")`);
  }
  const api = apiOf(settings, env, timing);
  const claimed = request.claimed?.provider === PROXMOX ? stateOf(request.claimed.state) : null;
  if (claimed !== null) {
    const reused = await reuse(request, api, settings, claimed, timing, stop);
    if (reused !== null) return reused;
  }
  const state = await cloneGuest(request, api, settings, timing, env, stop);
  try {
    await configure(api, settings, state, timing, signal);
    await powerTask(api, state, timing, "start", {}, signal);
    stop();
    const ssh = await reachGuest(api, settings, state, timing, request.env, signal);
    stop();
    const machine = await bootstrap(request, api, settings, state, ssh, timing);
    stop();
    return machine;
  } catch (error) {
    // A fresh guest that never became usable is deleted, so none is left untracked.
    await destroyGuest(api, state, timing).catch((cleanup: unknown) =>
      request.log(
        `Proxmox guest ${machineId(state)} could not be deleted: ${(cleanup as Error).message}`,
      ),
    );
    if (signal?.aborted === true) {
      request.log(`Proxmox guest ${machineId(state)}: the daemon's exit began; deleted`);
    }
    return aborted(stop)(error);
  }
}
