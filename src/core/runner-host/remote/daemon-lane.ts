import type { VitestAdapterOptions } from "../../../runners/vitest/index.js";
import type { SharedRecord } from "../../code/coverage/parts.js";
import { withSlowInstance } from "../../daemon/slow-instance.js";
import { repositoryRootOf } from "../../daemon/user-config.js";
import { worktreeIdOfRealPath } from "../../fs/git-layout.js";
import { readObjectFormat } from "../../hash/git-index.js";
import { coreEnvironmentInputs } from "../../keys/environment.js";
import { runnerKeyingDeferred } from "../../scheduler/deferred-keying.js";
import { idleReleasedLine } from "../../status/remote-status.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import type { ExecBeginOutcome, ExecEndOutcome, RemoteSleepOutcome } from "../../types/daemon.js";
import type { CoreEnvironmentInputs, TestFileRef } from "../../types/keys.js";
import type { Policy } from "../../types/policy.js";
import { BESIDE_LANE_PREFIX, isSlowLane, type RunnerAdapter } from "../../types/runner.js";
import { RUNNER_KINDS } from "../../types/runner-kinds.js";
import type { MetaRepo } from "../../types/store.js";
import type { RunnerHostLaunch } from "../channel.js";
import type { HostAdapterOptions, HostPolicy } from "../protocol.js";
import { hostedOptions } from "../vitest-host.js";
import { startRemoteHost } from "./connect.js";
import { sharedOf } from "./coverage.js";
import { probeDisk } from "./disk-check.js";
import { type RemoteDormancy, remoteDormancy } from "./dormant.js";
import { dormantLine, dormantMachine } from "./dormant-line.js";
import { type ExecLanes, execLanes, openExecTree } from "./exec-host.js";
import { type RemoteLaneOptions, type RemoteLaneRunner, withRemoteLane } from "./lane.js";
import type { ProvenObserved } from "./lane-proof.js";
import { tiersText } from "./lane-tiers.js";
import { type VerifiedPool, verifiedPool } from "./machine-record.js";
import { FreshMachine, MachineEnding, type MachineShare, shareMachine } from "./machine-share.js";
import { createPoolRouter, stackLabel } from "./pool-router.js";
import { isLocalPool, type RemoteStack, stackFor } from "./pools.js";
import type { Liveness } from "./prune-unused.js";
import { type MachineCore, tagReportCore } from "./remote-key.js";
import {
  laneLabel,
  loadRemoteSettings,
  type RemoteLane,
  type RemoteRunner,
  type RemoteTier,
  remoteUrls,
  settingsNote,
  type WhenLost,
} from "./settings.js";
import type { CarriedSlot } from "./share-lease.js";
import {
  DORMANT_TEXT as DORMANT,
  REMOTE_POOL_TOPIC,
  REMOTE_SUMMARY_TOPIC,
  remoteSummaryLine,
} from "./summary.js";

/*
 * Spec 021 D9, D12, D17 (rows 021-13, 021-14): the daemon's runners with
 * their remote tiers on the remote the user names for this repository,
 * when the repository allows it. Status names each lane in a note topic:
 * its target, its last proof or refusal, an unreachable target, or why no
 * lane is used. Spec 021 D19 (row 021-23): the policy's `requires.commands`
 * are looked for on the remote at each connect, its `remote.needsRepository`
 * files run here, and a second topic names the files a remote failed as
 * not a Git repository.
 *
 * Spec 026 D6, D7 (row 026-10): the lanes reach their machine through the
 * entry's provider (`machine-share.ts`). A `{ target }` entry is the `ssh`
 * provider, whose machine is the target as before. S2 (spec 026 D1): a
 * runner whose keying is deferred reaches its machine at its first remote
 * run, not at the daemon's start.
 *
 * Spec 026 D8 (row 026-11): every runner the entry's `runners` names, Vitest
 * and each node:test and pytest project, gets a lane over one shared
 * machine, which sends the tiers its `lanes` names. A slow or group lane's
 * Vitest instance, and a tier beside a named wait's batch, gets a lane of
 * its own per pass: its own remote host on the same machine and tree. The
 * runner's own lane keeps the topic `remote-lane`; each other's is
 * `remote-lane:<runner> <name>`. `sleepRemote` and the idle sleep take
 * every lane (`MachineShare.sleep`); the daemon's exit releases the machine
 * once, after every runner closed (`withRemoteRelease`).
 *
 * Review 0.1.617 B1: a lane's connect is the machine's `serial` work under
 * the lane's close signal. A host that started after its lane closed or the
 * daemon's exit began is closed before the work ends, so the exit, which
 * waits for every such work, finds no host open when it releases the machine.
 *
 * Spec 026 D8.3, D8.4 (row 026-12): each lane plans where the entry's
 * `planning` says; once the daemon's exit began, no planning call falls back
 * here. A machine whose tree is a Git repository takes `needsRepository`
 * files too; review 0.1.619 B3: only while its `.git` is at the worktree's
 * Git state, which the lane refreshes before each split (`refreshGit`).
 * Row 021-40 (#294): `remote.alwaysLocal` files run here on every machine.
 * Row 026-107 (spec 026 D8.5): `remote.ignoredInputs` is read at each run.
 *
 * Spec 026 D9 (row 026-13): under `coverage: "remote"` each host maps its
 * runs' coverage in the worktree's object format; a proven run's records
 * go to `remoteCoverage`, the daemon's records' writer, decoded and checked here.
 *
 * Review 0.1.620 B1: under `environmentMode: "remote-key"` the runner's own
 * lane may key its project under the remote's machine. An instance none of
 * the entry's tiers reach, a slow, group or beside one the `lanes` leave
 * out, runs here only, and its runs are tagged with this machine's core
 * (`tagReportCore`), so none is stored as the remote's result.
 *
 * Row 026-20 (spec 026 D12.1, lessons D2): each change of a runner's own
 * lane, of the machine's disk line, and the machine's release at the exit
 * writes the remote's one summary line (`summary.ts`) as the note of
 * `REMOTE_SUMMARY_TOPIC`, unless it is the same as the last; plain `squeal
 * status` prints it as `Remote:`. A lane made per pass is left out of it.
 * A repository whose lane was removed gets an empty summary once.
 *
 * Spec 026 D17.1 (row 026-46): once the idle sleep let a shared machine's
 * lease go, the summary is `idleReleasedLine` until a lane wakes.
 */

