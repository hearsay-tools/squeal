import { randomBytes } from "node:crypto";
import { repositoryHash, repositoryTreeDir, treeDir } from "../../connect.js";
import type {
  MachineRecord,
  MachineRequest,
  RemoteMachine,
  RemoteMachineProvider,
} from "../../provider.js";
import { type SshTarget, shellQuote } from "../../ssh.js";
import {
  BOOTSTRAP_DEADLINES,
  BootstrapAborted,
  ensureGitTree,
  ensureNode,
} from "../bootstrap/index.js";
import type { ProxyChoice } from "../proxy.js";
import type { Agent37Api } from "./api.js";
import {
  AGENT37_DEFAULTS,
  type Agent37Settings,
  agent37Settings,
  defaultSshUser,
  validateAgent37,
} from "./config.js";
import {
  AGENT37,
  type Agent37State,
  type Agent37Timing,
  agent37Machine,
  apiOf,
  type GitKeeper,
  type GitPlace,
  gitKeeper,
  stateOf,
  untilRunning,
  unusable,
} from "./machine.js";
import { tunnelHost, validInstanceId } from "./tunnel.js";

/*
 * Spec 026 D7.3 (row 026-15): Agent37 instances, EU `vm` by default.
 * Spec 026 D16 (row 026-47): an instance is shared by the worktrees of one
 * repository in turn. `acquire` reuses the instance the core claimed for
 * the worktree (`MachineRequest.claimed`) while Agent37 still has it
 * (starting it when asleep), else creates one named
 * `squeal-<repository hash 8>-<random 6>`; it never looks an instance up
 * by worktree. The tree is the repository's (`repositoryTreeDir`). It brings Node to the local version and, for `git-bundle`, sends the
 * worktree's history. SSH goes through `squeal remote-tunnel agent37`
 * (D7.3.2). `sleep` stops compute billing; `worktree-removed` deletes the
 * instance so its disk stops billing too.
 *
 * Row 026-20 (lessons O1): `request.signal` aborts `acquire` at the
 * daemon's exit. Before `POST /v1/instances` it creates none. The create in
 * flight is never cut: its answer carries the only id that can delete the
 * instance. A fresh instance whose create, start or bootstrap ended after
 * the abort is deleted at once, before `acquire` rejects.
 *
 * Review 0.1.623 B1: the abort reaches every step after the create too:
 * the inspect, the wait until running, and each SSH step of the bootstrap
 * stop at once, and `acquire` rejects with `AcquireAborted`.
 */

/** `acquire` stopped because the daemon's exit began (`MachineRequest.signal`). */
export class AcquireAborted extends BootstrapAborted {
  constructor() {
    super("Agent37");
  }
}

const TIMING: Agent37Timing = {
  pollMs: 2_000,
  readyMs: 300_000,
  bootstrap: BOOTSTRAP_DEADLINES,
  cli: [process.execPath, "--disable-warning=ExperimentalWarning", process.argv[1] ?? ""],
};

/** `word` for an ssh `ProxyCommand`: shell-quoted, `%` escaped from ssh's own tokens. */
function proxyWord(word: string): string {
  return shellQuote(word).replaceAll("%", "%%");
}

/**
 * Row 026-100 (D7.3.2): the tunnel's flags for the provider's proxy keys.
 * A literal `proxy` is credential-free (checked at load); `proxyEnv` passes
 * the variable's name, so the tunnel reads the URL and no credential enters
 * `argv`. Neither key: none, and the tunnel follows `HTTPS_PROXY`.
 */
export function tunnelProxyFlags(choice: ProxyChoice): string[] {
  if (choice.proxyEnv !== undefined) return ["--proxy-env", choice.proxyEnv];
  if (choice.proxy === false) return ["--no-proxy"];
  if (typeof choice.proxy === "string") return ["--proxy", choice.proxy];
  return [];
}

/**
 * How SSH reaches instance `id`: through the tunnel subcommand, host keys
 * not pinned. The login (row 026-29): `sshUser` found at acquire, else the
 * configured one, else the template's default.
 */
export function agent37Ssh(
  settings: Agent37Settings,
  id: string,
  env: NodeJS.ProcessEnv,
  cli: readonly string[],
  sshUser?: string,
): SshTarget {
  const user = sshUser ?? settings.sshUser ?? defaultSshUser(settings.template);
  const tunnel = [...cli, "remote-tunnel", AGENT37, id];
  if (settings.apiKeyEnv !== AGENT37_DEFAULTS.apiKeyEnv)
    tunnel.push("--api-key-env", settings.apiKeyEnv);
  if (settings.tunnelHostTemplate !== AGENT37_DEFAULTS.tunnelHostTemplate) {
    tunnel.push("--host", tunnelHost(settings.tunnelHostTemplate, id));
  }
  tunnel.push(...tunnelProxyFlags(settings.proxy));
  return {
    destination: `${user}@${id}.agent37.app`,
    args: [
      "-o",
      `ProxyCommand=${tunnel.map(proxyWord).join(" ")}`,
      "-o",
      "StrictHostKeyChecking=no",
      "-o",
      "UserKnownHostsFile=/dev/null",
      "-o",
      "LogLevel=ERROR",
      ...(settings.sshKeyPath === undefined
        ? []
        : ["-i", settings.sshKeyPath, "-o", "IdentitiesOnly=yes"]),
    ],
    env,
  };
}

