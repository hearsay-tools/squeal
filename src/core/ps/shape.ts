import type { AbsolutePath, EpochMs, WorktreeId } from "../types/common.js";
import type { PsContainer } from "./containers.js";
import type { MemoryKind, PsPlatform } from "./source.js";
import type { PsStoreProcess } from "./store-processes.js";

/*
 * Spec 014 D8: the versioned shape `squeal ps --json` prints. `render.ts`
 * is a layer on top of it. A value `ps` could not read is `null` and
 * `unknown` names it; it never reads as zero (vision, principle 2). Sizes
 * are bytes, CPU is in percent of one CPU, shares are percents, times are
 * epoch ms. Changes are additive; a change of meaning raises `v`.
 */

export const PS_SHAPE_VERSION = 1;

export interface PsSnapshot {
  readonly v: typeof PS_SHAPE_VERSION;
  /** When the first sample was taken. */
  readonly at: EpochMs;
  /** The CPU window, from the first sample to the second (D4). */
  readonly sampleMs: number;
  readonly platform: PsPlatform;
  /** What each `privateBytes` holds; with `rss` (macOS), sums count shared pages more than once (D10). */
  readonly memory: MemoryKind;
  readonly host: PsHost;
  readonly squeal: PsSqueal;
  /** The current repository first, the others by CPU over the sample (D1). */
  readonly repositories: readonly PsRepository[];
  /** Flagged processes no live daemon owns: `orphan-test-process`, `orphan-waiter`, `foreign-permit` (D7). */
  readonly orphans: readonly PsOrphan[];
  readonly files: readonly PsFileFlag[];
  /** With `--full`: the files that never get a flag, counted by kind (D7); `null` without it. */
  readonly unflaggedFiles: readonly PsUnflaggedFiles[] | null;
  /** Spec 023 D6: the temporary checkouts, by path; absent from a snapshot that did not read them. */
  readonly checkouts?: readonly PsCheckout[];
  /** Spec 021 D22.2 (row 021-36): the store processes; absent from a snapshot that did not read them. */
  readonly storeProcesses?: readonly PsStoreProcess[];
  /** Spec 027 D7.3 (row 027-06): Squeal's managed containers; absent from a snapshot that did not list them. */
  readonly containers?: readonly PsContainer[];
  /**
   * Spec 030 D6.1 (row 030-05): the `squeal exec` and `squeal hold` commands
   * that run now, by worktree; absent from a snapshot that did not read them.
   */
  readonly heldCommands?: readonly PsHeldCommand[];
  /** Every flag of the snapshot: on daemons, processes, orphans, files and checkouts. */
  readonly flags: number;
  readonly unknown: readonly PsUnknown[];
}

/**
 * Spec 030 D6.1 (row 030-05): one `squeal exec` or `squeal hold` that runs
 * now. Its costs are its local processes' (the wrapper, the command and
 * their descendants) over the sample; `null` for a remote one, whose
 * command's compute is the remote machine's, and when unread.
 */
export interface PsHeldCommand {
  /** Its worktree; `null` for a command no store in view records (a hold with no store). */
  readonly root: AbsolutePath | null;
  readonly worktreeId: WorktreeId | null;
  readonly command: string;
  /** As its start recorded it; `null` before it was placed, or from a release before 030. */
  readonly placement: "local" | "remote" | null;
  /** The remote machine's id, with `remote`; else `null`. */
  readonly remoteMachineId: string | null;
  /** The command's process, else its wrapper's; `null` when neither is recorded. */
  readonly pid: number | null;
  readonly wrapperPid: number | null;
  readonly cpuPct: number | null;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
  /** The host permit `pool.<i>.lock` it holds; `null` while it holds none (remote, or waiting). */
  readonly permitIndex: number | null;
  /** Its hold's latest end; `null` for a command no store records. */
  readonly until: EpochMs | null;
  /** `until` less the snapshot's time, at least 0; `null` with no `until`. */
  readonly remainingMs: number | null;
}

export interface PsHost {
  readonly load: readonly [number, number, number] | null;
  readonly cpus: number;
  readonly cpuPressure: number | null;
  readonly memoryPressure: { readonly some: number; readonly full: number } | null;
  readonly memTotal: number | null;
  readonly memAvailable: number | null;
  readonly swapTotal: number | null;
  readonly swapUsed: number | null;
  /** The host's busy CPU over the sample, in percent of all its CPUs (`/proc/stat`). */
  readonly busyCpuPct: number | null;
}

export interface PsSqueal {
  readonly daemons: number;
  readonly testProcesses: number;
  /**
   * Every daemon and test process with its descendants, over the sample,
   * and each local held command's processes (spec 030 D6.1).
   */
  readonly cpuPct: number | null;
  /** `cpuPct` over the host's busy CPU in the same window (D6). */
  readonly cpuShare: number | null;
  readonly privateBytes: number | null;
  /** `privateBytes` over `memTotal - memAvailable` (D6). Swap is stated apart. */
  readonly memoryShare: number | null;
  readonly swapBytes: number | null;
  /** What each of the three sums leaves out (014-24). */
  readonly skipped: PsSkipped;
  readonly pool: PsPool;
}