/** The note topic of the runner's own lane's one status line. */
export const REMOTE_TOPIC = "remote-lane";
/** The note topic of `pools.json`'s problems (`remote.json`'s before spec 026 D30.1). */
export const REMOTE_SETTINGS_TOPIC = "remote-settings";
/** The note topic of the files a remote failed as not a Git repository (D19.2). */
export const REMOTE_REPOSITORY_TOPIC = "remote-lane:repository";

/** The note topic of the files a remote lacks a command for (spec 026 D13.2). */
export const REMOTE_COMMANDS_TOPIC = "remote-lane:commands";
/** Spec 026 D11: the note topic of the machine's degraded disk. */
export const REMOTE_DISK_TOPIC = "remote-lane:disk";

export interface DaemonRemoteOptions {
  readonly root: AbsolutePath;
  readonly commonDir: AbsolutePath;
  readonly version: string;
  /** The daemon's own launch: its CLI names the bundle a remote gets. */
  readonly launch: RunnerHostLaunch | undefined;
  readonly policy: () => Policy;
  readonly note: (text: string, topic: string) => void;
  /** The newest note of `topic`, so an unchanged one is not written again. */
  readonly lastNote: (topic: string) => string | undefined;
  readonly log: (text: string) => void;
  readonly env?: NodeJS.ProcessEnv;
  /** Starts a remote host on the machine; absent, `startRemoteHost`. For tests. */
  readonly startHost?: typeof startRemoteHost;
  /** Spec 030 D3.1: opens a `squeal exec` command's tree on the machine; absent, `openExecTree`. For tests. */
  readonly openExecTree?: typeof openExecTree;
  /**
   * Spec 026 D9: a proven remote run's record of `testFile`, mapped there,
   * for the code store (`CoverageWriter.recordMapped`). Absent: dropped.
   */
  readonly remoteCoverage?: (runId: string, testFile: TestFileRef, record: SharedRecord) => void;
  /** Spec 026 D11: measures the machine's disk; absent, `probeDisk`. For tests. */
  readonly probeDisk?: typeof probeDisk;
  /**
   * Row 026-30: a lane is ready again after an outage that left files not
   * run (`RemoteLaneOptions.onRecovered`). Absent: none.
   */
  readonly onRecovered?: () => void;
  /**
   * Row 026-108 S2 (#352): whether files an earlier daemon's outage left
   * not run wait in the store, read at each lane's first ready connect
   * (`RemoteLaneOptions.outageBefore`). Absent: never.
   */
  readonly outageBefore?: () => boolean;
  /**
   * Spec 026 D26.1 (row 026-65): a lane's connect verified `machine` under
   * `"remote-key"` for `pool` (`RemoteLaneOptions.onVerified`), to be
   * recorded in the clone's store (`recordVerifiedMachine`). Absent: none.
   */
  readonly onVerifiedMachine?: (pool: VerifiedPool, machine: MachineCore) => void;
  /**
   * Spec 026 D21.3 (row 026-54): a stack that waited for a lease got one:
   * a walk its retry timer started bound a pool, or the bound pool's slot
   * was claimed again after a reach found it full. The scheduler runs the
   * work owed meanwhile. Absent: none.
   */
  readonly onBound?: () => void;
  /**
   * Spec 026 D29.3 (row 026-70): the clone's store, whose record of the
   * last verified machine (D26) a dormant summary names under
   * `"remote-key"` (`dormantLine`). Absent: the line names no machine.
   */
  readonly machineRecords?: { readonly meta: MetaRepo };
  /** D21.3: how often a stack waiting for a lease reads the registry; absent, `LEASE_RETRY_MS`. For tests. */
  readonly leaseRetryMs?: number;
  /**
   * Row 026-38 (#304): the paths of a remote run's observation that its
   * reader's key keeps, which the run's proof weighs
   * (`RemoteLaneOptions.provenObserved`). Absent: every observed path.
   */
  readonly provenObserved?: ProvenObserved;
  /**
   * Row 026-113: each file's `createdByRun` runtime files, which a remote run
   * checks on the remote tree (`RemoteLaneOptions.createdByRun`). Absent: none.
   */
  readonly createdByRun?: (testFile: TestFileRef) => readonly RelativePath[];
  /**
   * Row 018-106: each file's declared inputs as the key of the run `runId`
   * holds them, which a remote run proves with its closure
   * (`RemoteLaneOptions.declaredInputs`). Absent: none.
   */
  readonly declaredInputs?: (
    testFile: TestFileRef,
    runId: string,
  ) => readonly RelativePath[] | null;
  /** The clock of leases, slots, the disk check and the lanes' retries; absent, `Date.now`. For tests. */
  readonly now?: () => number;
  /** D15.4, D19.5: the heartbeat of leases and slots; absent, `HEARTBEAT_MS`. For tests. */
  readonly heartbeatMs?: number;
  /** D15.4, D19.4: a lease holder's daemon; absent, `recordedDaemonLiveness`. For tests. */
  readonly daemonLive?: (root: AbsolutePath) => Liveness;
}