/** D15.3: the instance the core claimed for `request`; `null` when none, or not an Agent37 one. */
function claimedState(request: MachineRequest): Agent37State | null {
  const record = request.claimed;
  if (record === undefined || record.provider !== AGENT37) return null;
  return stateOf(record.state);
}

/** D16.2: a new instance's name, `squeal-<repository hash 8>-<random 6>`. */
export function instanceName(repositoryKey: string): string {
  const random = randomBytes(6)
    .toString("base64url")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "0");
  return `squeal-${repositoryHash(repositoryKey).slice(0, 8)}-${random.slice(0, 6)}`;
}

async function acquire(
  request: MachineRequest,
  config: Readonly<Record<string, unknown>>,
  timing: Agent37Timing,
): Promise<RemoteMachine> {
  const settings = agent37Settings(config);
  const env = request.env ?? process.env;
  if (config.type === "default") {
    request.log(
      'Agent37 "default" (gVisor) runs tests 3 to 4 times slower than "vm" and stored false failures in research; prefer "vm"',
    );
  }
  const { signal } = request;
  const stop = () => {
    if (signal?.aborted === true) throw new AcquireAborted();
  };
  const api = apiOf(settings, env, timing);
  const claimed = claimedState(request);
  let state: Agent37State | null = null;
  stop();
  if (claimed !== null) state = await reuse(request, api, claimed, settings, timing, stop);
  const created = state === null;
  if (state === null) {
    stop();
    // Never aborted in flight: an instance Agent37 made after a cut request has no id here to delete.
    const made = await api.create({
      template: settings.template,
      region: settings.region,
      type: settings.type,
      resources: { cpu: settings.vcpu, memory: settings.memoryGb, disk: settings.diskGb },
      auto_sleep: true,
      idle_timeout_seconds: settings.autoSleepMinutes * 60,
      name: instanceName(request.repositoryKey),
    });
    if (!validInstanceId(made.id))
      throw new Error("Agent37 created an instance with an unusable id");
    if (signal?.aborted === true) {
      await api.remove(made.id).catch(() => {});
      request.log(`Agent37 instance ${made.id} created after the daemon's exit began; deleted`);
      throw new AcquireAborted();
    }
    state = {
      instanceId: made.id,
      region: settings.region,
      type: settings.type,
      bootstrap: settings.bootstrap,
      template: settings.template,
      sshUser: settings.sshUser ?? defaultSshUser(settings.template, made.mount_path),
    };
    request.log(
      `Agent37 instance ${made.id} created (${settings.region} ${settings.type}, ${settings.template})`,
    );
    try {
      await untilRunning(api, made.id, made, timing, signal);
    } catch (error) {
      await api.remove(made.id).catch(() => {});
      return aborted(stop)(error);
    }
  }
  try {
    stop();
    const machine = await bootstrap(request, settings, state, env, timing);
    if (created) stop();
    return machine;
  } catch (error) {
    // A fresh instance that never became usable holds nothing: deleted, so no disk bills untracked.
    if (created) {
      await api.remove(state.instanceId).catch(() => {});
      if (signal?.aborted === true) {
        request.log(`Agent37 instance ${state.instanceId}: the daemon's exit began; deleted`);
      }
    }
    return aborted(stop)(error);
  }
}

/**
 * The claimed instance, started when asleep, while Agent37 still has it:
 * `null` when it is gone. D16.3: its template is the lane's, since the
 * claim (D15.3) takes only a machine of the lane's template; an older
 * record names no template: it was made from the default.
 */
async function reuse(
  request: MachineRequest,
  api: Agent37Api,
  tracked: Agent37State,
  settings: Agent37Settings,
  timing: Agent37Timing,
  stop: () => void,
): Promise<Agent37State | null> {
  const id = tracked.instanceId;
  const template = tracked.template ?? AGENT37_DEFAULTS.template;
  const { signal } = request;
  const found = await api.inspect(id, signal).catch(aborted(stop));
  stop();
  if (found === null) {
    request.log(`Agent37 instance ${id} is gone; creating another`);
    return null;
  }
  // A claimed instance stays tracked: an abort leaves it to the record and `remote prune`.
  await untilRunning(api, id, found, timing, signal).catch(aborted(stop));
  request.log(`Agent37 instance ${id} reused (${found.status} before)`);
  const sshUser = settings.sshUser ?? tracked.sshUser ?? defaultSshUser(template, found.mount_path);
  return sshUser === tracked.sshUser ? tracked : { ...tracked, template, sshUser };
}

