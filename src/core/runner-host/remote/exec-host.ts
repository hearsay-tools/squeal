import { TEST_NICE } from "../../daemon/low-priority.js";
import type { AbsolutePath } from "../../types/common.js";
import type { ExecBeginOutcome, ExecEndOutcome, ExecSshTarget } from "../../types/daemon.js";
import { channelOf, type HostChannel, type RunnerHostLaunch } from "../channel.js";
import { HostConnection } from "../connection.js";
import type { HostRunner } from "../protocol.js";
import { HOST_DEADLINES, type HostDeadlines, type HostRequests } from "../proxy.js";
import { ensureBundle, type RemotePlaces, readBundle } from "./bundle.js";
import {
  hostCommand,
  prepareTree,
  REMOTE_DEADLINES,
  REMOTE_HOST_DEADLINES,
  type RemoteDeadlines,
  remoteTreeDir,
  soleTree,
  treeDir,
} from "./connect.js";
import type { MachineShare } from "./machine-share.js";
import type { RemoteMachine } from "./provider.js";
import type { WhenLost } from "./settings.js";
import { type SshTarget, spawnSsh } from "./ssh.js";
import type { HostCore } from "./tree-wire.js";

/*
 * Spec 030 D3, D4 (row 030-03): a `squeal exec` command on the worktree's
 * remote machine. Its channel is a runner host that never starts a runner:
 * the tree is brought to the worktree's as a lane's host brings it
 * (`prepareTree`: tree, `remote.setup`, install), then marked dirty
 * (`markDirty`) before the command runs, and swept after it
 * (`sweepDirty`). `envPath` is the `PATH` the command gets there.
 *
 * `execLanes` keeps one such channel per hold token over a machine share:
 * the token marks the machine busy (`MachineShare.execBusy`) from before
 * its reach until after its sweep, so no idle sleep closes its connection
 * or lets its lease go meanwhile. D3.3: a token the command holds no longer
 * (`reconcile`) closes its channel unswept, leaving `dirty` for the next
 * attach, and frees the machine.
 */

/** One `squeal exec` command's channel to its remote tree. */
export interface ExecTree {
  /** The tree's root there, an absolute path. */
  readonly treeRoot: string;
  readonly envPath: string;
  readonly nodeVersion: string;
  readonly platform: string;
  /** D4.3: the command's leftovers removed and `dirty` cleared; rejects with why, `dirty` kept. */
  sweep(): Promise<{ readonly deleted: number }>;
  /** The channel closed, nothing swept. */
  close(): Promise<void>;
}

/** What a channel over an open host needs. */
export interface ExecTreeOverOptions {
  readonly target: SshTarget;
  readonly root: AbsolutePath;
  /** The tree's root there, as the command's `cd` takes it. */
  readonly treeRoot: string;
  readonly setup?: string | null;
  readonly soleTree?: boolean;
  readonly log?: (text: string) => void;
  readonly deadlines?: Partial<HostDeadlines & RemoteDeadlines>;
}

/** What `openExecTree` needs: where the host starts, beside a channel's options. */
export interface ExecTreeOptions extends Omit<ExecTreeOverOptions, "treeRoot" | "soleTree"> {
  readonly places: RemotePlaces;
  readonly launch: RunnerHostLaunch;
  readonly version: string;
  /** The runner the host command names; the host builds none. */
  readonly runner: HostRunner;
}

/** D3.1: the host started over ssh on the tree, its bundle copied first when missing. */
export async function openExecTree(options: ExecTreeOptions): Promise<ExecTree> {
  const { target, places } = options;
  const sshMs = options.deadlines?.sshMs ?? REMOTE_DEADLINES.sshMs;
  const bundle = readBundle(options.launch.cli);
  if (bundle === null) {
    throw new Error(
      `squeal exec needs Squeal's bundle to copy; this daemon runs from ${options.launch.cli}`,
    );
  }
  await ensureBundle({ target, places, version: options.version, bundle, deadlineMs: sshMs });
  const tree = treeDir(places, options.root);
  const absolute = await remoteTreeDir(target, tree, sshMs);
  const nice = options.launch.nice ?? TEST_NICE;
  const command = hostCommand(places, options.version, bundle.cli, tree, options.runner, nice);
  return execTreeOver(channelOf(spawnSsh(target, command)), {
    ...options,
    treeRoot: `${absolute}/root`,
    soleTree: soleTree(places),
  });
}