export interface DaemonLaneOptions extends DaemonRemoteOptions {
  /** The Vitest runner as it runs here. */
  readonly vitest: RunnerAdapter;
  /** The options a Vitest instance of the runner's own lane takes. */
  readonly vitestOptions: VitestAdapterOptions;
}

/** What a remote host of one runner starts with: its adapter's data and policy (`startRemoteHost`). */
export interface RemoteStart {
  readonly options: HostAdapterOptions;
  readonly policy: () => HostPolicy;
  readonly note?: (text: string, topic?: string) => void;
}

/** One runner's lane on the shared machine. */
export interface LaneSpec<R extends RunnerAdapter> {
  readonly runner: RemoteRunner;
  /** Its name in its status topic, as `vitest slow:vitest` or `node-test unit`; absent: the runner's own lane. */
  readonly name?: string;
  /** Its planning, and the runs that stay here unless `here` is given. */
  readonly local: R;
  /** The runs that stay here, a slow lane's own instance (`RemoteLaneOptions.here`). */
  readonly here?: RunnerAdapter;
  /** Of the entry's tiers, those this lane may send; absent: all of them. */
  readonly tiers?: readonly RemoteTier[];
  /** Made per pass: it connects at its first remote run, and waits for the connect while the machine is awake. */
  readonly perPass?: boolean;
  readonly start: RemoteStart;
}

/**
 * The repository's remote: its runners' lanes over one machine. Row 026-52:
 * for a stacked entry, the pool router over the pool it binds (D20.1).
 */
export interface DaemonRemote {
  /** Spec 026 D14.2: whether the remote waits for test work before it connects. */
  readonly dormancy: RemoteDormancy;
  /**
   * `spec.local` with its tiers on the shared machine, when the entry names
   * its runner and one of its tiers; else `spec.local` itself (or `here`).
   * The result has `local`'s members, `here`'s own when given.
   */
  wrap<R extends RunnerAdapter>(spec: LaneSpec<R>): R;
  sleepRemote(): Promise<RemoteSleepOutcome>;
  /**
   * Row 026-108 S1 (#343): an explicit request came (`squeal retry`,
   * `squeal run`, a proof's ask): each lane down after a loss connects now,
   * past its backoff (`RemoteLaneRunner.reachNow`). Absent: none to reach.
   */
  reachNow?(): void;
  /**
   * Review 0.1.623 B1: the daemon's exit began, before it waits for anything:
   * the machine's acquire in flight stops at once (`MachineShare.beginExit`).
   */
  beginExit(): void;
  /** The daemon's exit, after every lane closed: the machine released once. */
  release(): Promise<void>;
  /**
   * Spec 030 D3.1 (row 030-03): `squeal exec`'s command of hold `token`
   * placed on the remote, the stack resolved without waiting on
   * `whenFull: "wait"`; or why it runs here or not at all.
   */
  execBegin?(token: string): Promise<ExecBeginOutcome>;
  /** Spec 030 D3.2: the command `token` ended: its tree swept, its channel closed, its machine free. */
  execEnd?(token: string): Promise<ExecEndOutcome>;
  /** Spec 030 D3.3: each command whose hold token `live` lacks freed, its tree left dirty. */
  execReconcile?(live: ReadonlySet<string>): Promise<void>;
}

