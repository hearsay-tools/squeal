import { randomUUID } from "node:crypto";
import { dirname } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import type { PoolCapacity } from "../capacity/pool.js";
import type { CommitRemoval } from "../checkout/commit-identity.js";
import type { CoverageWriter } from "../code/coverage/writer.js";
import type { CodePass } from "../code/pass/index.js";
import type { OpenCodeStoreOptions } from "../code/store/open.js";
import { CODE_SCHEMA_VERSION } from "../code/store/schema.js";
import type { DaemonLoop } from "../daemon-loop/index.js";
import { linkedWorktreeDir } from "../fs/git-layout.js";
import type { LintPass } from "../lint/pass/index.js";
import type { LintProvider } from "../lint/pass/provider.js";
import type { LintStoreShare, shareLintStore } from "../lint/pass/shared-store.js";
import { readDaemonNotes } from "../notes.js";
import { clearRecord, markExit, recordRegistration } from "../presence/events.js";
import { resumesRest } from "../presence/facts.js";
import { clearStartMark } from "../presence/lock-events.js";
import type { RunnerHostLaunch } from "../runner-host/channel.js";
import type { PruneOptions } from "../runner-host/remote/prune.js";
import { hostClock } from "../scheduler/clock.js";
import { readCommandHolds, setCommandHoldPlacement } from "../scheduler/hold-rows.js";
import type { SlowTierOptions } from "../scheduler/options.js";
import { ImportsSeen } from "../shared/imports-seen.js";
import type { SharedReader } from "../shared/reader.js";
import { slowSlotDir } from "../slow/slot.js";
import { gitHead } from "../status/git-head.js";
import { BUSY_SLICE_MS, BusyWaits } from "../store/busy.js";
import { Connection, isBusy } from "../store/connection.js";
import { HeldConnections } from "../store/held.js";
import { setBusyTimeout } from "../store/open.js";
import { lockFileFor, storePaths } from "../store/paths.js";
import { ensureBirthMarks } from "../store/state-born.js";
import { connectionOf } from "../store/store.js";
import { ensureWriteMarkers } from "../store/write-markers.js";
import { CodeRelay } from "../store-process/relay.js";
import type { Capacity } from "../types/capacity.js";
import type { AbsolutePath, EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type {
  DaemonExit,
  DaemonExitReason,
  DaemonPhase,
  ExecBeginOutcome,
} from "../types/daemon.js";
import { daemonIncarnation, predecessorIncarnation } from "../types/daemon.js";
import type { LintTool } from "../types/lint.js";
import type { Policy } from "../types/policy.js";
import { DEFAULT_POLICY } from "../types/policy.js";
import type { NarrowRunOptions, StoppedProcesses } from "../types/scheduler.js";
import type { WatcherBackend } from "../types/watcher.js";
import { markScanned } from "./bootstrapped.js";
import { DaemonWrites, SHUTDOWN_WRITE_MS, within } from "./busy-writes.js";
import {
  COMMIT_FEED_TIMINGS,
  type CommitMode,
  type CommitModeOptions,
  commitModeOf,
  commitPolicy,
  NO_CODE_PASS,
  NO_WATCH,
  removalText,
  removesAtExit,
} from "./commit-mode.js";
import { CommitStart } from "./commit-start.js";
import { describeProblems } from "./config-file.js";
import { type FrontDesk, type PreparedDesk, prepareFrontDesk } from "./desk.js";
import { EscapedChildren } from "./escaped.js";
import { startFullCheck } from "./full-check.js";
import { type GcFunction, IdleGc } from "./idle-gc.js";
import { type ImportInDaemonContext, importInDaemon } from "./import-request.js";
import { keepInDaemon } from "./keep-request.js";
import { recordDaemonUsed } from "./last-use.js";
import {
  type DaemonTimings,
  type ObservedSeen,
  type Presence,
  startTimers,
  stepDownNote,
} from "./lifecycle.js";
import { setTestNice, TEST_NICE } from "./low-priority.js";
import { writeNote } from "./notes.js";
import {
  abandon,
  DAEMON_BUSY_TIMEOUT_MS,
  DAEMON_START_BUSY_TIMEOUT_MS,
  exit,
  message,
  type OpenedDaemon,
  openDaemon,
} from "./open.js";
import { prepareSocketDir, socketPathFor } from "./paths.js";
import { lastPolicyNote, loadPolicy, POLICY_FILE } from "./policy.js";
import { promotionLogLine } from "./promotion-log.js";
import type { DaemonRequests } from "./requests-port.js";
import { COMMANDS_TOPIC, commandsLine } from "./required-commands.js";
import { type GroupRequested, type Held, keyingStep, requestGroup } from "./run-group.js";
import { RunRecord, runGroupsFile } from "./run-groups.js";
import { runStopNote, stopRuns } from "./run-groups-stop.js";
import { AtRunRequests, flagAccepted } from "./run-groups-watch.js";
import { requestSlowSuite } from "./run-slow.js";
import type { AssemblyHost, RunnerAssembly } from "./runner-assembly/assemble.js";
import { bindRequests, type DaemonRequestSpecs, type RunningGate, running } from "./running.js";
import { adoptScratch, removeScratch } from "./scratch.js";
import { storeFaults, watched } from "./store-fault.js";
import { pauseAt } from "./test-pause.js";
import { capacityReader, repositoryRootOf } from "./user-config.js";
import { squealVersion } from "./version.js";
import { decodeBatch, SENT_WRITE_BOUND_MS, writeBatch } from "./write-batch.js";
import { WriteWaitStats } from "./write-wait.js";

export type { DaemonTimings } from "./lifecycle.js";

/**
 * The directory this daemon's code runs from (row 011-106): `<plugin>/dist/cli`
 * in a bundle, this module's own in the `tsc` build. An upgrade or a cache
 * cleanup that removes it leaves the daemon serving code its tests' children
 * can no longer load (gh-72, gh-70).
 */
const RUNTIME_DIR = dirname(fileURLToPath(import.meta.url));

/**
 * After a stop's cancel, how long the tiers in flight get to end before the
 * processes of runners that cannot cancel are stopped: Vitest's own cancel
 * forces its workers after 1 s (task 001-367).
 */
const CANCEL_GRACE_MS = 2_000;
/** Spec 025 D9: how often the hook writes' queue waits are logged, the code store summary's cadence. */
const WRITE_WAIT_REPORT_MS = 60_000;

/**
 * Spec 023 D7.2 (row 023-39): `commitMode`, `commitWorktrees` and
 * `commitTimes` (`CommitModeOptions`) make a commit worktree's daemon.
 */
export interface DaemonOptions extends CommitModeOptions {
  /** The worktree root; resolved with realpath. */
  readonly root: string;
  /** For the runtime dir of the socket (D1). Default `process.env` as it was before `ownsProcess`. */
  readonly env?: NodeJS.ProcessEnv;
  /**
   * The process is this daemon's (`squeal daemon`): it leaves the root as its
   * working directory and takes its own temp directory (D10,
   * `adoptScratch`). A daemon started inside a test leaves its process alone.
   */
  readonly ownsProcess?: boolean;
  readonly now?: () => EpochMs;
  /** One line per event, for the foreground process's stderr. */
  readonly log?: (line: string) => void;
  readonly timings?: Partial<DaemonTimings>;
  /**
   * Task 001-130: a successor spawned by a step-down waits up to this long
   * for the lock instead of exiting at once (`squeal daemon --await-lock`).
   */
  readonly awaitLockMs?: number;
  /**
   * The user's `capacity` numbers for this repository (spec 001 D11
   * Capacity): the host's slots and the project's cap. Absent: CPUs − 1 and
   * no project cap. The pool is the slow slot's directory under `env`.
   */
  readonly capacity?: PoolCapacity;
  /** How the daemon finds V8's `gc` for its idle GC (row 011-69). Default `exposeGc`. */
  readonly gc?: () => GcFunction | null;
  /** How the daemon reads its heap in use for the busy GC (row 021-29). Default `readHeapInUse`. */
  readonly heapInUse?: () => number;
  /**
   * Spec 017 D3, D11: each lint tool's provider for the daemon's root. A tool with none gets no
   * lint pass; with none at all no lint pass starts. The `squeal daemon` command gives ESLint's
   * and oxlint's (rows 017-04, 017-05, 017-15).
   */
  readonly lintProviders?: { readonly [T in LintTool]?: (root: AbsolutePath) => LintProvider };
  /**
   * Spec 021 D8 (row 021-11): how the daemon starts a local runner host for
   * each Vitest instance, `squeal runner-host`. The `squeal daemon` command
   * gives its own Node and CLI script. Absent: Vitest runs in this process.
   */
  readonly runnerHost?: RunnerHostLaunch;
  /**
   * Spec 021 D20 (row 021-26): how long, in milliseconds, a local runner
   * host stays up with no call, in place of `runner.hostIdleMinutes`. For tests.
   */
  readonly hostIdleMs?: number;
  /**
   * Row 010-37: how often slow work that cannot start is looked at again
   * (`SlowTierOptions.recheckMs`), at most its default `SLOW_RECHECK_MS`. For tests.
   */
  readonly slowRecheckMs?: number;
  /**
   * Row 026-37 (#301): the start releases the tracked remote machines of
   * removed worktrees in the background. The `squeal daemon` command gives
   * it; absent, as in a daemon a test starts, nothing is pruned.
   */
  readonly remotePrune?: Pick<PruneOptions, "providerOf">;
}

/** A daemon that owns its worktree: lock held, socket bound, worktree registered. */
export interface RunningDaemon {
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly socketPath: AbsolutePath;
  /**
   * Settles once the scheduler started (baseline lookup done, watcher on) and the
   * feed's start pass went through it, its scan mark written or left out, or the
   * daemon gave up. Row 025-52: requests are answered from the watch on, before it.
   */
  readonly ready: Promise<void>;
  readonly exited: Promise<DaemonExit>;
  /**
   * Shuts down in the D10 order: loop, runner, temp dir, `setDaemon(null)`,
   * store, socket, lock. `note`, the exit note; default `daemon stopped: <reason>`.
   */
  stop(
    reason: Extract<DaemonExitReason, "stop-requested" | "signal">,
    note?: string,
  ): Promise<DaemonExit>;
}

/**
 * Starts the daemon of one worktree. Spec 001 D10 and the start order of the
 * wave 2 review inputs: worktree, lock and store (`openDaemon`), then the
 * socket, which answers pings from here on; the worktree row and the daemon
 * record; the policy; the runner, the state sink and the daemon loop, loaded
 * only now so the socket is up within the hooks' spawn budget. Returns a
 * `DaemonExit` when this process must not serve: not a worktree, store
 * newer or unusable, lock lost, socket directory refused.
 *
 * Spec 001 D12 as amended: the daemon has no log file, so every exit after
 * the store opened persists a note with its reason first, start failures
 * included.
 */
export async function startDaemon(options: DaemonOptions): Promise<RunningDaemon | DaemonExit> {
  const now = options.now ?? Date.now;
  const desk = prepareFrontDesk();
  const opened = await openDaemon(options.root, now, options.awaitLockMs);
  if ("reason" in opened) {
    desk.discard();
    return opened;
  }
  pauseAt("store-open");
  let daemon: Daemon;
  try {
    // The socket's runtime dir comes from the environment hooks share, read before it changes.
    const env = options.env ?? { ...process.env };
    // Spec 023 D7.2: a commit worktree's daemon starts no lint pass.
    const commit = commitModeOf(options, opened.root);
    const { lintProviders, ...rest } = options;
    const served = commit === null && lintProviders !== undefined ? { lintProviders } : {};
    if (options.ownsProcess) adoptScratch(opened.scratch);
    daemon = new Daemon(opened, { ...rest, ...served, env }, commit);
  } catch (error) {
    desk.discard();
    return abandon(opened, now, options.log, `daemon exited: could not start: ${message(error)}`);
  }
  return daemon.start(desk);
}

/** The topic of the busy store's episode notes (task 001-422). */
const BUSY_TOPIC = "daemon:store-busy";

/** Exits on purpose (spec 021 D22.2): the store process need not wait out its grace for them. */
const LEAVING: ReadonlySet<DaemonExitReason> = new Set([
  "stop-requested",
  "signal",
  "root-removed",
  "worktree-removed",
  "reinstalled",
]);

class Daemon {
  readonly #log: (line: string) => void;
  readonly #now: () => EpochMs;
  readonly #socketPath: AbsolutePath;
  readonly #startedAt: EpochMs;
  /** Drawn at start: with the version and `#startedAt`, its incarnation (task 001-270). */
  readonly #token = randomUUID();
  /** The incarnation registered before this daemon's (`predecessorIncarnation`, task 001-268). */
  #predecessor: string | null | undefined = undefined;
  /** Its start resumes a rest (`resumesRest`, read before it registers; row 011-91). */
  #resumesRest = false;
  readonly #version = squealVersion();
  #phase: DaemonPhase = "starting";
  #policy: Policy = DEFAULT_POLICY;
  /** Spec 001 D11 (row 025-46): `runner.nice`, read once at daemon start. */
  #startNice = TEST_NICE;
  /**
   * D11 Capacity from the user-level config, read again at each call. The
   * daemon calls it at start and sizes its pool from that reading (001-376).
   */
  readonly #capacity: () => Capacity;
  /** The main worktree's root: `capacity.projects`' key and the pool's project id (review 001-384, B3). */
  readonly #repositoryRoot: AbsolutePath;
  #desk: FrontDesk | null = null;
  /** Row 011-482: the daemon's runner assembly handle (Vitest, listed kinds, remote, containers, listing). */
  #runners: RunnerAssembly | null = null;
  /** Row 026-37: aborts the start's prune of removed worktrees' machines at the exit. */
  readonly #pruning = new AbortController();
  /** Spec 026 D27.4 (row 026-68): the exit aborts a dormant listing in flight. */
  readonly #listingExit = new AbortController();
  #loop: DaemonLoop | null = null;
  /** Spec 015 D4: counts the code each revision changed; opens nothing while complexity is off. */
  #code: CodePass | null = null;
  /** Spec 017 D11: one lint pass per tool, made at its first nudge with the tool in `lint.tools`. */
  readonly #lints = new Map<LintTool, LintPass>();
  /** Spec 025 D19 (row 025-56): the one `lint.sqlite` connection of the lint passes. */
  #lintShare: LintStoreShare | null = null;
  /** Spec 025 D19: the main thread's store, code and lint connections, shrunk at the idle release. */
  readonly #held = new HeldConnections();
  /** Spec 015 D8 (row 015-11): stores each run's coverage records; opens nothing while coverage is off. */
  #coverage: CoverageWriter | null = null;
  /** Spec 021 D22 (row 021-36): sends the code store's writes to the clone's store process. */
  #relay: CodeRelay | null = null;
  /** Spec 018 D14 (row 018-20): CI's export of the nearest main commit; fetches only with `shared.ref`. */
  #shared: SharedReader | null = null;
  /** Row 018-28: the imports whose observed entries this daemon's keys read. */
  #imports: ImportsSeen | null = null;
  /**
   * What its tests leave running, stopped after each tier and at exit (D12).
   * Their mark is the registration's token, which `squeal stop` reads to
   * wait for them (task 001-367).
   */
  readonly #children = new EscapedChildren(this.#token);
  /** Row 023-36 (spec 023 D4 step 11, T3): the paths `status --at --run` asked this daemon to run. */
  readonly #atRun = new AtRunRequests();
  /** Row 023-36: the process groups runs of those paths started, stopped as each run ends. */
  readonly #runGroups: RunRecord;
  /**
   * A `squeal stop` or a step-down was accepted: no tier starts, and those in
   * flight are cancelled (D10; row 011-31).
   */
  #stopRequested = false;
  /** The cancel of the tiers in flight a stop or a step-down began (`#cancelTiers`). */
  #cancelling: Promise<void> = Promise.resolve();
  #starting: Promise<void> = Promise.resolve();
  /** Row 025-52: settles once the start's scan mark is written or left out (`#markScannedAfter`). */
  #scanMark: Promise<void> = Promise.resolve();
  /** Row 025-52: settles once the feed's start pass went through the scheduler, or never will. */
  #startPass: Promise<void> = Promise.resolve();
  /** Row 025-52: false from the watch until `#startPass` settles: a held request hears the startup. */
  #startPassIn = true;
  /** Spec 030 D3.3: the hold tokens of `squeal exec` commands sent to the remote and not ended. */
  readonly #execs = new Set<string>();
  /** Spec 023 D7.3 as amended (row 023-40c): a commit daemon's setup and asks; `null` otherwise. */
  readonly #commitStart: CommitStart | null;
  #stopTimers: () => void = () => {};
  /** Spec 025 D9 (row 025-09): hook writes' front-desk queue waits, logged each minute. */
  #writeWaits: WriteWaitStats | null = null;
  #writeWaitTimer: NodeJS.Timeout | null = null;
  /** Row 011-226: stops the full check it claimed once ready, and gives its claim back. */
  #stopFullCheck: () => Promise<void> = async () => {};
  #lastActive: EpochMs;
  /** Last edit, tier, wait or request; registered consumers are no use (task 001-415). */
  #lastUsed: EpochMs;
  readonly #presence: Presence;
  /** Task 003-42: a timer restart starts from the snapshot its predecessor took. */
  readonly #observedSeen: ObservedSeen = {};
  /** What waits for a busy store, the pass's, the pump's and the timers' writes (task 001-422). */
  readonly #busyWaits: BusyWaits;
  /** Spec 021 D2: the registration, the start's mark and the shutdown's writes, retried. */
  readonly #writes: DaemonWrites;
  /** Spec 011 C9 (row 011-69): one last-resort GC once no tier ran for 60 s. */
  readonly #idleGc: IdleGc;
  /** Row 011-391: the one classifier of a store error; corruption marks the store and stops. */
  readonly #storeFault: (error: unknown) => boolean;
  #exit: Promise<DaemonExit> | null = null;
  /** `#register` committed: only then has its shutdown a mark to write (task 001-276). */
  #registered = false;
  #resolveExit: (exit: DaemonExit) => void = () => {};
  readonly #exited = new Promise<DaemonExit>((resolve) => {
    this.#resolveExit = resolve;
  });

  constructor(
    private readonly opened: OpenedDaemon,
    private readonly options: DaemonOptions,
    /** Spec 023 D7.2 (row 023-39): its commit mode; `null` for a worktree's own daemon. */
    private readonly commit: CommitMode | null = null,
  ) {
    this.#log = options.log ?? (() => {});
    this.#now = options.now ?? Date.now;
    this.#commitStart = commit === null ? null : this.#makeCommitStart(commit);
    this.#socketPath = socketPathFor(opened.worktreeId, options.env);
    this.#runGroups = new RunRecord(runGroupsFile(opened.commonDir, opened.root));
    this.#startedAt = this.#now();
    this.#lastActive = this.#startedAt;
    this.#lastUsed = this.#startedAt;
    this.#presence = { since: this.#startedAt, lastPresentAt: null };
    // One note per episode, under one topic: status lists the latest (task 001-422).
    this.#busyWaits = new BusyWaits({
      now: this.#now,
      note: (text) => this.#note(text, undefined, undefined, BUSY_TOPIC),
    });
    this.#writes = new DaemonWrites(this.#busyWaits);
    this.#idleGc = new IdleGc({
      now: this.#now,
      note: (text) => this.#note(text),
      log: this.#log,
      stopping: () => this.#phase === "stopping",
      // Spec 025 D19 (rows 025-54, 025-56): at idle the relay thread's fallback connection and
      // each SQLite connection the daemon holds give their page cache back.
      release: () => {
        this.#relay?.collect();
        this.#shrinkConnections();
      },
      ...(options.gc === undefined ? {} : { lookup: options.gc }),
      ...(options.heapInUse === undefined ? {} : { heapInUse: options.heapInUse }),
    });
    this.#held.hold(connectionOf(opened.store).db);
    this.#storeFault = storeFaults({
      commonDir: opened.commonDir,
      storeFile: opened.storeFile,
      now: this.#now,
      log: this.#log,
      stop: (text) => void this.#shutdown("store-unusable", 1, text),
    });
    this.#repositoryRoot = repositoryRootOf(opened.root, opened.commonDir);
    this.#capacity = capacityReader({
      repositoryRoot: this.#repositoryRoot,
      env: options.env,
      lastNote: (path) => lastPolicyNote(opened.store, opened.worktreeId, path),
      note: (text) => this.#note(text),
    });
  }

  /** The pool's numbers: the options' when a caller set them, else the user's config (task 001-377). */
  #poolCapacity(): PoolCapacity {
    if (this.options.capacity !== undefined) return this.options.capacity;
    const { hostSlots, projectSlots, backgroundShare } = this.#capacity();
    if (projectSlots === undefined) return { hostSlots, backgroundShare };
    return {
      hostSlots,
      backgroundShare,
      project: { id: this.#repositoryRoot, slots: projectSlots },
    };
  }

  /**
   * Spec 019 D3 (row 019-18): a group's slot counts where the user's config says, by default
   * per repository, as read when the loop starts; a test's `slowRecheckMs` (row 010-37).
   */
  #slowOptions(commonDir: AbsolutePath): SlowTierOptions {
    const recheckMs = this.options.slowRecheckMs;
    return {
      slotScope: { scope: this.#capacity().groupSlotScope, commonDir },
      ...(recheckMs === undefined ? {} : { recheckMs }),
    };
  }

  /**
   * Spec 021 D22 (row 021-36): the code store's connections, whose writes
   * go to the clone's store process; the relay is made at the first ask.
   */
  #codeStore(): Pick<OpenCodeStoreOptions, "connection"> {
    const { commonDir, worktreeId } = this.opened;
    this.#relay ??= new CodeRelay({
      commonDir,
      worktreeId,
      storeSchema: CODE_SCHEMA_VERSION,
      launch: this.options.runnerHost ?? null,
      ...(this.options.env === undefined ? {} : { env: this.options.env }),
      // Spec 021 D22.6: a line a minute in the daemon's log, how its batches went.
      log: this.#log,
    });
    // Spec 025 D19 (row 025-56): each code store connection is held for the idle release.
    const relayed = this.#relay.codeStoreOptions().connection;
    return {
      connection: (db) => {
        this.#held.hold(db);
        return relayed?.(db) ?? new Connection(db);
      },
    };
  }

  /** Spec 025 D19 (row 025-56): the lint passes' one connection, held for the idle release. */
  #lintStoreShare(share: typeof shareLintStore): LintStoreShare {
    this.#lintShare ??= share({
      connection: (db) => new Connection(this.#held.hold(db)),
    });
    return this.#lintShare;
  }

  /** Spec 025 D19 (row 025-56): the idle release's part for the held SQLite connections. */
  #shrinkConnections(): void {
    const { shrunk, inTransaction } = this.#held.shrink();
    const skipped = inTransaction === 0 ? "" : `; ${inTransaction} in a transaction left alone`;
    this.#log(`idle: gave back the page cache of ${shrunk} SQLite connections${skipped}`);
  }

  /** Row 011-482: the host callbacks and facts the runner assembly reads. */
  #assemblyHost(): AssemblyHost {
    const runnerHost =
      this.options.runnerHost === undefined
        ? undefined
        : { ...this.options.runnerHost, nice: this.options.runnerHost.nice ?? this.#startNice };
    return {
      opened: this.opened,
      options: runnerHost === undefined ? this.options : { ...this.options, runnerHost },
      version: this.#version,
      policy: () => this.#policy,
      now: this.#now,
      log: this.#log,
      note: (text, stopped, exitOf, topic) => this.#note(text, stopped, exitOf, topic),
      exiting: () => this.#exit !== null,
      listingExit: this.#listingExit.signal,
      children: this.#children,
      atRun: this.#atRun,
      runGroups: this.#runGroups,
      trackRuns: (runner) => this.#idleGc.track(runner),
      commit: this.#commitStart,
      coverage: () => this.#coverage,
      scheduler: () => this.#loop?.scheduler ?? null,
    };
  }

  async start(desk: PreparedDesk): Promise<RunningDaemon | DaemonExit> {
    const { root, worktreeId } = this.opened;
    try {
      prepareSocketDir(this.#socketPath, this.options.env);
    } catch (error) {
      desk.discard();
      return this.#shutdown("start-failed", 1, `could not start serving: ${message(error)}`);
    }
    try {
      this.#desk = await this.#openDesk(desk);
      // Spec 021 D2: sliced and tried again, the socket served between tries, within the start's bound.
      await this.#writes.write(
        "the daemon's registration",
        () => this.#register(),
        within(DAEMON_START_BUSY_TIMEOUT_MS, () => this.#exit !== null),
      );
    } catch (error) {
      return this.#startFailed(error, `could not start serving: ${message(error)}`);
    }
    this.#claimCommitWorktree();
    this.#pruneRemoteMachines();
    try {
      const { policy, problems } = loadPolicy(root);
      this.#policy = this.#modePolicy(policy);
      this.#startNice = this.#policy.runner.nice;
      if (this.options.ownsProcess) setTestNice(this.#startNice);
      this.#notePolicyProblems(problems);
      this.#noteCommands();
      // Its problems are noted at start, as the policy's are, not at the first backlog tier.
      this.#capacity();
      this.#startTimers();
    } catch (error) {
      return this.#startFailed(error, `daemon exited: could not start: ${message(error)}`);
    }
    // Spec 023 D7.3 as amended (row 023-40c): a commit daemon installs its worktree first.
    this.#starting = this.#commitStart === null ? this.#run() : this.#commitStart.start();
    const ready = this.#starting.then(() => this.#scanMark).catch(() => {});
    return {
      root,
      worktreeId,
      socketPath: this.#socketPath,
      ready,
      exited: this.#exited,
      stop: (reason, note) => this.#shutdown(reason, 0, note ?? `daemon stopped: ${reason}`),
    };
  }

  /** Spec 023 D7.3 as amended (row 023-40c): a commit daemon's install, start and asks. */
  #makeCommitStart(mode: CommitMode): CommitStart {
    return new CommitStart({
      mode,
      root: this.opened.root,
      worktreeId: this.opened.worktreeId,
      store: this.opened.store,
      policy: () => this.#policy,
      scheduler: () => (this.#phase === "stopping" ? null : (this.#loop?.scheduler ?? null)),
      run: () => this.#run(),
      request: (group, paths, options) => this.#requestGroup(group, undefined, paths, options),
      changed: () => {
        if (this.#commitStart !== null) this.#desk?.setCommit(this.#commitStart.snapshot());
      },
      log: this.#log,
    });
  }

  /**
   * Row 026-37 (#301, spec 026 D12.5): once the lock is held, the tracked
   * remote machines of removed worktrees, any repository's, are released
   * and forgotten in the background, as `squeal remote prune` does; since
   * row 026-43 so are those no daemon used for `deleteUnusedHours`. It
   * delays neither the start nor a run, never throws, logs each machine,
   * and ends at the exit.
   */
  #pruneRemoteMachines(): void {
    const prune = this.options.remotePrune;
    if (prune === undefined) return;
    const signal = this.#pruning.signal;
    const env = this.options.env ?? process.env;
    void Promise.all([
      import("../runner-host/remote/prune.js"),
      import("../runner-host/remote/presence.js"),
      import("../runner-host/remote/prune-unused.js"),
    ])
      .then(([{ pruneRemovedWorktrees }, { machineScope }, { causeText }]) =>
        pruneRemovedWorktrees({
          ...prune,
          env,
          signal,
          // Review 0.1.658 N1: only this host's and mount namespace's records, or those of none.
          scope: machineScope(),
          report: (outcome) => {
            const { id, provider, worktreeRoot } = outcome.record;
            // Row 026-43: a machine of a removed worktree, or one no daemon used for `deleteUnusedHours`.
            const of =
              outcome.kind === "kept"
                ? `of worktree ${worktreeRoot}`
                : causeText(outcome.cause, worktreeRoot);
            const what = `remote machine ${id} (${provider}) ${of}`;
            this.#log(
              outcome.kind === "failed"
                ? `${what} not released, still tracked: ${outcome.error}`
                : outcome.kind === "kept"
                  ? `${what} kept: ${outcome.reason}`
                  : `${what} released`,
            );
          },
        }),
      )
      .then((result) => {
        if (result.problem !== undefined) {
          this.#log(`remote prune skipped: ${result.problem.path} ${result.problem.text}`);
        }
      })
      .catch((error: unknown) => this.#log(`remote prune failed: ${message(error)}`));
  }

  /** Spec 023 D7.2: a commit daemon's lock is held; its marker names it, for the sweep. */
  #claimCommitWorktree(): void {
    try {
      this.commit?.worktrees.claim(this.opened.root);
    } catch (error) {
      this.#log(`could not claim the commit worktree: ${message(error)}`);
    }
  }

  /** The policy this daemon runs: a commit daemon's start is lookup-only (spec 023 D7.2). */
  #modePolicy(policy: Policy): Policy {
    return this.commit === null ? policy : commitPolicy(policy);
  }

  /** Spec 023 D7.2: a commit daemon counts no complexity. */
  #codePass(make: () => CodePass): CodePass {
    return this.commit === null ? make() : NO_CODE_PASS;
  }

  /**
   * Spec 023 D7.2: a commit worktree has no edits to watch. Spec 025 Wave 9 (row 025-38):
   * `watcher.legacy` is read at daemon start to select the Linux watcher backend.
   */
  #feedOptions(makeBackend: () => WatcherBackend) {
    return this.commit === null
      ? { backend: makeBackend() }
      : { backend: NO_WATCH, timings: COMMIT_FEED_TIMINGS };
  }

  /** A start's failure; row 011-391: the store's corruption stops it as `store-unusable` instead. */
  #startFailed(error: unknown, text: string): Promise<DaemonExit> {
    this.#storeFault(error);
    return this.#shutdown("start-failed", 1, text);
  }

  /** (Re)starts heartbeat, lifecycle checks and pruning with the current policy. */
  #startTimers(): void {
    this.#stopTimers();
    this.#stopTimers = startTimers({
      ...this.opened,
      policy: this.#policy,
      now: this.#now,
      linkedDir: linkedWorktreeDir(this.opened.root),
      timings: this.options.timings ?? {},
      heartbeatMs: this.#heartbeatMs(),
      presence: this.#presence,
      lastActive: () => this.#lastActive,
      active: (at) => {
        this.#lastActive = at;
      },
      lastUsed: () => this.#lastUsed,
      used: (at) => {
        this.#lastUsed = at;
      },
      work: () => {
        const loop = this.#scheduling();
        return loop === null
          ? null
          : {
              revision: loop.scheduler.status().revision,
              inUse: loop.scheduler.inUse(),
              queued: loop.scheduler.queued(),
            };
      },
      // Row 018-12: each end of a file an explicit request queued is activity for the idle exit.
      requestProgress: () => this.#scheduling()?.scheduler.requestProgress?.() ?? null,
      // Task 003-26: queued runner work, never activity; until the scheduler takes it, asked again.
      observedChanged: () => this.#scheduling()?.scheduler.refreshObserved() ?? false,
      observedSeen: this.#observedSeen,
      // Task 004-29: the last session's departure drains these before the exit.
      slowPending: () => this.#scheduling()?.scheduler.slowPending() ?? false,
      // Task 001-219: so are an explicit checkpoint and a new failure's re-run.
      owedWork: () => this.#scheduling()?.scheduler.owedWork() ?? null,
      // Row 011-93: the drain runs its session's work and leaves the backlog queued.
      pauseBacklog: (on) => this.#loop?.scheduler.pauseBacklog(on),
      // Row 011-163: a drain whose slow files had no run for 60 s once its fast work was done ends.
      slowWaiting: () => this.#scheduling()?.scheduler.slowWaiting() ?? null,
      // Row 021-29: the same check runs the busy GC after a tier.
      idleGc: () => {
        if (this.#phase !== "stopping") this.#idleGc.check();
      },
      // Row 011-74: a holder whose processes are gone, or past its bound, is removed (011 C9).
      commandHolds: () => {
        const loop = this.#scheduling();
        if (loop !== null) void this.#holdInLoop(loop);
      },
      note: (text) => this.#note(text),
      log: this.#log,
      busyWaits: this.#busyWaits,
      storeFault: this.#storeFault,
      shutdown: (reason, text) => {
        // Review wave-22 B2 (D7.2, "at most 3 hours"): the cap stops the tiers as a stop does.
        if (reason === "lifetime-cap") this.#cancelTiers("stop");
        void this.#shutdown(reason, 0, text);
      },
      // Spec 023 D7.2 (row 023-39): a commit daemon's idle period and cap.
      ...(this.commit === null
        ? {}
        : {
            commit: {
              mode: this.commit,
              startedAt: this.#startedAt,
              work: () => {
                const loop = this.#scheduling();
                return loop === null
                  ? null
                  : { queued: loop.scheduler.queued(), running: this.#idleGc.running() };
              },
            },
          }),
    });
  }

  /**
   * Spec 001 D11: a bad policy is a state; "the daemon persists one note and
   * keeps running". One note per distinct problem set: a restart that finds
   * the same problems as the last policy note adds none.
   */
  #notePolicyProblems(problems: readonly string[]): void {
    if (problems.length === 0) return;
    const text = `${POLICY_FILE}: ${describeProblems(problems)}`;
    if (lastPolicyNote(this.opened.store, this.opened.worktreeId) === text) {
      this.#log(text);
      return;
    }
    this.#note(text);
  }

  /**
   * Spec 021 D19.1 (row 021-23): a command of `requires.commands` missing on
   * this daemon's `PATH`, which its test runs get, is named in status; the
   * tests still run. Once found again, the line says so.
   */
  #noteCommands(): void {
    const { store, worktreeId } = this.opened;
    const last = readDaemonNotes(store, worktreeId).findLast((n) => n.topic === COMMANDS_TOPIC);
    const text = commandsLine(this.#policy.requires.commands, last?.text);
    if (text !== null) this.#note(text, undefined, undefined, COMMANDS_TOPIC);
  }

  /**
   * `SchedulerOptions.reloadPolicy`: spec 001 D11, "a revision that changes
   * the file reloads it and re-keys what `inputs` and `env.allowlist`
   * touch". The scheduler re-keys; the daemon restarts its timers for
   * `daemon.*` and `store.*` and notes the reload. The runner reconciles
   * its node:test and pytest projects with the new policy at its next
   * `invalidate`, the same revision's runner part; a file that does not
   * parse keeps the projects (011 C10, *Projects at a reload*, row 011-78),
   * and the `complexity`, `coverage` and `crap` settings (015 D1, row
   * 015-87): with the defaults, a good file again would re-key each check
   * whose key holds coverage, and run it twice.
   */
  #reloadPolicy(): Policy {
    const { policy: loaded, problems, unparsed } = loadPolicy(this.opened.root);
    const { nodeTest, pytest, complexity, coverage, crap } = this.#policy;
    const policy = this.#modePolicy(
      unparsed === true ? { ...loaded, nodeTest, pytest, complexity, coverage, crap } : loaded,
    );
    this.#policy = policy;
    this.#runners?.reconcileContainers(policy);
    if (this.#phase !== "stopping") this.#startTimers();
    const found = problems.length > 0 ? `: ${describeProblems(problems)}` : "";
    this.#note(`${POLICY_FILE} changed; policy reloaded${found}`);
    this.#noteCommands();
    return policy;
  }

  #heartbeatMs(): number {
    return this.options.timings?.heartbeatMs ?? 5_000;
  }

  /**
   * Review wave 2 input 4: the registration (`recordRegistration`: the exit
   * mark, the handoff's end, the row, then the record with the socket and a
   * heartbeat; it reads the clock and the layout where they were read before
   * it, review 0.1.404 B1). A predecessor's `running` rows become `queued` first:
   * with this heartbeat they would read as live claims until the baseline
   * rewrites them (D10 as amended, task 001-205). The heartbeat's last use
   * replaces the predecessor's too (spec 014 D9). Once it committed, the
   * start mark goes: a wait reads the record from here on (review 0.1.350,
   * B1).
   */
  #register(): void {
    const { store, worktreeId: id, root, commonDir } = this.opened;
    store.transaction(() => {
      const existing = store.worktrees.get(id);
      // Before this registration replaces it: whose rows this daemon's ledger finds (001-268).
      this.#predecessor = predecessorIncarnation(existing !== null, store.worktrees.lastDaemon(id));
      // Its heartbeat below ends the rest: whether it resumes one is read first (011 C9).
      this.#resumesRest = resumesRest(store, existing);
      // Rows 011-44 and 011-45: the triggers that move the write markers, for every writer after.
      ensureWriteMarkers(store);
      // Row 005-105: the triggers that keep each known state's birth mark, with the marks of today's.
      ensureBirthMarks(store);
      store.testFileKeys.releaseRunning(id);
      // Row 011-32: a daemon serves, so the handoff a hook claimed ends at the clock's first reading.
      recordRegistration(store, {
        id,
        root,
        commonDir,
        registeredAt: existing?.registeredAt ?? this.#startedAt,
        isMain: () => linkedWorktreeDir(root) === null,
        daemon: {
          socketPath: this.#socketPath,
          startedAt: this.#startedAt,
          heartbeatIntervalMs: this.#heartbeatMs(),
          squealVersion: this.#version,
          token: this.#token,
          // Row 011-140: the script it runs, recorded beside its version.
          executable: process.argv[1] ?? process.execPath,
        },
        now: this.#now,
        exiting: this.#exit !== null,
      });
      recordDaemonUsed(store, id, { usedAt: this.#lastUsed, activeAt: this.#lastActive });
    });
    this.#registered = true;
    clearStartMark(lockFileFor(commonDir, id));
  }

  /** Its registration's incarnation (`daemonIncarnation`). */
  #incarnation(): string {
    return daemonIncarnation({
      squealVersion: this.#version,
      startedAt: this.#startedAt,
      token: this.#token,
    });
  }

  /** Runner, sink and loop. The heavy modules load here, after the socket is up. */
  async #run(): Promise<void> {
    const { root, worktreeId, store, commonDir } = this.opened;
    try {
      const [
        { createDaemonLoop },
        { createWatcherBackend },
        { createStateSink },
        { describeFailure },
        { assembleRunners },
        { createCodePass },
        { mainStoreSource },
        { afterResults },
        { readObjectFormat },
        coverage,
        { Pace },
        { createCoverageWriter },
        lintPass,
        lintIdle,
        lintShare,
      ] = await Promise.all([
        import("../daemon-loop/index.js"),
        import("../watcher/backend.js"),
        import("../state/sink.js"),
        import("../state/fingerprint.js"),
        import("./runner-assembly/assemble.js"),
        import("../code/pass/index.js"),
        import("../code/pass/source.js"),
        import("../code/crap/sink.js"),
        import("../hash/git-index.js"),
        import("../code/coverage/runtime.js"),
        import("../code/coverage/pace.js"),
        import("../code/coverage/writer.js"),
        this.options.lintProviders === undefined ? null : import("../lint/pass/index.js"),
        this.options.lintProviders === undefined ? null : import("../lint/pass/idle.js"),
        this.options.lintProviders === undefined ? null : import("../lint/pass/shared-store.js"),
      ]);
      const runners = assembleRunners(this.#assemblyHost());
      this.#runners = runners;
      const { loop: forLoop, provider } = await runners.opened;
      if (this.#phase === "stopping" || this.#stopRequested) return;
      const format = await readObjectFormat(root);
      // Row 015-45: the writer and the coverage step keep to one half of the main thread together.
      const pace = new Pace(this.#now);
      const codeStore = this.#codeStore();
      // Spec 015 D8: the records, stored at their results' keys off the run's path.
      this.#coverage = createCoverageWriter({
        commonDir,
        codeStore,
        format,
        policy: () => this.#policy,
        resultKey: coverage.mainStoreResultKey(store, worktreeId),
        // Row 015-130: the key the scheduler told, while its result is still the run's.
        resultAtKey: coverage.mainStoreResultAtKey(store, worktreeId),
        skip: (path) => path === provider,
        now: this.#now,
        log: this.#log,
        // Row 015-79: the test files that got no record, by cause, where status reads them.
        note: (text, topic) => this.#note(text, undefined, undefined, topic),
        // Row 015-12: CRAP is judged again once a record is stored.
        onStored: () => this.#code?.soon(),
        pace,
      });
      // Spec 015 D4: outside the scheduler's lanes, with no test permit, nudged after each batch.
      // Spec 023 D7.2: a commit daemon counts no complexity.
      const code = this.#codePass(() =>
        createCodePass({
          worktreeId,
          codeStore,
          root,
          commonDir,
          format,
          source: mainStoreSource(
            store,
            worktreeId,
            () => this.#loop?.scheduler.extraFiles() ?? [],
          ),
          policy: () => this.#policy,
          // The grammars load only once complexity is on (goal 1).
          counter: async () => (await import("../code/pass/counter.js")).treeSitterCounter,
          now: this.#now,
          log: this.#log,
          onError: (error) =>
            isBusy(error)
              ? this.#log(`complexity: ${error.message}`)
              : this.#note(`complexity: ${error.message}`),
          // Spec 015 D9 (row 015-12): the loaders, this worktree's own closures (review 0.1.297 B3)
          // and the records' writer the coverage step reads.
          coverage: {
            main: store,
            closures: () => this.#loop?.scheduler.keyIndex() ?? null,
            writing: () => this.#coverage?.busy() ?? false,
            pace,
          },
        }),
      );
      this.#code = code;
      // Spec 017 D7, D11: beside the code pass, one per tool with a provider, only with
      // `lint.enabled` (goal 1). A pass whose tool `lint.tools` leaves out opens no provider; it
      // removes that tool's states once.
      const lint = () => {
        const providers = Object.entries(this.options.lintProviders ?? {}) as [
          LintTool,
          (root: AbsolutePath) => LintProvider,
        ][];
        for (const [tool, provider] of this.#policy.lint.enabled ? providers : []) {
          if (lintPass === null || lintIdle === null || lintShare === null) continue;
          if (this.#lints.has(tool)) continue;
          // ESLint's notes read as the release before's; another tool's name it.
          const label = tool === "eslint" ? "lint" : `lint (${tool})`;
          const pass = lintPass.createLintPass({
            worktreeId,
            tool,
            root,
            commonDir,
            format,
            source: mainStoreSource(
              store,
              worktreeId,
              () => this.#loop?.scheduler.extraFiles() ?? [],
            ),
            policy: () => this.#policy,
            provider: () => provider(root),
            capacity: () => this.#loop?.scheduler.capacity() ?? null,
            idleIn: lintIdle.lintIdleIn({
              store,
              worktreeId,
              policy: () => this.#policy,
              // Row 011-382: its quiet counts on elapsed time across a calendar step.
              clock: hostClock(this.#now),
              inUse: () => this.#loop?.scheduler.inUse() ?? false,
            }),
            // Row 019-45: a lint group at `pause` or `stop` lints once the agent pauses.
            pauseIn: lintIdle.lintPauseIn({ store, worktreeId, now: this.#now }),
            now: this.#now,
            log: this.#log,
            onError: (error) =>
              isBusy(error)
                ? this.#log(`${label}: ${error.message}`)
                : this.#note(`${label}: ${error.message}`),
            // Row 019-35 (lessons P9): a commit report waiting for lint updates when lint records.
            onRecorded: () => void this.#loop?.scheduler.lintRecorded(),
            // Row 011-302 (gh-154): a keying may block the main thread; the socket names it meanwhile.
            onKeying: (keying) => this.#desk?.step(keyingStep(tool), keying),
            // Spec 025 D19 (row 025-56): one lint.sqlite connection for every tool's pass.
            share: this.#lintStoreShare(lintShare.shareLintStore),
          });
          this.#lints.set(tool, pass);
        }
        for (const pass of this.#lints.values()) pass.nudge();
      };
      const loop = createDaemonLoop({
        root,
        worktreeId,
        store,
        ...forLoop,
        // Row 015-12: stored results nudge the coverage step; nothing while coverage is off.
        sink: afterResults(createStateSink(store, { now: this.#now }), () => code.soon()),
        policy: this.#policy,
        reloadPolicy: (changes) =>
          changes.some((change) => change.path === POLICY_FILE) ? this.#reloadPolicy() : null,
        squealVersion: this.#version,
        // Its registration's: the writer of the re-key moves a wait trusts (task 001-268).
        incarnation: this.#incarnation(),
        ...(this.#predecessor === undefined ? {} : { predecessor: this.#predecessor }),
        ...(this.#resumesRest ? { resumesRest: true } : {}),
        runsDir: storePaths(commonDir).runsDir,
        describeFailure,
        // Row 011-369: the scheduler's one clock, over the daemon's reading.
        clock: hostClock(this.#now),
        // Task 001-422: a busy store's error was retried or noted by its subject; no bare note.
        // Row 011-391: the store's corruption marks it and stops the daemon.
        onError: (error) => {
          if (this.#storeFault(error)) return;
          if (isBusy(error)) this.#log(`daemon error: ${error.message}`);
          else this.#note(`daemon error: ${error.message}`);
        },
        // Row 011-309: a lane's wait for the pool, at its start and its grant.
        log: this.#log,
        // Row 015-130: each committed record tells the coverage writer where it stored each file.
        onRunRecorded: (runId, storedKeys) => this.#coverage?.runRecorded(runId, storedKeys),
        busySliceMs: BUSY_SLICE_MS,
        busyWaits: this.#busyWaits,
        // Task 001-113: a fresh daemon waits for the install with no runner open.
        onReinstall: (note) => void this.#shutdown("reinstalled", 0, note),
        // Row 011-66: set before the loop's close, so a tier that crashes from here is interrupted.
        stopping: () => this.#phase === "stopping",
        // Row 011-106: the directory this code runs from; its removal ends the daemon as a reinstall.
        runtimeDir: RUNTIME_DIR,
        onDropped: (reason) =>
          this.#note(`watcher dropped events (${reason}); a full reconciliation follows`),
        // Spec 023 D7.2: a commit worktree has no edits to watch; spec 025 Wave 9: `watcher.legacy` at start.
        ...this.#feedOptions(() =>
          createWatcherBackend(process.platform, { legacy: this.#policy.watcher?.legacy === true }),
        ),
        // Spec 001 D11 Capacity (tasks 001-376, 001-377): backlog and checkpoint tiers share the
        // user's pool, sized from the user's config as read when the loop starts.
        // Spec 021 D18 (row 021-18): each refusal by the background ceiling is a line in its log.
        capacity: { dir: slowSlotDir(this.options.env), log: this.#log, ...this.#poolCapacity() },
        slow: this.#slowOptions(commonDir),
        afterBatch: () => {
          code.nudge();
          lint();
          this.#shared?.nudge();
        },
        // Row 018-79: a held import re-keys a file again over its changed list.
        onListsChanged: (testFiles) => this.#shared?.listsChanged(testFiles),
      });
      this.#loop = loop;
      // Row 018-28: an import after this point is read again at the retry request that follows it.
      this.#imports = new ImportsSeen(store);
      // Row 025-52 (spec 025 D16): the daemon serves once the feed watches. The feed's start pass,
      // which may wait seconds for the lock a dormant listing's apply turn holds, is not awaited
      // here; the scan mark below waits for it.
      const started = loop.start();
      this.#startPassIn = false;
      this.#startPass = started.then(
        () => {
          this.#startPassIn = true;
        },
        () => {
          this.#startPassIn = true;
        },
      );
      await loop.watching();
      // Spec 018 D14 (row 018-20): at start and when the nearest main commit changes (each batch
      // looks), CI's export of that commit, fetched and imported in the background.
      this.#shared = (await import("../shared/reader.js")).createSharedReader({
        root,
        worktreeId,
        store,
        policy: () => this.#policy,
        now: this.#now,
        note: (text) => this.#note(text),
        log: this.#log,
        imported: () =>
          void this.#imported().catch((error: unknown) =>
            this.#log(`CI results: ${message(error)}`),
          ),
        // Spec 026 D29.1 (row 026-68): the first import keys into the environments a listing records.
        firstPassAfter: loop.scheduler.dormantListingSettled(),
        // Row 018-79: an import re-keys over the lists this worktree keys its files by.
        closure: (testFile) => loop.scheduler.keyIndex()?.closure(testFile)?.paths,
        step: (operation, running) => this.#desk?.step(operation, running),
      });
      // A stop during the start closed nothing yet made: no fetch starts.
      if (this.#exit !== null) this.#shared.close();
      this.#shared.nudge();
      // The first count, or what the revisions stored while no daemon ran changed.
      code.nudge();
      lint();
      this.#scanMark = this.#markScannedAfter(started);
      // Started: from here a write waits as long as a serving daemon's (task 001-161).
      setBusyTimeout(store, DAEMON_BUSY_TIMEOUT_MS);
      // Idle counts from ready: the baseline is work, and the hook that spawned
      // this daemon registers its consumer while it runs.
      this.#lastActive = this.#now();
      this.#lastUsed = this.#lastActive;
      // The idle GC's quiet too, unless a tier runs.
      this.#idleGc.ready();
      if (this.#phase === "starting") {
        this.#setPhase("ready");
        // Row 011-226: the day's full integrity check, off the main thread, once it serves.
        this.#stopFullCheck = startFullCheck({
          store,
          commonDir,
          now: this.#now,
          note: (text) => this.#note(text),
          log: this.#log,
          storeFault: this.#storeFault,
          nice: this.#startNice,
        });
      }
      this.#log(`serving ${root} on ${this.#socketPath}`);
    } catch (error) {
      void this.#startFailed(error, `daemon exited: could not start: ${message(error)}`);
      throw error;
    }
  }

  /**
   * Past the start scan and the feed's start pass: a registration at a
   * session's start from here on records this daemon as scanned, which "none
   * of the files changed here" needs (D6). Row 025-52 (spec 025 D16): written
   * once `started`, the loop's start, says the start pass went through the
   * scheduler, so an edit made while the daemon started is in a revision
   * first. A pass that failed for good, a start that failed, or a stop first
   * leaves no mark. Its `HEAD` is what the no-daemon notice compares at
   * revision 0 (row 026-w2-r3).
   */
  async #markScannedAfter(started: Promise<boolean>): Promise<void> {
    const { root, store, worktreeId } = this.opened;
    const stopping = () => this.#phase === "stopping" || this.#exit !== null;
    try {
      const applied = await started;
      if (stopping()) return;
      if (!applied) {
        this.#log("the start pass did not land: no scan mark for this daemon");
        return;
      }
      const head = await gitHead(root).catch(() => null);
      await this.#writes.write(
        "the start's scan mark",
        () => {
          if (!stopping()) markScanned(store, worktreeId, this.#startedAt, head);
        },
        within(DAEMON_START_BUSY_TIMEOUT_MS, () => this.#exit !== null),
      );
    } catch (error) {
      // A start that failed is `#run`'s to report; the daemon serves on without a mark otherwise.
      if (stopping()) return;
      this.#storeFault(error);
      this.#log(`the start's scan mark: ${message(error)}`);
    }
  }

  #openDesk(desk: PreparedDesk): Promise<FrontDesk> {
    // Row 011-391: a main-store request's corruption marks the store; it is still the answer.
    const watch = <A extends unknown[], T>(call: (...args: A) => T) =>
      watched(this.#storeFault, call);
    const writeWaits = this.#startWriteWaits();
    return desk.open(
      {
        socketPath: this.#socketPath,
        worktreeId: this.opened.worktreeId,
        root: this.opened.root,
        squealVersion: this.#version,
        startedAt: this.#startedAt,
        token: this.#token,
        storeSchema: this.opened.store.schemaVersion,
        ...(this.#commitStart === null ? {} : { commit: true as const }),
      },
      {
        ...this.#requests(watch),
        onWriteWait: (waitMs) => writeWaits.record(waitMs),
        onFailure: (error) =>
          void this.#shutdown("start-failed", 1, `daemon exited: socket failed: ${error.message}`),
        // Caught by the desk, which serves on (review wave-13ak, B1).
        onError: (error) => this.#log(`front desk: ${error.message}`),
      },
    );
  }

  /** The running scheduler loop, or `null` before start settles or while stopping. */
  #scheduling(): DaemonLoop | null {
    return this.#loop === null || this.#phase === "stopping" ? null : this.#loop;
  }

  /** Row 011-302 as amended by row 025-52: the start is under way until its start pass is in. */
  #startUnderWay(): boolean {
    return this.#phase === "starting" || !this.#startPassIn;
  }

  #gate(): RunningGate<DaemonLoop> {
    return {
      starting: () => this.#starting,
      startPass: () => this.#startPass,
      loop: () => this.#scheduling(),
    };
  }

  /**
   * Row 011-455 (card 6, `specifications/011-core/research/request-bridge.md`):
   * every request port method with its stopping rule declared beside it.
   */
  #requests(
    watch: <A extends unknown[], T>(call: (...args: A) => T) => (...args: A) => T,
  ): DaemonRequests {
    const readHolds = () => readCommandHolds(this.opened.store, this.opened.worktreeId).length > 0;
    const specs = {
      requestFullSuite: {
        stopped: { refuse: true },
        watch: true,
        call: async (loop, request) => {
          // A runner that never started gets another chance before the checkpoint is planned.
          this.#runners?.retryVitest();
          // Row 026-108 S1: and a lost remote is reached again, past its backoff.
          this.#runners?.reachRemote();
          return loop.scheduler.requestFullSuite(request);
        },
      },
      requestSlowSuite: {
        stopped: { refuse: true },
        afterStartPass: true,
        watch: true,
        call: (loop) => requestSlowSuite(loop.scheduler),
      },
      /**
       * Spec 019 D6 `squeal run <group>`, as `requestSlowSuite`; `null` for an
       * unknown group. Row 011-302: `held` hears the daemon's startup while the
       * request waits for it, then each holder of the scheduler's lock until
       * the scheduler took the request.
       */
      requestGroup: {
        stopped: { refuse: true },
        afterStartPass: true,
        watch: true,
        before: (_group, held) => {
          if (this.#startUnderWay()) held?.({ kind: "startup", since: this.#startedAt });
        },
        call: (loop, group, held, paths, options) => {
          // Row 026-108 S1: an explicit run reaches a lost remote past its backoff.
          this.#runners?.reachRemote();
          return this.#runGroup(loop, group, held, paths, options);
        },
      },
      /**
       * Lessons, defect 30: the revision of every change made before the
       * request, once stored. The files a wait holds for are read from the
       * store, once its runner part is applied (`answerMoves`, task 001-258):
       * nothing waits here for the refinement, and nothing is held per request.
       * With `paths`, the readers of each at that revision (row 011-234).
       */
      requestSync: {
        stopped: { refuse: true },
        watch: true,
        call: async (loop, paths, read) => {
          await loop.reconcile();
          const { scheduler } = loop;
          if (paths === undefined || scheduler.readers === undefined) {
            return { revision: scheduler.status().revision };
          }
          // Spec 026 D14.5 (row 026-44, agreed with coordinator 89a1b584): a snapshot read never wakes.
          return scheduler.readers(paths, read);
        },
      },
      onActivity: {
        call: () => {
          this.#lastActive = this.#now();
          this.#lastUsed = this.#lastActive;
        },
      },
      onNudge: {
        call: () => this.#loop?.scheduler.nudge(),
      },
      /** `squeal retry` (001-368): the stored requests that may run now are queued. */
      requestRetries: {
        stopped: { skip: true },
        afterStartPass: true,
        call: async (loop) => {
          const { scheduler } = loop;
          // Row 026-108 S1: a retry reaches a lost remote past its backoff.
          this.#runners?.reachRemote();
          // Row 018-28: an import's observed entries key this worktree's files now, as a start would.
          await this.#imports?.take((projects, imports) =>
            scheduler.requestImports(projects, imports),
          );
          await scheduler.requestRetries();
        },
      },
      /**
       * Spec 011 C15: a named wait promotes its test files for `withinMs`. Row
       * 011-445: each promotion it takes is logged (`promotionLogLine`).
       */
      requestPromotion: {
        stopped: { skip: true },
        afterStartPass: true,
        call: async (loop, testFiles, withinMs, wakeCatchUp, selected) => {
          this.#log(promotionLogLine(testFiles.length, withinMs, wakeCatchUp === true, selected));
          await loop.scheduler.promote(testFiles, withinMs, wakeCatchUp);
        },
      },
      /** Spec 011 C15 (row 011-145): a named wait's focused checks of its test files for `withinMs`. */
      requestFocus: {
        stopped: { skip: true },
        afterStartPass: true,
        call: async (loop, testFiles, texts, withinMs) => {
          await loop.scheduler.focus?.(testFiles, texts, withinMs);
        },
      },
      /**
       * Row 011-74 (011 C9, *Hold command*): `squeal hold` added or removed its
       * entry, `squeal start` removed all, or a heartbeat came. A loop not
       * created yet reads them at its start, so only the store rows answer.
       */
      requestHold: {
        stopped: { answer: readHolds },
        awaitStart: false,
        watch: true,
        call: (loop) => this.#holdInLoop(loop),
      },
      // Resume calls hold: re-reads command holds with the same store fallback and no start wait.
      requestResume: {
        stopped: { answer: () => void readHolds() },
        awaitStart: false,
        watch: true,
        call: async (loop) => void (await this.#holdInLoop(loop)),
      },
      requestRemoteSleep: {
        ungated:
          "sleeps the remote lane directly after #starting, independent of the scheduler loop",
        call: async () => {
          await this.#starting;
          return (
            (await this.#runners?.sleepRemote()) ?? {
              kind: "none",
              reason: "this worktree's daemon has no remote lane",
            }
          );
        },
      },
      // Spec 030 D3 (row 030-03): `squeal exec` borrows the remote lane, held, as `remote-sleep` reaches it.
      requestExecBegin: {
        ungated: "places the command on the remote lane after #starting, holding the loop itself",
        call: (token) => this.#execBegin(token),
      },
      requestExecEnd: {
        ungated:
          "sweeps and frees the remote lane after #starting, independent of the scheduler loop",
        call: async (token) => {
          await this.#starting;
          this.#execs.delete(token);
          return (
            (await this.#runners?.execEnd(token)) ?? {
              kind: "none",
              reason: "this worktree's daemon has no remote lane",
            }
          );
        },
      },
      // Row 023-94: a `commit-wake` comes down the asks' channel; it keeps no ask.
      commitAsk: {
        ungated:
          "routes directly to #commitStart while a commit daemon runs, independent of the scheduler loop",
        call:
          this.#commitStart === null
            ? undefined
            : (request) => {
                // Row 026-108 S1 (#343): a proof's ask, or its rerun, reaches a lost remote past its backoff.
                this.#runners?.reachRemote();
                return request.type === "commit-wake"
                  ? this.#commitStart?.wake()
                  : this.#commitStart?.asks.ask(request);
              },
      },
      // Spec 021 D15 (row 021-16): a hook's or a command's writes, in the retried path of D2.
      requestWrite: {
        ungated:
          "passes its own stopping predicate to within(), so sent writes drain through #writes while starting",
        watch: true,
        call: (batch) =>
          this.#writes.write(
            "a hook's or command's writes",
            () => writeBatch(this.opened.store, decodeBatch(batch)),
            within(SENT_WRITE_BOUND_MS, () => this.#phase === "stopping"),
          ),
      },
      // Row 021-20, part two: one try of a write of a file the code gate keeps.
      // Kept outside `watch` (preserved edge, row 011-458): keepInDaemon manages its own store writes.
      requestKeep: {
        ungated:
          "writes through keepInDaemon() to the code and main stores, independent of the scheduler loop",
        call: (request) =>
          keepInDaemon(
            {
              commonDir: this.opened.commonDir,
              codeStore: this.#codeStore(),
              worktreeId: this.opened.worktreeId,
              store: this.opened.store,
              policy: () => this.#policy,
              writes: this.#writes,
              now: this.#now,
            },
            request,
          ),
      },
      // Spec 021 D15 (row 021-20): `squeal import`'s export, imported here in slices.
      requestImport: {
        ungated:
          "passes its own stopping predicate to importInDaemon(), independent of the scheduler loop",
        watch: true,
        call: (request) =>
          importInDaemon(
            {
              root: this.opened.root,
              worktreeId: this.opened.worktreeId,
              store: this.opened.store,
              writes: this.#writes,
              now: this.#now,
              stopping: () => this.#phase === "stopping",
              step: (operation, runningStep) => this.#desk?.step(operation, runningStep),
              // Row 018-79: the lists this worktree keys its files by, once its loop keyed them.
              ...this.#ownLists(),
            },
            request,
          ),
      },
      // The tiers stop now, under a shutdown already begun too; the shutdown after the answer.
      onStop: {
        call: () => {
          this.#cancelTiers("stop");
          setImmediate(
            () => void this.#shutdown("stop-requested", 0, "daemon stopped: squeal stop"),
          );
        },
      },
      // Row 011-31 (C9 as amended 2026-10-20): a step-down cancels its tiers as a stop does.
      onStepDown: {
        call: (version) => {
          this.#cancelTiers("step-down");
          setImmediate(
            () => void this.#shutdown("superseded", 0, stepDownNote(this.#version, version)),
          );
        },
      },
    } satisfies DaemonRequestSpecs<DaemonLoop>;
    return bindRequests(this.#gate(), watch, specs);
  }

  #setPhase(phase: DaemonPhase): void {
    this.#phase = phase;
    this.#desk?.setPhase(phase);
  }

  /**
   * Spec 026 D14.5 as amended 2026-11-30 (row 026-61): after a CI import,
   * the import's observed entries, then its retry request, which wakes a
   * deferred runner or a dormant remote only for a retry the store holds.
   */
  /** Row 018-79: the key index's lists for `squeal import`'s re-key, and the declared inputs. */
  #ownLists(): Pick<ImportInDaemonContext, "closure" | "inputs"> {
    const index = this.#loop?.scheduler.keyIndex() ?? null;
    const { inputs } = this.#policy;
    return index === null
      ? { inputs }
      : { inputs, closure: (testFile) => index.closure(testFile)?.paths };
  }

  #imported(): Promise<void> {
    return running(
      this.#gate(),
      { stopped: { skip: true }, afterStartPass: true },
      async (loop) => {
        const { scheduler } = loop;
        await this.#imports?.take((projects, imports) =>
          scheduler.requestImports(projects, imports),
        );
        await scheduler.requestImportRetries();
      },
    )();
  }

  async #holdInLoop(loop: DaemonLoop): Promise<boolean> {
    try {
      return await loop.scheduler.commandHold();
    } catch (error) {
      this.#log(`could not read the command holds: ${message(error)}`);
      throw error;
    } finally {
      await this.#reconcileExecs();
    }
  }

  /**
   * Spec 030 D3.3 (row 030-03): after each read of the command holds (start,
   * heartbeat, `hold`, `resume`), a `squeal exec` command whose hold is gone
   * frees the remote machine, its tree left dirty for the next attach. A
   * busy store leaves it for the next read.
   */
  async #reconcileExecs(): Promise<void> {
    // No store read while no command was placed: the heartbeat of a daemon without exec reads nothing more.
    if (this.#execs.size === 0) return;
    let live: ReadonlySet<string>;
    try {
      live = new Set(
        readCommandHolds(this.opened.store, this.opened.worktreeId).map((e) => e.token),
      );
    } catch {
      return;
    }
    for (const token of this.#execs) if (!live.has(token)) this.#execs.delete(token);
    await this.#runners?.execReconcile(live)?.catch((error: unknown) => {
      this.#log(`squeal exec: could not free an ended command's machine: ${message(error)}`);
    });
  }

  /**
   * Spec 030 D2, D3.1 (row 030-03): the command of hold `token` placed. Its
   * hold must be in the store; the loop reads it, so no tier runs or stays.
   * A remote placement is recorded on the hold (D6.2); a hold gone
   * meanwhile frees the machine again and fails the request.
   */
  async #execBegin(token: string): Promise<ExecBeginOutcome> {
    await this.#starting;
    const { store, worktreeId } = this.opened;
    if (!readCommandHolds(store, worktreeId).some((entry) => entry.token === token)) {
      throw new Error(`no squeal hold of token ${token} holds this worktree`);
    }
    const loop = this.#scheduling();
    if (loop !== null) await this.#holdInLoop(loop);
    if (!this.#policy.remote.allowed) {
      return {
        placement: "local",
        reason: "remote lanes are forbidden here (remote.allowed: false)",
      };
    }
    const begun = this.#runners?.execBegin(token);
    if (begun === undefined) {
      return { placement: "local", reason: "this worktree's daemon has no remote lane" };
    }
    // From now a heartbeat's reconcile frees the command once its hold is gone, its begin in flight too.
    this.#execs.add(token);
    const outcome = await begun;
    if (outcome.placement !== "remote") {
      this.#execs.delete(token);
      return outcome;
    }
    let recorded: boolean;
    try {
      recorded = setCommandHoldPlacement(store, worktreeId, token, "remote", outcome.machineId);
    } catch (error) {
      // Review 0.1.777 S2: never start a remote child whose hold `squeal start` cannot tell from local.
      const why = `could not record remote placement on the hold: ${message(error)}`;
      this.#log(`squeal exec ${token}: ${why}; unwinding remote placement`);
      this.#execs.delete(token);
      await this.#runners?.execEnd(token)?.catch(() => {});
      return { placement: "refused", reason: why };
    }
    if (recorded) return outcome;
    // Review 0.1.777-r2 B3: keep `token` tracked until `#reconcileExecs` runs so its `size === 0` guard does not skip freeing the sole remote lane.
    await this.#reconcileExecs();
    throw new Error(`the hold of token ${token} ended while its command was placed`);
  }

  async #runGroup(
    loop: DaemonLoop,
    group: string,
    held?: Held,
    paths?: readonly RelativePath[],
    options?: NarrowRunOptions,
  ): Promise<GroupRequested | null> {
    const { scheduler } = loop;
    const requested = await requestGroup(scheduler, group, held, paths, options, this.#policy);
    // Row 023-36 (T3, review wave-20 B8): only an accepted request flags its files.
    flagAccepted(this.#atRun, requested, options);
    return requested;
  }

  #requestGroup(
    group: string,
    held?: Held,
    paths?: readonly RelativePath[],
    options?: NarrowRunOptions,
  ): Promise<GroupRequested | null> {
    if (this.#startUnderWay()) held?.({ kind: "startup", since: this.#startedAt });
    return running(this.#gate(), { stopped: { refuse: true }, afterStartPass: true }, (loop) =>
      this.#runGroup(loop, group, held, paths, options),
    )();
  }

  /**
   * `stopped`, a stop's processes, goes beside the text for status to fold by
   * (task 001-255); `exitOf`, this daemon's incarnation, on its shutdown's
   * note, so status tells that it left from a death (review wave-13af B1).
   */
  #note(text: string, stopped?: StoppedProcesses, exitOf?: string, topic?: string): void {
    this.#log(text);
    const revision = this.#loop?.scheduler.status().revision ?? null;
    const note = {
      text,
      ...(stopped === undefined ? {} : { stopped }),
      ...(exitOf === undefined ? {} : { exitOf }),
      ...(topic === undefined ? {} : { topic }),
    };
    writeNote(
      this.opened.store,
      this.opened.worktreeId,
      { at: this.#now(), revision, ...note },
      () => {},
    );
  }

  /**
   * D10 as amended (task 001-367; row 011-31, C9 as amended 2026-10-20): a
   * `squeal stop`, a step-down or a commit daemon's cap (spec 023 D7.2,
   * review wave-22 B2) cancels the tiers in flight in every lane, as a
   * timeout stops one, and no other starts. A runner that cannot cancel
   * (node:test, pytest) has its processes, every carrier of this daemon's
   * mark, stopped after `CANCEL_GRACE_MS` (D12), so its run ends; what did
   * not complete stays queued for the next daemon.
   */
  #cancelTiers(cause: "stop" | "step-down"): void {
    if (this.#stopRequested) return;
    this.#stopRequested = true;
    const loop = this.#loop;
    if (loop === null) return;
    const closed = loop.close({ cancel: true, cause }).then(
      () => true,
      () => true,
    );
    this.#cancelling = (async () => {
      const grace = sleep(CANCEL_GRACE_MS, false, { ref: false });
      if (await Promise.race([closed, grace])) return;
      const stop = await this.#children.stopMarked().catch(() => null);
      if (stop !== null) this.#note(stop.text, stop.stopped);
    })();
  }

  /**
   * Spec 001 D10 and the review's shutdown order: `loop.close()` (waits for
   * the tier in flight, abandons the open checkpoint; cancels it after a
   * stop or a step-down, `#cancelTiers`), `runner.close()`, what
   * the tests left running (D12), the
   * temp directory once its leftovers are gone, `setDaemon(null)`,
   * `store.close()`. Then the socket, which closing unlinks, and last the
   * lock, so a successor never sees this daemon's socket go away after
   * binding its own. The lock's release removes a start mark still there,
   * as after a start that never registered, before the lock goes
   * (`markStart`); `#step` lets no failure skip it.
   */
  #shutdown(reason: DaemonExitReason, code: 0 | 1, text: string): Promise<DaemonExit> {
    this.#exit ??= (async () => {
      // Review 0.1.623 B1: before the waits below, so a remote acquire in flight holds none of them.
      this.#runners?.beginExit();
      // Row 026-37: the start's prune ends here; the exit waits for none of its releases.
      this.#pruning.abort();
      // Spec 026 D27.4 (row 026-68): a dormant listing in flight ends; its close is awaited below.
      this.#listingExit.abort();
      this.#setPhase("stopping");
      this.#stopTimers();
      this.#shared?.close();
      await this.#markExit();
      this.#note(text, undefined, this.#incarnation());
      await this.#starting.catch(() => {});
      await this.#step("full check", () => this.#stopFullCheck());
      const { store, worktreeId, lock } = this.opened;
      await this.#step("loop.close", async () => {
        await this.#loop?.close(this.#stopRequested ? { cancel: true } : {});
        await this.#cancelling;
      });
      await this.#step("code.close", () => this.#code?.close());
      await this.#step("lint.close", async () => {
        await Promise.all([...this.#lints.values()].map((pass) => pass.close()));
      });
      // Row 015-132: the records of stored results are kept for up to 10 s, the rest dropped.
      // The writer's module is loaded once a writer exists: no static import (row 011-480).
      await this.#step("coverage.close", async () => {
        const writer = this.#coverage;
        if (writer === null) return;
        const { SHUTDOWN_DRAIN_MS } = await import("../code/coverage/writer.js");
        await writer.close({ drainMs: SHUTDOWN_DRAIN_MS });
      });
      // Spec 021 D22.2: a daemon stopped on purpose lets the store process go now if it was the last.
      await this.#step("relay.close", () => this.#relay?.close(LEAVING.has(reason)));
      await this.#step("runner.close", () => this.#runners?.closeRunner());
      // Row 026-68: the listing's hosts closed and its permit released (bounded, D27.4).
      await this.#step("dormant listing", () => this.#runners?.idleListing());
      await this.#step("escaped children", async () => {
        const stop = await this.#children.atExit();
        if (stop !== null) this.#note(stop.text, stop.stopped);
        // Row 023-36: what a `--run` run started that its own stop did not end.
        const left = this.#runGroups.list();
        const ended = runStopNote(await stopRuns(left));
        this.#runGroups.remove(left.map(({ token }) => token));
        if (ended !== null) this.#note(ended.text, ended.stopped);
      });
      await this.#step("temp dir removal", async () => {
        await this.opened.leftovers;
        removeScratch(this.opened.scratch);
      });
      await this.#step("setDaemon", () =>
        this.#writes.write(
          "the daemon's record",
          () => clearRecord(store, worktreeId),
          within(SHUTDOWN_WRITE_MS),
        ),
      );
      await this.#step("store.close", () => store.close());
      await this.#step("socket close", () => this.#desk?.close());
      this.#stopWriteWaits();
      pauseAt("stop-gap");
      // Spec 023 D7.2: under its lock still, so no new daemon takes a tree about to go.
      let said = text;
      if (this.commit !== null && removesAtExit(reason)) {
        const { worktrees } = this.commit;
        const { root } = this.opened;
        // Review wave-22 S1: its report goes to the log, which outlives the store closed above.
        const removal: { outcome?: CommitRemoval | undefined } = {};
        await this.#step("commit worktree removal", async () => {
          removal.outcome = await worktrees.remove(root, this.#log);
        });
        said = removalText(text, root, removal.outcome);
      }
      await this.#step("lock release", () => lock.release());
      const result = exit(reason, code, said);
      this.#resolveExit(result);
      return result;
    })();
    return this.#exit;
  }

  /**
   * Its shutdown's mark, before anything it awaits, which daemon presence
   * reads to tell a kill from here on from a death (task 001-274). A store
   * that cannot take it costs the log line, as a note's does. A daemon not
   * yet registered writes none: a start that fails first leaves no row, which
   * no worktree record would let prune reach (task 001-276). Nor does one
   * whose row a prune took while it ran, checked in the write's transaction
   * (task 001-278). Spec 021 D2: tried again on a busy store, a slice per
   * try, for as long as the one wait it replaced.
   */
  async #markExit(): Promise<void> {
    if (!this.#registered) return;
    const { store, worktreeId } = this.opened;
    try {
      await this.#writes.write(
        "the shutdown's mark",
        () => store.transaction(() => markExit(store, worktreeId, this.#incarnation())),
        within(SHUTDOWN_WRITE_MS),
      );
    } catch (error) {
      this.#log(`could not mark the shutdown: ${message(error)}`);
    }
  }

  /** Spec 025 D9: the minute's hook write waits, logged as `code store: last minute:` is. */
  #startWriteWaits(): WriteWaitStats {
    this.#stopWriteWaits();
    const stats = new WriteWaitStats((text) => this.#log(text));
    this.#writeWaits = stats;
    this.#writeWaitTimer = setInterval(() => {
      const line = stats.take();
      if (line !== null) this.#log(line);
    }, WRITE_WAIT_REPORT_MS);
    this.#writeWaitTimer.unref();
    return stats;
  }

  /** Clears the minute's timer and logs the waits since its last line, if any. */
  #stopWriteWaits(): void {
    if (this.#writeWaitTimer !== null) clearInterval(this.#writeWaitTimer);
    this.#writeWaitTimer = null;
    const line = this.#writeWaits?.take() ?? null;
    this.#writeWaits = null;
    if (line !== null) this.#log(line);
  }

  async #step(name: string, fn: () => unknown): Promise<void> {
    try {
      await fn();
    } catch (error) {
      this.#log(`shutdown: ${name} failed: ${message(error)}`);
    }
  }
}