/** D3.1, D4.1: the tree on `channel`'s host synced, set up, installed and marked dirty. */
export async function execTreeOver(
  channel: HostChannel,
  options: ExecTreeOverOptions,
): Promise<ExecTree> {
  const deadlines = { ...REMOTE_DEADLINES, ...REMOTE_HOST_DEADLINES, ...options.deadlines };
  const callMs = deadlines.callMs ?? HOST_DEADLINES.callMs;
  const closeMs = deadlines.closeMs ?? HOST_DEADLINES.closeMs;
  const connection = new HostConnection({
    channel,
    label: "the squeal exec tree host",
    event: () => {},
    lost: () => {},
  });
  const on: HostRequests = { request: (m, a, ms) => connection.request(m, a, ms) };
  let closed: Promise<void> | null = null;
  const close = (): Promise<void> => {
    closed ??= (async () => {
      connection.closing();
      if (connection.lost === null) await on.request("close", [], closeMs).catch(() => {});
      channel.endInput();
      let timer: NodeJS.Timeout | undefined;
      const bound = new Promise<void>((resolve) => {
        timer = setTimeout(resolve, closeMs);
      });
      await Promise.race([channel.ended, bound]);
      clearTimeout(timer);
      channel.kill();
    })();
    return closed;
  };
  try {
    await prepareTree(on, { ...options, callMs, deadlines });
    await on.request("markDirty", [], callMs);
    const envPath = (await on.request("envPath", [], callMs)) as string;
    const core = (await on.request("coreEnvironment", [[]], callMs)) as HostCore;
    return {
      treeRoot: options.treeRoot,
      envPath,
      nodeVersion: core.nodeVersion,
      platform: core.platform,
      sweep: async () =>
        (await on.request("sweepDirty", [], callMs)) as { readonly deleted: number },
      close,
    };
  } catch (error) {
    await close();
    throw error;
  }
}

/** The `squeal exec` commands on one machine share, by hold token. */
export interface ExecLanes {
  /** D3.1: the command `token` placed: on the machine, its tree ready and dirty; or why not. */
  begin(token: string): Promise<ExecBeginOutcome>;
  /** D3.2: the command `token` ended: its tree swept while busy, its channel closed, the machine free. */
  end(token: string): Promise<ExecEndOutcome>;
  /** D3.3: each command whose token `live` lacks: its channel closed unswept, the machine freed of it. */
  reconcile(live: ReadonlySet<string>): Promise<void>;
}

export interface ExecLanesOptions {
  readonly share: MachineShare;
  /** The stack's pool the share serves; `null` for a legacy entry. */
  readonly pool: string | null;
  /** D2.3: a remote that cannot take the command sends it here (`local`) or refuses it. */
  readonly whenLost: () => WhenLost;
  readonly open: (machine: RemoteMachine, ssh: SshTarget) => Promise<ExecTree>;
  readonly log: (text: string) => void;
}

/** A command's channel, open on `machine` over `ssh` (the shared connection's target). */
interface Placed {
  readonly tree: ExecTree;
  readonly machine: RemoteMachine;
  readonly ssh: SshTarget;
}

/** One command on the machine: its channel once open, and whether its hold ended meanwhile. */
interface ExecLane {
  readonly opening: Promise<ExecTree | null>;
  tree: ExecTree | null;
  dropped: boolean;
}