/** The daemon's remote lane's sleep (B7), as `squeal pools sleep` reaches it. */
export interface DaemonRemoteLane {
  sleepRemote(): Promise<RemoteSleepOutcome>;
}

/** Whether `adapter` is a remote lane that can put its machine to sleep. */
export function sleepsRemote(adapter: RunnerAdapter): adapter is RunnerAdapter & DaemonRemoteLane {
  return typeof (adapter as Partial<DaemonRemoteLane>).sleepRemote === "function";
}

/** `adapter` when it is a remote lane that can put its machine to sleep; else `null`. */
export function remoteLaneOf(adapter: RunnerAdapter | null): DaemonRemoteLane | null {
  return adapter !== null && sleepsRemote(adapter) ? adapter : null;
}

/**
 * The repository's remote when `pools.json` names one and it may be used;
 * else `null`, with a note that says why every run is here. Spec 026 D20.1
 * (row 026-52): a legacy entry, an anonymous stack of one pool (D18.4),
 * takes today's body (`poolRemote`); any other stack the pool router.
 * D30.3 (row 026-102): under `remote.allowed: false` a stack with a `local`
 * pool still takes the router, which passes its remote pools as forbidden,
 * so `local`'s `maxLeases` and `whenFull` apply; a legacy entry or a stack
 * with no `local` pool is `null`, every run here uncapped.
 */
export function createDaemonRemote(options: DaemonRemoteOptions): DaemonRemote | null {
  const { root, commonDir, launch } = options;
  const say = sayOf(options);
  const settings = loadRemoteSettings(options.env);
  const problems = settingsNote(settings);
  if (problems !== null) say(problems, REMOTE_SETTINGS_TOPIC);
  const found = stackFor(settings, repositoryRootOf(root, commonDir), commonDir);
  const only = found?.stack.pools.length === 1 ? found.stack.pools[0] : undefined;
  const legacy = only !== undefined && !isLocalPool(only) && only.name === undefined ? only : null;
  const allowed = poolsAllowed(options.policy(), found?.stack, legacy);
  // D23.1: the pool row is written by the router alone; any other answer bounds no pool.
  if (legacy !== null || found === null || allowed === "none" || launch === undefined) {
    if (![undefined, ""].includes(options.lastNote(REMOTE_POOL_TOPIC))) say("", REMOTE_POOL_TOPIC);
  }
  if (found === null) return noLane(options, say);
  const { stack } = found;
  const target = legacy === null ? stackLabel(stack) : laneLabel(legacy);
  if (allowed === "none") {
    say(`remote ${target} not used: ${FORBIDS}; every run is here`);
    return null;
  }
  if (launch === undefined) {
    say(`remote ${target} not used: this daemon starts no runner hosts; every run is here`);
    return null;
  }
  if (allowed === "local" && stack.pools.some((pool) => !isLocalPool(pool))) {
    say(`remote pools in ${target} not used: ${FORBIDS}; only local pools apply`);
  }
  if (legacy === null) {
    return createPoolRouter({
      options,
      say,
      key: found.key,
      stack,
      label: target,
      poolRemote: (context) => poolRemote({ ...context, options, say, key: found.key }),
    });
  }
  return legacyRemote(options, say, found.key, legacy);
}

/** No entry names the repository: a lane named before and removed since would leave its last line standing. */
function noLane(options: DaemonRemoteOptions, say: Say): null {
  if (options.lastNote(REMOTE_TOPIC) !== undefined) say("no remote lane: every run is here");
  if (![undefined, ""].includes(options.lastNote(REMOTE_SUMMARY_TOPIC))) {
    say("", REMOTE_SUMMARY_TOPIC);
  }
  return null;
}

/**
 * D30.3: the pools `remote.allowed` lets the repository use: every one;
 * under `false`, only `local` when its stack has one; else none (a legacy
 * entry is a remote lane, never `local`).
 */
function poolsAllowed(
  policy: Policy,
  stack: RemoteStack | undefined,
  legacy: RemoteLane | null,
): "all" | "local" | "none" {
  if (policy.remote.allowed) return "all";
  return legacy === null && stack?.pools.some(isLocalPool) === true ? "local" : "none";
}

/** Why a repository runs no remote pool or lane (`remote.allowed: false`). */
const FORBIDS = "this repository's squeal.config.json forbids remote lanes (remote.allowed: false)";

/** The note writer of `options`: a line the same as the topic's last is not written again. */
function sayOf(options: DaemonRemoteOptions): Say {
  return (text, topic = REMOTE_TOPIC) => {
    if (options.lastNote(topic) !== text) options.note(text, topic);
  };
}

