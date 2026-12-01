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
import { readDaemonNotes } from "../notes.js";
import { clearRecord, markExit, recordRegistration } from "../presence/events.js";
import { resumesRest } from "../presence/facts.js";
import { clearStartMark } from "../presence/lock-events.js";
import type { RunnerHostLaunch } from "../runner-host/channel.js";
import { bundleRootFor, type ContainerWiring } from "../runner-host/container/index.js";
import type { DaemonRemote } from "../runner-host/remote/daemon-lane.js";
import type { PruneOptions } from "../runner-host/remote/prune.js";
import {
  REMOTE_POOL_TOPIC,
  REMOTE_SUMMARY_TOPIC,
  type RemoteFacts,
} from "../runner-host/remote/summary.js";
import { hostClock } from "../scheduler/clock.js";
import { readCommandHolds } from "../scheduler/hold-rows.js";
import type { SlowTierOptions } from "../scheduler/options.js";
import { ImportsSeen } from "../shared/imports-seen.js";
import type { SharedReader } from "../shared/reader.js";
import { slowSlotDir } from "../slow/slot.js";
import { recordOptimizerOff } from "../state/optimizer-note.js";
import {
  type ActiveContainerProject,
  containerSummaries,
  writeContainerSummary,
} from "../status/container-status.js";
import { gitHead } from "../status/git-head.js";
import {
  readRemotePool,
  readRemoteSummary,
  writeRemotePool,
  writeRemoteSummary,
} from "../status/remote-status.js";
import { BUSY_SLICE_MS, BusyWaits } from "../store/busy.js";
import { isBusy } from "../store/connection.js";
import { setBusyTimeout } from "../store/open.js";
import { lockFileFor } from "../store/paths.js";
import { ensureBirthMarks } from "../store/state-born.js";
import { ensureWriteMarkers } from "../store/write-markers.js";
import { CodeRelay } from "../store-process/relay.js";
import type { Capacity } from "../types/capacity.js";
import type { AbsolutePath, EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type { DaemonExit, DaemonExitReason, DaemonPhase } from "../types/daemon.js";
import { daemonIncarnation, predecessorIncarnation } from "../types/daemon.js";
import type { DormantListingCall } from "../types/dormant-listing.js";
import type { LintTool } from "../types/lint.js";
import type { Policy } from "../types/policy.js";
import { DEFAULT_POLICY } from "../types/policy.js";
import type { RunnerAdapter } from "../types/runner.js";
import { BESIDE_LANE_PREFIX, SLOW_LANE_PREFIX } from "../types/runner.js";
import { listedKinds, projectsOf } from "../types/runner-kinds.js";
import type { LaneDown, NarrowRunOptions, StoppedProcesses } from "../types/scheduler.js";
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
import { consentFor } from "./container-guard.js";
import { type FrontDesk, type PreparedDesk, prepareFrontDesk } from "./desk.js";
import type { DormantListingWiring } from "./dormant-listing-wiring.js";
import { afterEachRun, EscapedChildren } from "./escaped.js";
import { startFullCheck } from "./full-check.js";
import { defaultHostIdleMinutes, hostIdleMs } from "./host-idle.js";
import { type GcFunction, IdleGc } from "./idle-gc.js";
import { importInDaemon } from "./import-request.js";
import { keepInDaemon } from "./keep-request.js";
import { recordDaemonUsed } from "./last-use.js";
import {
  type DaemonTimings,
  type ObservedSeen,
  type Presence,
  startTimers,
  stepDownNote,
} from "./lifecycle.js";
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
import { AtRunRequests, flagAccepted, withRunGroups } from "./run-groups-watch.js";
import { requestSlowSuite } from "./run-slow.js";
import type { RecoveringRunner } from "./runner.js";
import { bindRequests, type DaemonRequestSpecs, type RunningGate, running } from "./running.js";
import { adoptScratch, inRootWhileRunning, removeScratch } from "./scratch.js";
import { storeFaults, watched } from "./store-fault.js";
import { pauseAt } from "./test-pause.js";
import { capacityReader, loadUserConfig, repositoryRootOf } from "./user-config.js";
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
  /** Settles once the scheduler started (baseline lookup done, watcher on) or the daemon gave up. */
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
/** The topic of the note on a Vitest below the root (003 D7 as amended 2026-10-22). */
const VITEST_BELOW_ROOT_TOPIC = "vitest:below-root";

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
  /**
   * D11 Capacity from the user-level config, read again at each call. The
   * daemon calls it at start and sizes its pool from that reading (001-376).
   */
  readonly #capacity: () => Capacity;
  /** The main worktree's root: `capacity.projects`' key and the pool's project id (review 001-384, B3). */
  readonly #repositoryRoot: AbsolutePath;
  #desk: FrontDesk | null = null;
  #runner: RunnerAdapter | null = null;
  /** The Vitest part of `#runner`, which `run --all` asks to retry its creation. */
  #vitest: RecoveringRunner | null = null;
  /**
   * Review 0.1.616 B7: Vitest on its remote lane, which `squeal remote sleep`
   * puts to sleep. Review 0.1.623 B1: the exit's start aborts its acquire.
   */
  #remoteLane: DaemonRemote | null = null;
  /** Row 026-37: aborts the start's prune of removed worktrees' machines at the exit. */
  readonly #pruning = new AbortController();
  /** Spec 026 D27.4 (row 026-68): the exit aborts a dormant listing in flight. */
  readonly #listingExit = new AbortController();
  /** Row 026-68: the dormant listing the scheduler got, whose close the exit waits for. */
  #listing: DormantListingWiring | null = null;
  /** Review 0.1.644 N1: drops retired container projects from the status line at a reload. */
  #reconcileContainers: (policy: Policy) => void = () => {};
  #loop: DaemonLoop | null = null;
  /** Spec 015 D4: counts the code each revision changed; opens nothing while complexity is off. */
  #code: CodePass | null = null;
  /** Spec 017 D11: one lint pass per tool, made at its first nudge with the tool in `lint.tools`. */
  readonly #lints = new Map<LintTool, LintPass>();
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
      ...(options.gc === undefined ? {} : { lookup: options.gc }),
      ...(options.heapInUse === undefined ? {} : { heapInUse: options.heapInUse }),
    });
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
   * Spec 021 D20.4 (row 021-26): `runner.hostIdleMinutes` in milliseconds, the user config's
   * read once here, `squeal.config.json`'s at each use, else from the machine's total memory.
   */
  #hostIdleMs(): () => number {
    const fixed = this.options.hostIdleMs;
    if (fixed !== undefined) return () => fixed;
    const user = loadUserConfig({ env: this.options.env }).config.runner.hostIdleMinutes;
    return hostIdleMs(user, () => this.#policy.runner.hostIdleMinutes, defaultHostIdleMinutes());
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
    return this.#relay.codeStoreOptions();
  }

  /**
   * Spec 027 D5 (row 027-06): the container route of consented container
   * projects, when the daemon starts runner hosts from a bundle it can
   * mount; absent, such a project stays unknown (review 0.1.643 B1). Each
   * target's state goes to its own status row. An earlier daemon's line is
   * cleared first, and the worktree's orphaned containers are reaped when a
   * consented target exists; without Docker that does nothing.
   */
  #containerWiring(
    stateDir: AbsolutePath,
    logRoot: AbsolutePath,
    idleMs: () => number,
  ): { readonly containers?: ContainerWiring } {
    const launch = this.options.runnerHost;
    const { root, worktreeId, commonDir, store } = this.opened;
    try {
      writeContainerSummary(store, worktreeId, "");
    } catch (error) {
      this.#log(`could not clear the container summary: ${message(error)}`);
    }
    if (launch === undefined) return {};
    const projects = listedKinds(this.#policy).flatMap((kind) => projectsOf(this.#policy, kind));
    const consented = projects.some(
      (p) => p.container !== undefined && consentFor(root, p.container, this.options.env) !== null,
    );
    if (consented) {
      void import("../runner-host/container/manager.js")
        .then(({ reapOrphanedContainers }) => reapOrphanedContainers(worktreeId))
        .then((removed) => {
          if (removed.length > 0) this.#log(`removed ${removed.length} orphaned container(s)`);
        })
        .catch((error: unknown) => this.#log(`container sweep skipped: ${message(error)}`));
    }
    // Review 0.1.644 B1: the whole bundle is mounted, so the host finds its runtime files.
    const bundleDir = bundleRootFor(launch.cli);
    if (bundleDir === null) {
      this.#log(
        `containers: no container route: ${launch.cli} is not inside a complete Squeal bundle (its observe/, jest/ and pytest/ runtime files are missing)`,
      );
      return {};
    }
    const summaries = containerSummaries();
    const persist = (text: string): void => {
      this.#log(`containers: ${text === "" ? "none configured" : text}`);
      try {
        writeContainerSummary(store, worktreeId, text);
      } catch (error) {
        this.#log(`could not persist the container summary (${text}): ${message(error)}`);
      }
    };
    this.#reconcileContainers = (policy) => {
      const text = summaries.reconcile(activeContainerProjects(policy));
      if (text !== null) persist(text);
    };
    const containers: ContainerWiring = {
      containers: () => this.#policy.containers,
      worktreeId,
      bundleDir,
      squealCliPath: launch.cli,
      stateDir,
      logRoot,
      commonDir,
      version: this.#version,
      idleMs,
      status: (entry) => {
        // A retired project's late report (a run that ended after the reload) is not shown.
        const configured = activeContainerProjects(this.#policy).some(
          (a) =>
            a.runner === entry.runner && a.project === entry.project && a.target === entry.target,
        );
        if (!configured) return;
        const text = summaries.set(entry);
        if (text !== null) persist(text);
      },
    };
    return { containers };
  }

  /** Spec 021 D8: how node:test and pytest reach a local runner host, when the daemon has one. */
  #processHost(): { readonly launch: RunnerHostLaunch; readonly version: string } | undefined {
    const launch = this.options.runnerHost;
    return launch === undefined ? undefined : { launch, version: this.#version };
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
    const ready = this.#starting.catch(() => {});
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
   * Row 023-40c (T2): a commit daemon's node:test adapters in this process,
   * telling each project's incomplete static closures to its asks; any other
   * daemon's in `host`, as before.
   */
  #commitClosures(
    host: { readonly launch: RunnerHostLaunch; readonly version: string } | undefined,
  ) {
    const start = this.#commitStart;
    if (start === null) return { host };
    return {
      host: undefined,
      closures: (project: string, files: readonly (readonly [RelativePath, readonly string[]])[]) =>
        start.closures(
          project,
          files.map(([path]) => path),
        ),
    };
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

  /** Spec 023 D7.2: a commit worktree has no edits to watch. */
  #feedOptions() {
    return this.commit === null ? {} : { backend: NO_WATCH, timings: COMMIT_FEED_TIMINGS };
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
    this.#reconcileContainers(policy);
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
        { createStateSink },
        { describeFailure },
        { createVitestAdapter },
        { VITEST_ADAPTER_VERSION },
        { vitestTraits },
        nodeTest,
        pytest,
        jest,
        runnerModule,
        { daemonVitestOptions },
        { createCompositeRunner },
        { vitestLaneGroup, laneInstanceWorkers },
        { awaitsInstall },
        { createCodePass },
        { mainStoreSource },
        { afterResults },
        { readObjectFormat },
        coverage,
        { Pace },
        { createCoverageWriter },
        lintPass,
        lintIdle,
      ] = await Promise.all([
        import("../daemon-loop/index.js"),
        import("../state/sink.js"),
        import("../state/fingerprint.js"),
        import("../../runners/vitest/index.js"),
        import("../../runners/vitest/version.js"),
        import("../../runners/vitest/traits.js"),
        import("./node-test-runners.js"),
        import("./pytest-runners.js"),
        import("./jest-runners.js"),
        import("./runner.js"),
        import("./vitest-options.js"),
        import("./composite-runner.js"),
        import("./slow-instance.js"),
        import("../scheduler/install.js"),
        import("../code/pass/index.js"),
        import("../code/pass/source.js"),
        import("../code/crap/sink.js"),
        import("../hash/git-index.js"),
        import("../code/coverage/runtime.js"),
        import("../code/coverage/pace.js"),
        import("../code/coverage/writer.js"),
        this.options.lintProviders === undefined ? null : import("../lint/pass/index.js"),
        this.options.lintProviders === undefined ? null : import("../lint/pass/idle.js"),
      ]);
      const { storePaths } = await import("../store/paths.js");
      // Spec 026 D1 (review 0.1.616 B1): each runner deferred on its own, read from the live policy.
      const { RunnerGate } = await import("../scheduler/runner-gate.js");
      const runnerGate = new RunnerGate(() => this.#policy);
      // Spec 021 D8 (row 021-11): each Vitest instance in a local runner host when `squeal
      // daemon` gives one, whose working directory is the root, so the daemon stays out of it;
      // a host gone is replaced (D7).
      const vitest = (await import("../runner-host/vitest-host.js")).vitestInstances(
        this.options.runnerHost,
        this.#version,
        createVitestAdapter,
      );
      // Spec 021 D20 (row 021-26): a local runner host with no call for this long closes. The
      // user config's minutes win over the project's; the default is the machine's, read once.
      const idleMs = this.#hostIdleMs();
      const around =
        this.options.ownsProcess && !vitest.hosted
          ? inRootWhileRunning(root, this.opened.scratch)
          : undefined;
      // Spec 015 D8 (row 015-11, agreed with the coordinator): the runs Vitest makes with
      // coverage on hand their payloads to the records' writer, made below once the runners
      // opened. With no provider beside the running code, coverage stays off, with one note.
      const provider = coverage.coverageProvider();
      if (provider === null && coverage.coverageOn(this.#policy)) {
        this.#note(coverage.PROVIDER_MISSING_NOTE);
      }
      // One object for every instance, so they share its coverage (row 015-70).
      const vitestOptions = daemonVitestOptions({
        root,
        policy: () => this.#policy,
        provider,
        tempDir: this.opened.scratch.tempDir,
        collected: (run) => this.#coverage?.collected(run),
      });
      // Each Vitest instance's workers carry the mark of its lane (001 D12, task 004-18).
      const vitestInstance = (lane: string, maxWorkers?: number) => () =>
        vitest.create({
          ...vitestOptions,
          note: (text) => this.#note(text),
          optimizer: (projects) => this.#optimizerOff(projects),
          childEnv: this.#children.envFor(lane),
          ...(maxWorkers === undefined ? {} : { maxWorkers }),
        });
      // Spec 003 D7: one runner per configured or detected runner (`runsVitest`), so a
      // project with neither keeps the "project without Vitest" failure note (001 D11).
      // Decided here only: a reload reconciles the projects, not the runners (011 C10).
      const vitestRunner = runnerModule.runsVitest(root, this.#policy)
        ? runnerModule.createRecoveringRunner({
            name: "vitest",
            adapterVersion: VITEST_ADAPTER_VERSION,
            create: vitestInstance("vitest"),
            // Spec 011 C14 (rows 011-145, 011-329): the fast instance runs focused tiers.
            traits: vitestTraits(),
            onFailure: (text) =>
              this.#note(`${text}; every check of this worktree is unknown until the config loads`),
            onRecovered: () => this.#note("Vitest started after the config changed"),
            around,
            ...vitest.recovery,
            // Lane instances keep their own close (D20.5): only the fast one closes when idle.
            ...(vitest.hosted ? { idleMs } : {}),
          })
        : null;
      // Spec 003 D7 as amended 2026-10-22 (row 005-79): a Vitest below the root that
      // detection skips gets one note, read once here, off the hook path; a restart
      // that finds the same directories writes none.
      const vitestBelowRoot = runnerModule
        .readVitestBelowRoot(root)
        .then((dirs) => {
          if (dirs.length === 0) return;
          const text = runnerModule.vitestBelowRootNote(dirs);
          const notes = readDaemonNotes(store, worktreeId);
          if (notes.findLast((n) => n.topic === VITEST_BELOW_ROOT_TOPIC)?.text === text) return;
          this.#note(text, undefined, undefined, VITEST_BELOW_ROOT_TOPIC);
        })
        .catch((error: unknown) =>
          this.#log(`could not read the manifests below the root: ${message(error)}`),
        );
      // Spec 004 D2, 019 D3 (row 019-12): a group lane's own Vitest instance, made per pass of
      // the lane with the group's `maxWorkers`, or `maxParallel` when more, so an idle tier's
      // files run at once (task 004-34); the slow tier's takes `slow.maxWorkers` and
      // `slow.maxParallel` so.
      const laneVitest = (lane: string) => {
        const group = vitestLaneGroup(this.#policy, lane);
        const workers = laneInstanceWorkers(group);
        const whose =
          lane === `${SLOW_LANE_PREFIX}vitest`
            ? "the slow tier's"
            : `group ${group?.name ?? lane}:`;
        return runnerModule.createRecoveringRunner({
          name: "vitest",
          adapterVersion: VITEST_ADAPTER_VERSION,
          create: vitestInstance(lane, workers),
          traits: vitestTraits(),
          onFailure: (text) => this.#note(`${whose} ${text}`),
          around,
          ...vitest.recovery,
        });
      };
      // Spec 011 C4 step 5 (row 011-269): a second fast instance for a tier beside a named wait's
      // batch, `runner.tierSize` wide, made on its first run and closed once no batch is left.
      const besideVitest = () =>
        runnerModule.createRecoveringRunner({
          name: "vitest",
          adapterVersion: VITEST_ADAPTER_VERSION,
          create: vitestInstance(`${BESIDE_LANE_PREFIX}vitest`, this.#policy.runner.tierSize),
          traits: vitestTraits(),
          onFailure: (text) => this.#note(`the tier beside a named wait's batch: ${text}`),
          around,
          ...vitest.recovery,
        });
      // Spec 021 D9, D12 (rows 021-13, 021-14): the remote lane the user names for this
      // repository in remote.json, when its squeal.config.json allows one. Spec 026 D8 (row
      // 026-11): every runner it names, and each tier, over one machine.
      const { createDaemonRemote, vitestOver, vitestRemoteStart, withRemoteRelease } = await import(
        "../runner-host/remote/daemon-lane.js"
      );
      const { healsOnRecovery } = await import("../not-run.js");
      const { recordVerifiedMachine } = await import("../runner-host/remote/machine-record.js");
      const remote = createDaemonRemote({
        root,
        commonDir,
        version: this.#version,
        launch: this.options.runnerHost,
        policy: () => this.#policy,
        // Review 0.1.623 B2: the summary line in its own row, which no other note evicts.
        // Spec 026 D23.1 (row 026-52): the bound pool in its own row beside the summary.
        note: (text, topic, facts, laneDown) =>
          topic === REMOTE_SUMMARY_TOPIC
            ? this.#remoteSummary(text, "summary", facts)
            : topic === REMOTE_POOL_TOPIC
              ? this.#remoteSummary(text, "pool")
              : this.#note(text, undefined, undefined, topic, laneDown),
        lastNote: (topic) =>
          topic === REMOTE_SUMMARY_TOPIC
            ? readRemoteSummary(store, worktreeId)
            : topic === REMOTE_POOL_TOPIC
              ? readRemotePool(store, worktreeId)
              : readDaemonNotes(store, worktreeId).findLast((n) => n.topic === topic)?.text,
        log: this.#log,
        ...(this.options.env === undefined ? {} : { env: this.options.env }),
        // Spec 026 D9 (row 026-13): a proven remote run's records, mapped there, stored as ours.
        remoteCoverage: (runId, testFile, record) =>
          this.#coverage?.recordMapped(runId, testFile, record),
        // Row 026-38 (#304; review 0.1.662 B1): a remote run's proof weighs what its keys keep.
        provenObserved: async (observed) =>
          (await this.#loop?.scheduler.provenObserved?.(observed)) ?? observed.paths,
        // Wave 12 (rows 026-30 + 026-32): once a remote recovers from an outage, re-queue the
        // files left unknown by that outage so they heal automatically.
        onRecovered: () => {
          void this.#loop?.scheduler
            .requeueUnknown?.(healsOnRecovery)
            .then((count) => {
              if (count > 0) this.#log(`remote recovery: re-queued ${count} unknown test file(s)`);
            })
            .catch((error: unknown) =>
              this.#log(`remote recovery: could not re-queue unknown files: ${message(error)}`),
            );
        },
        // Spec 026 D26.1 (row 026-65): the machine a remote-key connect verified, for the clone.
        onVerifiedMachine: (pool, machine) => {
          try {
            recordVerifiedMachine(store, pool, machine, this.#now());
          } catch (error) {
            this.#log(`remote ${pool.name}: verified machine not recorded: ${message(error)}`);
          }
        },
        // Spec 026 D21.3 (row 026-54): a stack that waited for a lease got one; the owed work runs.
        onBound: () => runnerGate.remoteBound(),
        // Spec 026 D29.3 (row 026-70): the dormant line names the recorded machine under remote-key.
        machineRecords: store,
      });
      this.#adoptRemote(remote);
      // Spec 026 D14.2 (row 026-44): a dormant remote shuts every runner until a wake.
      runnerGate.attachRemote(remote);
      const onRemote = remote === null ? {} : { remote: remote.wrap };
      // Spec 021 D8 (row 021-12): node:test and pytest in local runner hosts, as Vitest.
      const host = this.#processHost();
      // Spec 027 D5 (row 027-06): consented container projects in their managed containers.
      const inContainers = this.#containerWiring(
        storePaths(commonDir).dir,
        storePaths(commonDir).runsDir,
        idleMs,
      );
      // Spec 026 D27, D28.1 (row 026-68): a dormant worktree lists on this machine with hosts
      // of its own, never the shared runners, gates or lanes below.
      this.#listing = await this.#dormantListing(remote, host, (signal) =>
        vitest.create(
          {
            ...vitestOptions,
            // D27.5: what the listing's adapter tells goes to the log, no note.
            note: this.#log,
            optimizer: (projects) => this.#optimizerOff(projects),
            childEnv: this.#children.envFor("vitest"),
          },
          // D27.4 (review 0.1.680): the listing's deadline or abort ends a host still starting.
          signal,
        ),
      );
      // Row 011-78 (011 C10, *Projects at a reload*), row 011-451: one loop over the listed kinds.
      const { createListedRunnerSets } = await import("./process-runners.js");
      const commonRunners = {
        root,
        host,
        idleMs,
        tempDir: this.opened.scratch.tempDir,
        childEnv: this.#children.env,
        tierSize: () => this.#policy.runner.tierSize,
        note: (text: string, topic?: string) => this.#note(text, undefined, undefined, topic),
        ...onRemote,
        ...inContainers,
      };
      const stateDir = storePaths(commonDir).dir;
      const runnerCoverage = {
        enabled: () => coverage.coverageOn(this.#policy),
        children: () => this.#policy.coverage.children,
        collected: (run: Parameters<CoverageWriter["collected"]>[0]) =>
          this.#coverage?.collected(run),
      };
      const listedSets = createListedRunnerSets(() => this.#policy, {
        "node-test": (projects) =>
          nodeTest.createNodeTestRunnerSet(projects, {
            ...commonRunners,
            // Spec 023 D7.3 (row 023-40c, T2): a commit daemon's node:test adapters stay in this
            // process, so they tell their incomplete static closures to its asks.
            ...this.#commitClosures(host),
            inputs: () => this.#policy.inputs,
            coverage: runnerCoverage,
          }),
        pytest: (projects) =>
          pytest.createPytestRunnerSet(projects, {
            ...commonRunners,
            stateDir,
            latestNote: (topic) =>
              readDaemonNotes(store, this.opened.worktreeId).findLast((n) => n.topic === topic)
                ?.text,
          }),
        jest: (projects) =>
          jest.createJestRunnerSet(projects, {
            ...commonRunners,
            stateDir,
            observe: () => this.#policy.observe.runtimeInputs,
            coverage: runnerCoverage,
          }),
      });
      // Spec 026 D8.1: the runner's own lane sends its edit and background tiers; each slow or
      // group lane, and a tier beside a named wait's batch, gets a remote host of its own per
      // pass, started as a local instance of its lane would be.
      const vitestLanes = (fast: RecoveringRunner) =>
        vitestOver(remote, {
          fast,
          lane: laneVitest,
          beside: besideVitest,
          start: (lane) =>
            vitestRemoteStart({
              ...vitestOptions,
              note: (text) => this.#note(text),
              childEnv: this.#children.envFor(lane),
              ...instanceWorkers(lane),
            }),
        });
      const instanceWorkers = (lane: string): { maxWorkers?: number } => {
        const workers = lane.startsWith(BESIDE_LANE_PREFIX)
          ? this.#policy.runner.tierSize
          : laneInstanceWorkers(vitestLaneGroup(this.#policy, lane));
        return workers === undefined ? {} : { maxWorkers: workers };
      };
      // Row 011-69: each run, of any lane, is a tier the idle GC waits for and,
      // row 021-29, after whose end the busy GC looks at the heap.
      const runner = this.#idleGc.track(
        afterEachRun(
          withRunGroups(
            withRemoteRelease(
              createCompositeRunner(
                vitestRunner === null ? [] : [vitestLanes(vitestRunner)],
                listedSets,
                runnerGate,
              ),
              remote,
            ),
            {
              requests: this.#atRun,
              record: this.#runGroups,
              note: ({ text, stopped }) => this.#note(text, stopped),
            },
          ),
          this.#children,
          ({ text, stopped }) => this.#note(text, stopped),
        ),
      );
      this.#vitest = vitestRunner;
      this.#runner = runner;
      await Promise.all([
        ...(await openedAtStart(
          () => awaitsInstall(root),
          vitest.hosted ? null : vitestRunner,
          host,
          listedSets,
          runnerGate.shut("vitest"),
        )),
        vitestBelowRoot,
      ]);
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
          if (lintPass === null || lintIdle === null || this.#lints.has(tool)) continue;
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
          });
          this.#lints.set(tool, pass);
        }
        for (const pass of this.#lints.values()) pass.nudge();
      };
      const loop = createDaemonLoop({
        root,
        worktreeId,
        store,
        runner,
        runnerGate,
        ...this.#listingOption(),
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
        // Spec 023 D7.2: a commit worktree has no edits to watch.
        ...this.#feedOptions(),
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
      });
      this.#loop = loop;
      // Row 018-28: an import after this point is read again at the retry request that follows it.
      this.#imports = new ImportsSeen(store);
      await loop.start();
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
        step: (operation, running) => this.#desk?.step(operation, running),
      });
      // A stop during the start closed nothing yet made: no fetch starts.
      if (this.#exit !== null) this.#shared.close();
      this.#shared.nudge();
      // The first count, or what the revisions stored while no daemon ran changed.
      code.nudge();
      lint();
      // Past the start scan: a registration at a session's start from here on records this
      // daemon as scanned, which "none of the files changed here" needs (D6). Its `HEAD` is what
      // the no-daemon notice compares at revision 0 (row 026-w2-r3).
      const head = await gitHead(root).catch(() => null);
      await this.#writes.write(
        "the start's scan mark",
        () => markScanned(store, worktreeId, this.#startedAt, head),
        within(DAEMON_START_BUSY_TIMEOUT_MS, () => this.#exit !== null),
      );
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
        });
      }
      this.#log(`serving ${root} on ${this.#socketPath}`);
    } catch (error) {
      void this.#startFailed(error, `daemon exited: could not start: ${message(error)}`);
      throw error;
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

  #gate(): RunningGate<DaemonLoop> {
    return {
      starting: () => this.#starting,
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
          this.#vitest?.retry();
          return loop.scheduler.requestFullSuite(request);
        },
      },
      requestSlowSuite: {
        stopped: { refuse: true },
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
        watch: true,
        before: (_group, held) => {
          if (this.#phase === "starting") held?.({ kind: "startup", since: this.#startedAt });
        },
        call: (loop, group, held, paths, options) =>
          this.#runGroup(loop, group, held, paths, options),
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
        call: async (loop) => {
          const { scheduler } = loop;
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
        call: async (loop, testFiles, withinMs, wakeCatchUp, selected) => {
          this.#log(promotionLogLine(testFiles.length, withinMs, wakeCatchUp === true, selected));
          await loop.scheduler.promote(testFiles, withinMs, wakeCatchUp);
        },
      },
      /** Spec 011 C15 (row 011-145): a named wait's focused checks of its test files for `withinMs`. */
      requestFocus: {
        stopped: { skip: true },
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
            (await this.#remoteLane?.sleepRemote()) ?? {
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
            : (request) =>
                request.type === "commit-wake"
                  ? this.#commitStart?.wake()
                  : this.#commitStart?.asks.ask(request),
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
  #imported(): Promise<void> {
    return running(this.#gate(), { stopped: { skip: true } }, async (loop) => {
      const { scheduler } = loop;
      await this.#imports?.take((projects, imports) => scheduler.requestImports(projects, imports));
      await scheduler.requestImportRetries();
    })();
  }

  async #holdInLoop(loop: DaemonLoop): Promise<boolean> {
    try {
      return await loop.scheduler.commandHold();
    } catch (error) {
      this.#log(`could not read the command holds: ${message(error)}`);
      throw error;
    }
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
    if (this.#phase === "starting") held?.({ kind: "startup", since: this.#startedAt });
    return running(this.#gate(), { stopped: { refuse: true } }, (loop) =>
      this.#runGroup(loop, group, held, paths, options),
    )();
  }

  /** What the newest Vitest instance's config turns the optimizer on in (D4, task 001-181). */
  #optimizerOff(projects: readonly string[]): void {
    try {
      recordOptimizerOff(this.opened.store, this.opened.worktreeId, projects);
    } catch (error) {
      this.#log(`could not record the optimizer note: ${String(error)}`);
    }
  }

  /**
   * `stopped`, a stop's processes, goes beside the text for status to fold by
   * (task 001-255); `exitOf`, this daemon's incarnation, on its shutdown's
   * note, so status tells that it left from a death (review wave-13af B1).
   */
  #note(
    text: string,
    stopped?: StoppedProcesses,
    exitOf?: string,
    topic?: string,
    laneDown?: LaneDown,
  ): void {
    this.#log(text);
    const revision = this.#loop?.scheduler.status().revision ?? null;
    const note = {
      text,
      ...(stopped === undefined ? {} : { stopped }),
      ...(exitOf === undefined ? {} : { exitOf }),
      ...(topic === undefined ? {} : { topic }),
      ...(laneDown === undefined ? {} : { laneDown }),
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
   * Spec 026 D12.1 (review 0.1.623 B2): the remote's summary line, kept in
   * its own row (`writeRemoteSummary`); an empty one removes it. Spec 026
   * D23.1 (row 026-52): `pool`, the bound pool's name in its row beside it
   * (`writeRemotePool`).
   */
  #remoteSummary(text: string, row: "summary" | "pool" = "summary", facts?: RemoteFacts): void {
    if (text !== "" && row === "summary") this.#log(text);
    try {
      if (row === "summary") {
        writeRemoteSummary(this.opened.store, this.opened.worktreeId, text, facts);
      } else {
        writeRemotePool(this.opened.store, this.opened.worktreeId, text);
      }
    } catch (error) {
      this.#log(`could not persist the remote's ${row} (${text}): ${String(error)}`);
    }
  }

  /**
   * Spec 026 D25.2, D27, D28.2 (row 026-68): the dormant listing the
   * scheduler gets, over adapters of its own: Vitest through `vitest` when
   * the daemon runs it, node:test through `localNodeTestAdapter`. `null`
   * with no remote, an eager entry or `listWhenDormant: false`.
   */
  async #dormantListing(
    remote: DaemonRemote | null,
    host: { readonly launch: RunnerHostLaunch; readonly version: string } | undefined,
    vitest: (signal: AbortSignal) => Promise<RunnerAdapter>,
  ): Promise<DormantListingWiring | null> {
    if (remote === null) return null;
    const { root, commonDir, worktreeId, store } = this.opened;
    const [{ createDormantListing }, { dormantListingFor, remoteStackOf }, nodeTest, runner] =
      await Promise.all([
        import("./dormant-listing.js"),
        import("./dormant-listing-wiring.js"),
        import("./node-test-runners.js"),
        import("./runner.js"),
      ]);
    return dormantListingFor({
      found: remoteStackOf(root, commonDir, this.options.env),
      store,
      squealVersion: this.#version,
      exit: this.#listingExit.signal,
      log: this.#log,
      list: () =>
        createDormantListing({
          policy: () => this.#policy,
          ...(runner.runsVitest(root, this.#policy) ? { vitest } : {}),
          nodeTest: (project, signal) =>
            nodeTest.localNodeTestAdapter(
              project,
              {
                root,
                tempDir: this.opened.scratch.tempDir,
                childEnv: this.#children.env,
                tierSize: () => this.#policy.runner.tierSize,
                inputs: () => this.#policy.inputs,
                note: this.#log,
                ...(host === undefined ? {} : { host }),
              },
              signal,
            ),
          permitDir: slowSlotDir(this.options.env),
          owner: { pid: process.pid, worktreeId },
          log: this.#log,
        }),
    });
  }

  /** The scheduler's `dormantListing` option (D28.1), when the daemon offers one. */
  #listingOption(): { readonly dormantListing?: DormantListingCall } {
    return this.#listing === null ? {} : { dormantListing: this.#listing.call };
  }

  /** Review 0.1.623 B1: `remote` kept; an exit that began during the start aborts its acquire. */
  #adoptRemote(remote: DaemonRemote | null): void {
    this.#remoteLane = remote;
    if (this.#exit !== null) remote?.beginExit();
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
      this.#remoteLane?.beginExit();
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
      await this.#step("coverage.close", () => this.#coverage?.close());
      // Spec 021 D22.2: a daemon stopped on purpose lets the store process go now if it was the last.
      await this.#step("relay.close", () => this.#relay?.close(LEAVING.has(reason)));
      await this.#step("runner.close", () => this.#runner?.close());
      // Row 026-68: the listing's hosts closed and its permit released (bounded, D27.4).
      await this.#step("dormant listing", () => this.#listing?.idle());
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

/**
 * The runners a daemon opens as it starts, all in this process. Task 001-100:
 * while no dependencies are installed nothing loads Vitest, so the first call
 * after the install imports it from the worktree's own `node_modules`. The
 * node:test graphs build here too, off the hook path (review wave 1,
 * inputs). Spec 021 D20.1 (row 021-26): a runner in a local runner host
 * (`host`, and a hosted Vitest passed as `null`) starts on its first call.
 * Spec 026 D1.2 (review 0.1.616 B1): a deferred Vitest (`vitestDeferred`)
 * starts on its first call too, which an explicit request makes.
 */
export async function openedAtStart(
  installing: () => Promise<boolean>,
  vitest: RecoveringRunner | null,
  host: unknown,
  sets: readonly { members(): readonly RecoveringRunner[] }[],
  vitestDeferred = false,
): Promise<Promise<boolean>[]> {
  const later = vitest === null || vitestDeferred || (await installing());
  const opened = later ? [] : [vitest.open()];
  if (host !== undefined) return opened;
  return [...opened, ...sets.flatMap((set) => set.members().map((runner) => runner.open()))];
}

/** Review 0.1.644 N1: the container projects `policy` configures, by runner. */
function activeContainerProjects(policy: Policy): ActiveContainerProject[] {
  return listedKinds(policy).flatMap((runner) =>
    projectsOf(policy, runner).flatMap((p) =>
      p.container === undefined ? [] : [{ runner, project: p.name, target: p.container }],
    ),
  );
}