export function execLanes(options: ExecLanesOptions): ExecLanes {
  const { share, log } = options;
  const lanes = new Map<string, ExecLane>();
  const free = (token: string) => {
    lanes.delete(token);
    share.execIdle(token);
  };
  const open = async (token: string, lane: () => ExecLane): Promise<Placed> => {
    const { machine, ssh } = await share.reach();
    if (machine.capabilities.hasGitRepository) await share.refreshGit();
    // One host starts at a time on the machine, as a lane's does (`laneOver`).
    const tree = await share.serial(() => options.open(machine, ssh));
    if (lane().dropped) {
      await tree.close();
      throw new Error(`the hold of squeal exec ${token} ended while its tree was prepared`);
    }
    return { tree, machine, ssh };
  };
  return {
    async begin(token) {
      if (lanes.has(token)) throw new Error(`squeal exec ${token} has begun already`);
      // Review 0.1.777 B2: one exec owns the remote tree at a time from prepare through sweep/close.
      if (lanes.size > 0) {
        const active = [...lanes.keys()][0];
        const reason = `another squeal exec (${active}) is already running on the remote tree`;
        log(`squeal exec ${token}: refused (${reason})`);
        return { placement: "refused", reason };
      }
      share.execBusy(token);
      let failure: unknown = null;
      let placed: Placed | null = null;
      const lane: ExecLane = {
        opening: open(token, () => lane).then(
          (done) => {
            placed = done;
            lane.tree = done.tree;
            return done.tree;
          },
          (error: unknown) => {
            failure = error;
            return null;
          },
        ),
        tree: null,
        dropped: false,
      };
      lanes.set(token, lane);
      await lane.opening;
      const done = placed as Placed | null;
      if (done === null || lane.dropped) {
        if (lanes.get(token) === lane) free(token);
        const reason = `remote ${options.pool ?? "lane"} cannot take the command: ${messageOf(failure)}`;
        log(`squeal exec ${token}: ${reason}`);
        return options.whenLost() === "local"
          ? { placement: "local", reason }
          : { placement: "refused", reason };
      }
      const { tree, machine, ssh } = done;
      log(`squeal exec ${token}: on remote machine ${machine.id}`);
      return {
        placement: "remote",
        machineId: machine.id,
        pool: options.pool,
        ssh: wireTarget(ssh),
        treeRoot: tree.treeRoot,
        envPath: tree.envPath,
        nodeVersion: tree.nodeVersion,
        platform: tree.platform,
      };
    },
    async end(token) {
      const lane = lanes.get(token);
      if (lane === undefined) {
        share.execIdle(token);
        return { kind: "none", reason: `no squeal exec ${token} is on the remote machine` };
      }
      const tree = await lane.opening;
      if (tree === null || lane.dropped) {
        free(token);
        return { kind: "none", reason: `squeal exec ${token} never reached its tree` };
      }
      try {
        // D3.2: swept while the machine is still busy with the command.
        const { deleted } = await tree.sweep();
        return { kind: "swept", deleted };
      } catch (error) {
        log(`squeal exec ${token}: the tree was not swept, left dirty: ${messageOf(error)}`);
        return { kind: "sweep-failed", error: messageOf(error) };
      } finally {
        await tree.close();
        free(token);
      }
    },
    async reconcile(live) {
      const gone = [...new Set([...lanes.keys(), ...share.execTokens()])].filter(
        (token) => !live.has(token),
      );
      await Promise.all(
        gone.map(async (token) => {
          const lane = lanes.get(token);
          log(`squeal exec ${token}: its hold ended; its tree is left dirty for the next attach`);
          if (lane !== undefined) lane.dropped = true;
          free(token);
          await lane?.tree?.close();
        }),
      );
    },
  };
}

/** D3.4: `ssh` as the command's own `ssh` takes it: its flags, the shared connection among them. */
export function wireTarget(ssh: SshTarget): ExecSshTarget {
  return {
    destination: ssh.destination,
    args: [...(ssh.args ?? [])],
    ...(ssh.ssh === undefined ? {} : { ssh: ssh.ssh }),
  };
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