/** A legacy entry: today's body over its one lane, dormant as D14.2 says. */
function legacyRemote(
  options: DaemonRemoteOptions,
  say: Say,
  key: string,
  lane: RemoteLane,
): DaemonRemote {
  const target = laneLabel(lane);
  const meanwhile = lane.whenLost === "local" ? "run here" : "are not run";
  let pool: PoolRemote | null = null;
  const dormancy = remoteDormancy({
    lane,
    root: options.root,
    policy: options.policy,
    woke: () => {
      say(`remote ${target}: woken for test work`);
      pool?.connectWakes();
      pool?.summarize();
    },
  });
  const runs = `${tiersText(lane.lanes)} runs of ${lane.runners.join(", ")}`;
  const keptEager = dormancy.keptEagerBy();
  say(
    dormancy.dormant()
      ? `remote ${target}: ${DORMANT_TEXT}`
      : lane.runners.some((runner) => eagerRunner(options, runner))
        ? `remote ${target}: connecting; ${runs} ${meanwhile} until it answers${keptEagerText(keptEager)}`
        : `remote ${target}: connects at the first ${runs.replace(" runs ", " run ")}`,
  );
  pool = poolRemote({
    options,
    say,
    key,
    lane,
    dormancy,
    summary: (line) => say(line, REMOTE_SUMMARY_TOPIC),
  });
  pool.summarize();
  return pool;
}

/** A note writer: `topic` defaults to the runner's own lane's. */
type Say = (text: string, topic?: string) => void;

/** Spec 028 D7.4: no check group selects an ungrouped runner (Jest), so its keying is never deferred. */
function eagerRunner(options: DaemonRemoteOptions, runner: RemoteRunner): boolean {
  const facts = RUNNER_KINDS[runner];
  if (!facts.grouped) return true;
  return !runnerKeyingDeferred(options.policy(), facts.key);
}

/**
 * Row 026-52 (spec 026 D20.1): what today's body needs over one remote
 * pool: the lane, its dormancy (the router's: dormant until the pool is
 * bound), where its summary line goes, and for a named pool its slot and
 * its `whenLost` as D20.8 reads it.
 */
export interface PoolContext {
  readonly options: DaemonRemoteOptions;
  readonly say: Say;
  /** The repository's key in `remote.json`. */
  readonly key: string;
  readonly lane: RemoteLane & { readonly name?: string };
  readonly dormancy: RemoteDormancy;
  /** The pool's one summary line each time it changes (D12.1). */
  readonly summary: (line: string) => void;
  /** D20.8: the policy of a run the remote cannot take, read at each use; absent, `lane.whenLost`. */
  readonly whenLost?: () => WhenLost;
  /** D19.5, D19.6: the capped pool's slot, which the machine lease carries. Absent: no cap. */
  readonly slot?: CarriedSlot;
  /** D20.8: why the pool is full now, its slot claimed if none is held (`RemoteLaneOptions.poolFull`). */
  readonly poolFull?: RemoteLaneOptions["poolFull"];
}

/** Today's body over one remote pool, as the legacy entry and the pool router use it. */
export interface PoolRemote extends DaemonRemote {
  readonly lane: RemoteLane;
  /** D14.5: the runner's own lanes that would connect at once connect now. */
  connectWakes(): void;
  /** The runner's own lanes made so far, oldest first (D20.3: the first is the walk's to connect). */
  ownLanes(): readonly RemoteLaneRunner[];
  /** The machine reached (acquired or woken), with no runner host started. */
  reach(): Promise<void>;
  /** The summary line written again. */
  summarize(): void;
}

/**
 * Spec 026 D8, D12, D14, D15 over one lane: the runners' lanes over one
 * shared machine (`shareMachine`), the summary line, the sleep and the
 * exit's release. Row 026-52: the body of a legacy entry, and of each
 * remote pool the router tries.
 */