/**
 * How many processes' values a sum leaves out, whole or in part: with any,
 * the sum is a lower bound (D8). A value is left out whole when it is
 * unknown, and in part when it is a lower bound itself: a CPU whose reaper
 * the two samples do not show, or whose children's times are unread
 * (`reviews/wave-4.md` B3, S1). A process that ended in the window holds no
 * memory and adds 0, and its CPU in the window counts in the ancestor that
 * waited for it (D4): neither is left out.
 */
export interface PsSkipped {
  readonly cpuPct: number;
  readonly privateBytes: number;
  readonly swapBytes: number;
}

export interface PsPool {
  /** The host's slots (011 C10). */
  readonly slots: number;
  /**
   * Permits held: the `/proc/locks` holders of `pool.<i>.lock`, `slow*.lock`
   * and `group.<name>.<i>.lock`, in the pool's directories and their
   * repositories' `repo.<key>` (D6; spec 019 D3, row 019-16).
   */
  readonly held: number | null;
  /**
   * The busy CPUs below which background tiers take a permit (spec 021
   * D18, row 021-18): `capacity.backgroundShare` of the CPUs. Absent from
   * a shape made before it.
   */
  readonly ceiling?: number;
}

export interface PsRepository {
  /** The git common dir; `null` for daemons whose repository could not be read. */
  readonly commonDir: AbsolutePath | null;
  readonly current: boolean;
  /** Its daemons and test processes with their descendants, as `PsSqueal`'s sums (014-24). */
  readonly cpuPct: number | null;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
  readonly skipped: PsSkipped;
  readonly daemons: readonly PsDaemon[];
}

/** D2: what the held lock and the store row say; `unknown` without locks (D10). */
export type DaemonPhase = "serving" | "starting" | "waiting" | "stopping" | "unknown";

export interface PsDaemon {
  readonly pid: number;
  readonly phase: DaemonPhase;
  /**
   * The STATE column: the phase, or an information state (D7): `draining 22m left`,
   * `older (session <pid> holds it)` or `draining 22m left, older`.
   */
  readonly state: string;
  readonly worktreeId: WorktreeId | null;
  readonly root: AbsolutePath | null;
  readonly version: string | null;
  /** The harness whose install it runs from: `claude`, `codex`; `null` for a checkout's `dist`. */
  readonly harness: string | null;
  readonly startedAt: EpochMs | null;
  readonly cpuPct: number | null;
  readonly cpuMs: number | null;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
  /** Pool permits it holds (D6). */
  readonly permits: number | null;
  readonly work: PsWork;
  readonly consumers: readonly PsConsumer[];
  readonly processes: readonly PsTestProcess[];
  readonly flags: readonly PsFlag[];
  /** Spec 021 D17 (row 021-14): its runner hosts; absent when it has none. */
  readonly hosts?: readonly PsRunnerHost[];
}

/**
 * A runner host of a daemon (spec 021 D17): a local `squeal runner-host`,
 * or for a remote one the user's `ssh` here, whose costs are this machine's.
 */
export interface PsRunnerHost {
  readonly pid: number;
  readonly runner: string | null;
  /** The SSH destination of a remote host; `null` for a local one. */
  readonly target: string | null;
  /**
   * Spec 026 D12.2 (row 026-20): the tracked machine a remote host runs on,
   * from `remote-machines.json`: its provider, id and state. Absent for a
   * local host, and for a remote one no tracked machine matches.
   */
  readonly machine?: {
    readonly provider: string;
    readonly id: string;
    readonly state: "awake" | "sleeping" | "detached" | "deleting";
  };
  readonly startedAt: EpochMs | null;
  readonly cpuPct: number | null;
  readonly cpuMs: number | null;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
}

export interface PsWork {
  /** `test_file_keys` that are `queued` (D3). */
  readonly pending: number | null;
  /** `test_file_keys` that are `running`. */
  readonly running: number | null;
  /** Its open runs since it started (D3), oldest first; empty when none is. */
  readonly tiers: readonly PsTier[];
  /** Its open checkpoints since it started, oldest first: a `run --all` and a `run --fast` can overlap. */
  readonly checkpoints: readonly PsCheckpoint[];
  readonly departedAt: EpochMs | null;
  /** While `draining`: the time until `daemon.idleExitMinutes` after the departure. */
  readonly drainLeftMs: number | null;
  /** D9: the last use the daemon records with its heartbeat; `null` for a release that does not. */
  readonly lastUsedAt: EpochMs | null;
}

/** One open run: `runs` with `end_state IS NULL AND started_at >= daemon_started_at` (D3). */
export interface PsTier {
  readonly runId: string;
  /** `null` where the store names none (an edit's tier). */
  readonly lane: string | null;
  readonly files: number;
  readonly startedAt: EpochMs;
  readonly checkpointId: string | null;
}