/** A step's failure: `AcquireAborted` once the exit began (`stop` throws it), else the error itself. */
function aborted(stop: () => void): (error: unknown) => never {
  return (error) => {
    stop();
    throw error;
  };
}

async function bootstrap(
  request: MachineRequest,
  settings: Agent37Settings,
  state: Agent37State,
  env: NodeJS.ProcessEnv,
  timing: Agent37Timing,
): Promise<RemoteMachine> {
  const ssh = agent37Ssh(settings, state.instanceId, env, timing.cli, state.sshUser);
  const { signal } = request;
  const node = await ensureNode(
    ssh,
    settings.node,
    request.nodeVersion,
    timing.bootstrap.nodeMs,
    signal,
  );
  // D16.1: one tree per repository, warm across its worktrees.
  const places = {
    node,
    cache: settings.cache,
    tree: repositoryTreeDir(settings.cache, request.repositoryKey),
  };
  let keeper: GitKeeper | null = null;
  if (settings.bootstrap === "git-bundle") {
    // Review 0.1.619 B3: `.git` at the worktree's Git state, on a fresh instance and a reused one.
    const place = gitPlace(places, request.worktreeRoot, timing, request.log);
    const git = await ensureGitTree(ssh, place.tree, place.root, timing.bootstrap, signal);
    if (git.kind === "sent")
      request.log(`Agent37 instance ${state.instanceId}: git history sent at ${git.commit}`);
    if (git.kind === "none")
      request.log(`Agent37 instance ${state.instanceId}: no git history (${git.why})`);
    keeper = gitKeeper(place, git.kind === "none" ? null : git.state);
  }
  return agent37Machine({
    settings,
    state,
    env,
    ssh,
    places,
    hasGitRepository: keeper !== null,
    git: keeper,
    timing,
  });
}

/** Where a machine's `.git` is kept: the tree of `root` under `places`. */
function gitPlace(
  places: RemoteMachine["places"],
  root: string,
  timing: Agent37Timing,
  log: (line: string) => void,
): GitPlace {
  return { tree: treeDir(places, root), root, deadlines: timing.bootstrap, log };
}

/** The `agent37` provider with `timing`; tests shorten the waits. */
/**
 * Spec 026 D15.2: the template key of a config or of an older record's
 * state: its `template` when one other than the default is named, else
 * `<region>/<type>` (Agent37's defaults filled in).
 */
function agent37Template(from: Readonly<Record<string, unknown>>): string {
  const { template } = from;
  if (typeof template === "string" && template !== AGENT37_DEFAULTS.template) return template;
  const region = typeof from.region === "string" ? from.region : AGENT37_DEFAULTS.region;
  const type = typeof from.type === "string" ? from.type : AGENT37_DEFAULTS.type;
  return `${region}/${type}`;
}

export function createAgent37Provider(timing: Partial<Agent37Timing> = {}): RemoteMachineProvider {
  const t: Agent37Timing = { ...TIMING, ...timing };
  return {
    kind: AGENT37,
    // Spec 026 D15.1, D14.1, D11.2 (spec 029 D1): shared, started on demand; a slow
    // disk is refused and the instance replaced by a fresh one, on another host.
    sharing: "always",
    template: agent37Template,
    templateFromState: (state) =>
      typeof state === "object" && state !== null && !Array.isArray(state)
        ? agent37Template(state as Readonly<Record<string, unknown>>)
        : "",
    defaults: { start: "on-demand", onSlowDisk: "refuse" },
    replaceOnSlowDisk: true,
    validate: validateAgent37,
    acquire: (request, config) => acquire(request, config, t),
    reattach: (record: MachineRecord, config, env) => {
      const state = stateOf(record.state);
      // `squeal remote sleep` reattaches outside its error handling: never throw here.
      if (state === null)
        return unusable(record, `${record.id}: its record names no Agent37 instance`);
      return agent37Machine({
        settings: agent37Settings(config),
        state,
        env: env ?? process.env,
        ssh: {
          destination: record.destination,
          args: record.sshArgs,
          ...(env === undefined ? {} : { env }),
        },
        places: record.places,
        hasGitRepository: record.capabilities.hasGitRepository,
        // Found at no state yet: its first wake brings it current.
        git: record.capabilities.hasGitRepository
          ? gitKeeper(
              gitPlace(record.places, record.worktreeRoot, t, () => {}),
              null,
            )
          : null,
        timing: t,
      });
    },
  };
}

export const agent37Provider: RemoteMachineProvider = createAgent37Provider();