export function poolRemote(context: PoolContext): PoolRemote {
  const { options, say, lane, dormancy } = context;
  const { root, commonDir, version } = options;
  const target = laneLabel(lane);
  /** D1.1, D14.2: the runner's own lanes a wake connects, those not deferred by the policy. */
  const wakes = new Set<RemoteLaneRunner>();
  /** D12.1: the runner's own lanes, whose states the summary line names. */
  const own = new Set<RemoteLaneRunner>();
  let degradedDisk: string | null = null;
  let released = false;
  /** D17.1: the idle minutes after which the idle sleep let the lease go, until a lane is not asleep. */
  let idleReleased: number | null = null;
  const summarize = () => {
    const reports = [...own].map((l) => l.report());
    if (reports.some((r) => r.state !== "asleep")) idleReleased = null;
    context.summary(
      dormancy.dormant()
        ? dormantLine(lane.provider, dormantMachine(options.machineRecords, context.key, lane))
        : idleReleased !== null && !released
          ? idleReleasedLine(idleReleased)
          : remoteSummaryLine({
              provider: lane.provider,
              machine: share.current()?.id ?? lane.target ?? null,
              lanes: lane.lanes,
              runners: lane.runners,
              planning: lane.planning,
              environmentMode: lane.environmentMode,
              reports,
              degradedDisk,
              released,
              sleepsOnIdle: share.current()?.capabilities.sleepOnIdle === true,
            }),
    );
  };
  const share = shareMachine({
    lane,
    request: {
      repositoryKey: context.key,
      worktreeId: worktreeIdOfRealPath(root),
      worktreeRoot: root,
      commonDir,
      remoteUrls: remoteUrls(commonDir),
      nodeVersion: process.version,
      log: options.log,
      // D19.7: a machine acquired for a named pool records it.
      ...(lane.name === undefined ? {} : { pool: lane.name }),
      // The provider's own processes (`ssh`, hooks, its API key) take the daemon's env.
      ...(options.env === undefined ? {} : { env: options.env }),
    },
    ...(options.env === undefined ? {} : { env: options.env }),
    ...(options.now === undefined ? {} : { now: options.now }),
    ...(options.heartbeatMs === undefined ? {} : { heartbeatMs: options.heartbeatMs }),
    ...(options.daemonLive === undefined ? {} : { daemonLive: options.daemonLive }),
    ...(context.slot === undefined ? {} : { slot: context.slot }),
    note: (text) => {
      say(text, REMOTE_DISK_TOPIC);
      // D12.1: a disk the runs go to anyway is named in the summary until a healthy one clears it.
      const slow = / (degraded disk: [^;]+); runs go there anyway/.exec(text);
      degradedDisk = slow?.[1] ?? null;
      summarize();
    },
    idleReleased: (minutes) => {
      idleReleased = minutes;
      summarize();
    },
  });
  const execs = poolExecs(context, share);
  return {
    lane,
    dormancy,
    execBegin: (token) => execs.begin(token),
    execEnd: (token) => execs.end(token),
    execReconcile: (live) => execs.reconcile(live),
    connectWakes: () => {
      for (const made of wakes) made.connectNow();
    },
    ownLanes: () => [...own],
    reach: async () => {
      await share.reach();
    },
    summarize,
    wrap: <R extends RunnerAdapter>(spec: LaneSpec<R>): R => {
      const tiers = lane.lanes.filter((tier) => spec.tiers?.includes(tier) ?? true);
      if (!lane.runners.includes(spec.runner)) return (spec.here ?? spec.local) as R;
      if (tiers.length === 0) {
        const alone = spec.here ?? spec.local;
        return (lane.environmentMode === "remote-key" ? ranHere(alone, version) : alone) as R;
      }
      const topic = spec.name === undefined ? REMOTE_TOPIC : `${REMOTE_TOPIC}:${spec.name}`;
      const counted = spec.perPass !== true;
      const lazy = spec.perPass === true || !eagerRunner(options, spec.runner);
      const made = laneOver(share, spec, tiers, {
        target,
        key: context.key,
        lane,
        whenLost: context.whenLost ?? (() => lane.whenLost),
        ...(context.poolFull === undefined ? {} : { poolFull: context.poolFull }),
        // D14.2: no lane connects while the remote is dormant; the wake connects those that would.
        eager: !lazy && !dormancy.dormant(),
        status: (text) => {
          say(text, topic);
          if (counted) summarize();
        },
        repository: (text) => say(`remote ${target}: ${text}`, REMOTE_REPOSITORY_TOPIC),
        commands: (text) => say(text, REMOTE_COMMANDS_TOPIC),
        options,
      });
      if (counted) {
        own.add(made);
        if (!lazy) wakes.add(made);
        summarize();
      }
      return made as unknown as R;
    },
    sleepRemote: () => share.sleep(),
    reachNow: () => {
      for (const made of own) made.reachNow();
    },
    beginExit: () => share.beginExit(),
    release: async () => {
      await share.release();
      released = true;
      // The exit may have closed the store's writer already: the line is then the last one written.
      try {
        summarize();
      } catch (error) {
        options.log(`remote ${target}: summary not written at the exit: ${String(error)}`);
      }
    },
  };
}

/**
 * Spec 030 D3 (row 030-03): the `squeal exec` commands on one pool's
 * machine. A command's host names the entry's first runner and builds none.
 */
function poolExecs(context: PoolContext, share: MachineShare): ExecLanes {
  const { options, lane } = context;
  const launch = options.launch as RunnerHostLaunch;
  return execLanes({
    share,
    pool: lane.name ?? null,
    whenLost: context.whenLost ?? (() => lane.whenLost),
    log: options.log,
    open: (machine, ssh) =>
      (options.openExecTree ?? openExecTree)({
        target: ssh,
        places: machine.places,
        launch,
        version: options.version,
        root: options.root,
        runner: lane.runners[0] ?? "vitest",
        setup: options.policy().remote.setup,
        log: options.log,
      }),
  });
}

/** Spec 026 D14.6, D17.1: what status says of a dormant remote (`summary.ts`). */
export const DORMANT_TEXT = DORMANT;

/** D14.2: the clause naming the runner the lane leaves here, which kept the start eager. */
function keptEagerText(runner: string | null): string {
  return runner === null ? "" : ` (started at once: ${runner} runs here, not on the remote)`;
}