/** An open checkpoint: `checkpoints` with `completed_at IS NULL` since the daemon started (D3). */
export interface PsCheckpoint {
  readonly id: string;
  readonly startedAt: EpochMs;
  /** `fast` or `slow` for a one-lane checkpoint; `null` for both. */
  readonly lane: string | null;
  readonly files: number;
}

export interface PsConsumer {
  readonly harnessPid: number | null;
  /** By its stat and start time; `null` when none was recorded or it is in another PID namespace. */
  readonly alive: boolean | null;
  readonly version: string | null;
}

export interface PsTestProcess {
  readonly pid: number;
  readonly lane: string | null;
  /** `vitest`, `node-test`, `pytest`; `null` when its command line names none. */
  readonly runner: string | null;
  /** The open run it serves, from its mark's `#<runId>` or its lane's one open run. */
  readonly runId: string | null;
  /** The test files its command line names; `null` for a Vitest worker, whose files are its tier's (D5). */
  readonly files: readonly string[] | null;
  /** Tied to its daemon by its mark's token alone, not by ancestry (D5). */
  readonly escaped: boolean;
  readonly cpuPct: number | null;
  readonly cpuMs: number | null;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
  readonly nice: number;
  readonly startedAt: EpochMs | null;
  readonly descendants: PsDescendants;
  readonly flags: readonly PsFlag[];
}

/** Its descendants without a mark, summed (D5). */
export interface PsDescendants {
  readonly count: number;
  readonly cpuPct: number | null;
  readonly cpuMs: number | null;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
  /** What each sum leaves out (014-24). */
  readonly skipped: PsSkipped;
  /** Each one with `--full`; `null` without it. */
  readonly list: readonly PsDescendant[] | null;
}

export interface PsDescendant {
  readonly pid: number;
  readonly comm: string;
  readonly cpuPct: number | null;
  readonly cpuMs: number | null;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
}

/** The 18 flags of D7. */
export type PsFlagName =
  | "root-gone"
  | "install-gone"
  | "older"
  | "duplicate"
  | "no-lock"
  | "hung"
  | "past-departure"
  | "past-idle"
  | "past-unused"
  | "dead-consumer"
  | "not-installed"
  | "orphan-test-process"
  | "overdue-test-process"
  | "orphan-waiter"
  | "stale-socket"
  | "stale-pool-mark"
  | "foreign-permit"
  // Spec 023 D6: a temporary checkout whose owner is gone.
  | "dead-checkout";

export interface PsFlag {
  readonly flag: PsFlagName;
  readonly reason: string;
  /**
   * The command that would end it, its paths quoted for the shell; `null` for
   * `dead-consumer`, and for a commit worktree's folder Squeal does not remove (review wave-23 N1).
   */
  readonly command: string | null;
}

export interface PsOrphan {
  readonly pid: number;
  readonly comm: string;
  readonly startedAt: EpochMs | null;
  readonly flags: readonly PsFlag[];
}

export interface PsFileFlag {
  readonly flag: "stale-socket" | "stale-pool-mark";
  /** Why it is flagged, as `PsFlag.reason`: what holds it, or that nothing does, and its mtime (D7, D8). */
  readonly reason: string;
  readonly path: AbsolutePath;
  readonly count: number;
  readonly bytes: number;
  readonly command: string;
}

/** Spec 023 D6: one temporary checkout of `squeal status --at --run` or `squeal proof`. */
export interface PsCheckout {
  /** Its git worktree. */
  readonly path: AbsolutePath;
  /** The folder that holds the tree, its marker and its run folder. */
  readonly folder: AbsolutePath;
  /** The rest is from its marker, `null` without one. */
  readonly commit: string | null;
  readonly commonDir: AbsolutePath | null;
  /** Its owner's pid: a commit worktree's daemon once it claimed it. */
  readonly pid: number | null;
  readonly createdAt: EpochMs | null;
  /**
   * Spec 023 D7.7 (row 023-38): `commit` for a commit worktree, `daemon`
   * when its daemon claimed it; absent for a temporary checkout.
   */
  readonly kind?: "commit";
  readonly daemon?: boolean;
  /** `unknown` without a marker or when the owner's PID namespace is another. */
  readonly owner: "live" | "dead" | "unknown";
  /** `dead-checkout` when its owner is gone. */
  readonly flags: readonly PsFlag[];
}

/** Files whose lock the OS frees when the holder dies, so they never get a flag (D7). */
export type PsUnflaggedKind = "lock" | "waiter-lock" | "surplus-permit" | "session-root";

export interface PsUnflaggedFiles {
  readonly kind: PsUnflaggedKind;
  readonly count: number;
}

/** A value `ps` could not read, or a rule it did not evaluate, and why (D8, D9, D10). */
export interface PsUnknown {
  /** `daemon 3704612 lastUsedAt`, `flag hung`, `host cpuPressure`, ... */
  readonly what: string;
  readonly why: string;
}