/** This machine's core, as the lane tags a run here with it (`lane.ts`). */
function coreHere(version: string): CoreEnvironmentInputs {
  return coreEnvironmentInputs({
    squealVersion: version,
    installedDependencies: "",
    allowlist: [],
  });
}

/**
 * `adapter`, its every run's report tagged as run on this machine (B1). Its
 * other members are its own, called on it.
 */
function ranHere(adapter: RunnerAdapter, version: string): RunnerAdapter {
  const run: RunnerAdapter["run"] = async (testFiles, options) =>
    tagReportCore(await adapter.run(testFiles, options), coreHere(version));
  return new Proxy(adapter, {
    get(target, name) {
      if (name === "run") return run;
      const value: unknown = Reflect.get(target, name, target);
      return typeof value === "function" ? value.bind(target) : value;
    },
  });
}

interface LaneContext {
  readonly target: string;
  /** The repository's key in `remote.json`, which names a legacy entry's pool (D26.2). */
  readonly key: string;
  readonly lane: RemoteLane & { readonly name?: string };
  /** D20.8: the policy of a run the remote cannot take, as it stands at each use. */
  readonly whenLost: () => WhenLost;
  /** D20.8: why the pool is full now; absent, never full. */
  readonly poolFull?: RemoteLaneOptions["poolFull"];
  readonly eager: boolean;
  readonly status: (text: string) => void;
  readonly repository: (text: string) => void;
  /** Spec 026 D13.2: the files kept here for a command the remote lacks. */
  readonly commands: (text: string) => void;
  readonly options: DaemonRemoteOptions;
}

/** `spec.local` on a remote lane over `share`'s machine, joined to its sleep until it closes. */
function laneOver<R extends RunnerAdapter>(
  share: MachineShare,
  spec: LaneSpec<R>,
  tiers: readonly RemoteTier[],
  context: LaneContext,
): RemoteLaneRunner {
  const { options, target } = context;
  const { root, version } = options;
  const launch = options.launch as RunnerHostLaunch;
  const adapter = withRemoteLane({
    target,
    // Row 026-28 (spec 026 D12): a remote failure names the machine that ran it.
    remoteLabel: () => share.current()?.id ?? target,
    eager: context.eager,
    lanes: tiers,
    // Row 026-59: the lane's retry and the disk's recheck read one clock.
    ...(options.now === undefined ? {} : { now: options.now }),
    // A lane made per pass waits for its connect while the machine is known awake; while it is
    // asleep or lost, its first tier runs here as the connect goes on, not after a failing one.
    ...(spec.perPass === true && share.awake() ? { awaitConnect: true } : {}),
    // D20.8: a full pool at a later reach goes by the stack's `whenFull` (`PoolContext.whenLost`).
    get whenLost() {
      return context.whenLost();
    },
    ...(context.poolFull === undefined ? {} : { poolFull: context.poolFull }),
    planning: context.lane.planning,
    environmentMode: context.lane.environmentMode,
    hasGitRepository: () => share.gitCurrent(),
    refreshRepository: (signal) => share.refreshGit(signal),
    gitLease: () => share.gitLease(),
    // Row 026-30: the exit ends a wait for remote permits and starts no reconnect.
    exitSignal: share.exitSignal,
    ...(options.onRecovered === undefined ? {} : { onRecovered: options.onRecovered }),
    ...(options.outageBefore === undefined ? {} : { outageBefore: options.outageBefore }),
    ...(options.onVerifiedMachine === undefined
      ? {}
      : {
          onVerified: (machine: MachineCore) =>
            options.onVerifiedMachine?.(verifiedPool(context.key, context.lane), machine),
        }),
    ...(options.provenObserved === undefined ? {} : { provenObserved: options.provenObserved }),
    ...(options.createdByRun === undefined ? {} : { createdByRun: options.createdByRun }),
    ...(options.declaredInputs === undefined ? {} : { declaredInputs: options.declaredInputs }),
    remoteCoverage: (runId, records) => {
      for (const remote of records) {
        const record = sharedOf(remote);
        if (typeof record === "string") options.log(`coverage: ${remote.testFile.path}: ${record}`);
        else options.remoteCoverage?.(runId, remote.testFile, record);
      }
    },
    ending: () => share.ending(),
    root,
    version,
    local: spec.local,
    ...(spec.here === undefined ? {} : { here: spec.here }),
    // One host starts at a time on the machine: the first sends the tree and installs, and the
    // next finds both done, instead of two writing and installing in one tree at once.
    connect: (signal) =>
      share.serial(async () => {
        const gone = () => signal.aborted || share.ending();
        const start = async () => {
          const { ssh, machine } = await share.reach();
          if (gone()) throw new MachineEnding("its lane closed");
          const probe = options.probeDisk ?? probeDisk;
          const mapped = context.lane.coverage === "remote";
          return (options.startHost ?? startRemoteHost)({
            target: ssh,
            places: machine.places,
            launch,
            version,
            root,
            runner: spec.runner,
            options: spec.start.options,
            policy: spec.start.policy,
            ...(spec.start.note === undefined ? {} : { note: spec.start.note }),
            log: options.log,
            commands: options.policy().requires.commands,
            setup: options.policy().remote.setup,
            diskCheck: () => share.checkDisk(machine, () => probe(ssh, machine.places)),
            coverage: context.lane.coverage,
            ...(mapped ? { coverageFormat: await readObjectFormat(root) } : {}),
          });
        };
        // D11, row 026-59: a managed machine a slow disk refused is replaced by a fresh acquire, once per connect.
        const host = await start().catch((error: unknown) => {
          if (error instanceof FreshMachine && !gone()) return start();
          throw error;
        });
        if (!gone()) return host;
        await host.adapter.close().catch(() => {});
        throw new MachineEnding("its lane closed while its host started");
      }, signal),
    allowlist: () => options.policy().env.allowlist,
    needsRepository: () => options.policy().remote.needsRepository,
    alwaysLocal: () => options.policy().remote.alwaysLocal,
    ignoredInputs: () => options.policy().remote.ignoredInputs,
    requiredCommands: () => options.policy().requires.commands,
    commands: context.commands,
    repository: context.repository,
    status: context.status,
    log: options.log,
    activity: () => share.activity(),
    lost: () => share.lost(),
  });
  const leave = share.join(adapter);
  const close = adapter.close.bind(adapter);
  adapter.close = async () => {
    leave();
    await close();
  };
  return adapter;
}

/**
 * `runner` whose `close` releases `remote`'s machine after every lane in it
 * closed (D8). Review 0.1.623 B1: it aborts the acquire in flight first.
 */
export function withRemoteRelease(
  runner: RunnerAdapter,
  remote: DaemonRemote | null,
): RunnerAdapter {
  if (remote === null) return runner;
  const close = runner.close.bind(runner);
  runner.close = async () => {
    remote.beginExit();
    try {
      await close();
    } finally {
      await remote.release();
    }
  };
  return runner;
}

/** The daemon's Vitest instances (`withSlowInstance`) and what a remote host of each lane starts with. */
export interface VitestLanes {
  /** The instance of the runner's own lane, which plans for every lane. */
  readonly fast: RunnerAdapter;
  /** A slow or group lane's own instance, made per pass. */
  readonly lane: (lane: string) => RunnerAdapter;
  /** The instance of a tier beside a named wait's batch. */
  readonly beside: () => RunnerAdapter;
  readonly start: (lane: string) => RemoteStart;
}

/**
 * The daemon's Vitest runner (D8.1): `withSlowInstance` over the runner's
 * own lane, sending its edit and background tiers, and over each slow or
 * group lane and the tier beside a named wait's batch, each with a lane of
 * its own per pass when its tier goes remote: a remote host on the shared
 * machine, which closes when the pass ends.
 */
export function vitestOver(remote: DaemonRemote | null, lanes: VitestLanes): RunnerAdapter {
  const { fast } = lanes;
  if (remote === null) return withSlowInstance(fast, lanes.lane, lanes.beside);
  return withSlowInstance(
    remote.wrap({
      runner: "vitest",
      local: fast,
      tiers: ["edit", "background"],
      start: lanes.start("vitest"),
    }),
    (lane) =>
      remote.wrap({
        runner: "vitest",
        name: `vitest ${lane}`,
        local: fast,
        here: lanes.lane(lane),
        tiers: [isSlowLane(lane) ? "slow" : "group"],
        perPass: true,
        start: lanes.start(lane),
      }),
    () =>
      remote.wrap({
        runner: "vitest",
        name: "vitest beside",
        local: fast,
        here: lanes.beside(),
        tiers: ["edit"],
        perPass: true,
        start: lanes.start(`${BESIDE_LANE_PREFIX}${fast.name}`),
      }),
  );
}

/** What a remote Vitest host of an instance built from `options` starts with (D8.1). */
export function vitestRemoteStart(options: VitestAdapterOptions): RemoteStart {
  const { note } = options;
  return {
    ...hostedOptions(options),
    ...(note === undefined ? {} : { note: (text) => note(text) }),
  };
}

/**
 * `options.vitest`, its remote tiers on the remote lane when one is named
 * and allowed, which can put its machine to sleep (B7) and releases it at
 * its close: the lane of one runner over its own machine (rows 021-14, 026-10).
 */
export function withDaemonRemoteLane(options: DaemonLaneOptions): RunnerAdapter {
  const remote = createDaemonRemote(options);
  if (remote === null) return options.vitest;
  const adapter: RunnerAdapter & Partial<DaemonRemoteLane> = remote.wrap({
    runner: "vitest",
    local: options.vitest,
    start: vitestRemoteStart(options.vitestOptions),
  });
  if (adapter === options.vitest) return adapter;
  adapter.sleepRemote = () => remote.sleepRemote();
  return withRemoteRelease(adapter, remote);
}
