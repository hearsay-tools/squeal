import type { AbsolutePath, EpochMs, WorktreeId } from "../types/common.js";
import type { DaemonRecord, HarnessProcess } from "../types/store-records.js";
import type {
  DaemonPhase,
  PsCheckpoint,
  PsFileFlag,
  PsFlag,
  PsHost,
  PsOrphan,
  PsPool,
  PsSkipped,
  PsSnapshot,
  PsTier,
  PsUnflaggedFiles,
  PsUnknown,
} from "./shape.js";
import type { HostReading, LockEntry, ProcessRow, ProcessTable, PsSource } from "./source.js";
import type { PsStoreProcess } from "./store-processes.js";

/*
 * Spec 014 D11: the model the `squeal ps` stages pass, and each stage's
 * signature, so that the rows of waves 1 and 2 build on disjoint files.
 * It builds on the D8 shape (`shape.ts`), which never imports from here.
 */

/** Where `ps` looks. The command fills it from its environment; tests point it at temp directories. */
export interface PsPlaces {
  readonly uid: number;
  /** The plugin caches and `installed_plugins.json` lie under it (D2, D7). */
  readonly home: AbsolutePath;
  /** The user-level config file (011 C10), `userConfigPath(env)`, which follows `XDG_CONFIG_HOME`. */
  readonly userConfig: AbsolutePath;
  /** `$XDG_RUNTIME_DIR`; `null` when unset. Sockets and the pool lie in it. */
  readonly runtimeDir: AbsolutePath | null;
  /** `/tmp`: `squeal-<uid>` (sockets, pool, session roots) lies in it (D7). */
  readonly tempDir: AbsolutePath;
  /** The current repository's common dir; `null` outside one (D1). */
  readonly commonDir: AbsolutePath | null;
  /** Spec 023 D6: `<cache>/squeal/checkouts`; by default under `XDG_CACHE_HOME` or `home`. */
  readonly checkoutsRoot?: AbsolutePath;
  /**
   * Spec 026 D12.2 (row 026-20): `remote-machines.json`, which names the
   * provider, machine and state of a remote runner host. Absent: not read.
   */
  readonly remoteMachines?: AbsolutePath;
}

/** D2: one daemon process, found by its command line. */
export interface FoundDaemon {
  /** Its row at the first sample: the pid and start ticks are its identity. */
  readonly row: ProcessRow;
  /** The Squeal script in its arguments, inside the bundle `install-gone` checks. */
  readonly script: AbsolutePath;
  /** The root its arguments name; `null` when relative, since it moved its working directory. */
  readonly root: AbsolutePath | null;
  /**
   * How long it waits for its lock (C9): the `<ms>` of `--await-lock <ms>`
   * in its arguments, else `VACANT_LOCK_WAIT_MS`. `no-lock` flags it 10 s
   * past (D7).
   */
  readonly lockWaitMs: number;
  /** From the script path; `null` for a checkout's `dist`, where the store row's stands in. */
  readonly version: string | null;
  readonly harness: string | null;
  /** The plugins directory of the plugin cache its script lies in, `.../.claude/plugins` or `.../.codex/plugins`; else `null`. */
  readonly plugins: AbsolutePath | null;
  /** The marketplace of that cache, `<plugins>/cache/<marketplace>`; else `null`. */
  readonly marketplace: string | null;
  /** From the lock file it holds open, or else the hash of its root (`worktreeIdFor`). */
  readonly worktreeId: WorktreeId | null;
  /** `<common-dir>/squeal/locks/<id>.sqlite`. */
  readonly lockPath: AbsolutePath | null;
  readonly commonDir: AbsolutePath | null;
  readonly storePath: AbsolutePath | null;
  /**
   * Whether `/proc/locks` shows it holding its lock: `true` when either
   * reading of the window shows it, `false` only when two readable readings
   * both miss it (`lessons.md` P9); else `null`, as without locks (D10).
   */
  readonly holdsLock: boolean | null;
}

/** D2 step 4: a `squeal-<id>.sock` file. */
export interface SocketFile {
  readonly path: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly mtimeMs: EpochMs;
  /** The live daemon of its id that holds its lock; `null` when none does. */
  readonly daemonPid: number | null;
  /** Whether `ss -xle` shows a listener at it; `null` without `ss`. */
  readonly listening: boolean | null;
}

export interface Discovery {
  readonly daemons: readonly FoundDaemon[];
  /** Spec 021 D22.2 (row 021-36): the store processes, found by the same reads; absent: none read. */
  readonly storeProcesses?: readonly PsStoreProcess[];
  readonly sockets: readonly SocketFile[];
  readonly unknown: readonly PsUnknown[];
}

/** D3: what a daemon's store says of it, read once through a read-only connection. */
export interface DaemonWork {
  /** Its row's daemon record; `null` when the row names none (`stopping` with the lock held, D2). */
  readonly record: DaemonRecord | null;
  readonly recordedStartedAt: EpochMs | null;
  /** Its `daemonToken` meta row (`WORKTREE_META_ROWS`): what its test processes' marks start with (D5). */
  readonly token: string | null;
  readonly pending: number | null;
  readonly running: number | null;
  readonly tiers: readonly PsTier[];
  readonly checkpoints: readonly PsCheckpoint[];
  readonly consumers: readonly ConsumerState[];
  readonly departedAt: EpochMs | null;
  /** Its `slowTier` meta row: slow work waits; `null` when it cannot be read. */
  readonly slowWaiting: boolean | null;
  /** D9; `null` for a release that does not record it. */
  readonly lastUse: { readonly usedAt: EpochMs; readonly activeAt: EpochMs } | null;
  /** From its own `squeal.config.json`, through the loader that never throws (011 C10). */
  readonly settings: DaemonSettings;
}

export interface DaemonSettings {
  readonly idleExitMinutes: number;
  readonly unusedExitMinutes: number;
  readonly timeoutMs: number;
}

export interface ConsumerState {
  readonly sessionId: string;
  readonly agentId: string;
  /** Its `harnessProcess` meta row; `null` when none was recorded. */
  readonly harness: HarnessProcess | null;
  /** By the process table and the PID namespace; `null` when unknown. */
  readonly alive: boolean | null;
  /** Its `consumerVersion` meta row. */
  readonly version: string | null;
}

/** D4: one read of the window's two. */
export interface Sample {
  /** A monotonic clock's ms (`performance.now()`): the window is the difference. */
  readonly atMs: number;
  readonly table: ProcessTable;
  /** The host files read with the table (D6); `null` where none were (`capacity/cores.ts`). */
  readonly host: HostReading | null;
}

/** A sample of the snapshot's window, which always reads the host. */
export interface WindowSample extends Sample {
  readonly host: HostReading;
}

export interface ProcessCost {
  /**
   * Over the window, with the CPU of each of its children that ended in the
   * window or was born in it and is no row of its own (D4); `null` when the
   * process was in the first sample only.
   */
  readonly cpuPct: number | null;
  /** Cumulative, at its last sample. */
  readonly cpuMs: number;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
  /**
   * When it ended in the window: the process whose `cpuPct` counts its CPU
   * in the window, the nearest ancestor that lived through it; `null` while
   * it lives, or when the two samples do not show that one `ps` measures
   * waited for it.
   */
  readonly reapedBy: number | null;
  /**
   * The two samples do not show which process waited for it, or for a
   * process below it that is no row, so its CPU in the window may be in
   * no row: it ended after its parent did, or under a parent whose
   * children's times grew too little (`reviews/wave-4.md` B3).
   */
  readonly reaperUnknown: boolean;
  /** Not in the second sample, or a zombie in it: it ended in the window and holds no memory (014-24). */
  readonly left: boolean;
  /** Its children's times are unread (D10): its `cpuPct` leaves out each child that ended in the window. */
  readonly childCpuUnread: boolean;
}

/** `sumCosts`: each value over the processes that have one (D4), and what each sum leaves out. */
export interface CostSum {
  readonly cpuPct: number | null;
  readonly cpuMs: number;
  readonly privateBytes: number | null;
  readonly swapBytes: number | null;
  readonly skipped: PsSkipped;
}

/** D5: what ties processes to a daemon. */
export interface ProcessOwner {
  readonly pid: number;
  /** `null` when unread: then only ancestry ties a process to it. */
  readonly token: string | null;
  readonly tiers: readonly PsTier[];
}

export interface TestProcessModel {
  readonly pid: number;
  readonly daemonPid: number;
  readonly escaped: boolean;
  readonly lane: string | null;
  readonly runId: string | null;
  readonly runner: string | null;
  readonly files: readonly string[] | null;
  /** Its descendants without a mark (D5). */
  readonly descendants: readonly number[];
}

/**
 * Spec 021 D17 (row 021-14): a runner host the daemon started, a local one
 * (`squeal runner-host`) or the user's `ssh` running one on a remote.
 */
export interface RunnerHostModel {
  readonly pid: number;
  readonly daemonPid: number;
  readonly runner: string | null;
  /** The SSH destination of a remote host; `null` for a local one. */
  readonly target: string | null;
}

export interface Attribution {
  readonly processes: readonly TestProcessModel[];
  /** The daemons' runner hosts (spec 021 D17); absent: none read. */
  readonly hosts?: readonly RunnerHostModel[];
  /** Processes with a mark no live daemon's token owns: `orphan-test-process` on two samples (D7). */
  readonly unowned: readonly { readonly pid: number; readonly mark: string }[];
}

/** D6: the pool's permits by holder. */
export interface PoolReading {
  readonly pool: PsPool;
  /** Permits by daemon pid. */
  readonly permits: ReadonlyMap<number, number>;
  /** Holders that are no daemon (`foreign-permit`), with the permit file. */
  readonly foreign: readonly { readonly pid: number; readonly path: AbsolutePath }[];
}

/** What one end of the window read; D7 confirms `hung` and `orphan-test-process` on both. */
export interface PsReading {
  readonly sample: Sample;
  readonly work: ReadonlyMap<number, DaemonWork>;
  readonly attribution: Attribution;
}

/**
 * D2 step 3: which of the window's two `/proc/locks` readings were read
 * (`reviews/wave-5.md` B1). A lock is absent only on `both`; on `one`, a
 * lock the read one misses is unknown; `none` is a source without locks (D10).
 */
export type LocksRead = "both" | "one" | "none";

/**
 * Spec 030 D6.1 (row 030-05): one active `squeal exec` or `squeal hold`, from
 * its worktree store's `commandHold` entry, its live exec mark, or both.
 * Placement is the entry's recorded one (the mark's, `local`, for a command
 * with no store entry), never inferred from a missing mark.
 */
export interface HeldCommandModel {
  readonly root: AbsolutePath | null;
  readonly worktreeId: WorktreeId | null;
  /** The repository whose store recorded it; `null` for a mark alone. */
  readonly commonDir: AbsolutePath | null;
  readonly command: string;
  readonly placement: "local" | "remote" | null;
  readonly remoteMachineId: string | null;
  readonly wrapperPid: number | null;
  readonly childPid: number | null;
  /** The entry's latest end; `null` for a mark alone, which records none. */
  readonly until: EpochMs | null;
  /** The `pool.<i>.lock` its wrapper or command holds, else its mark's; `null` when none. */
  readonly permitIndex: number | null;
  /**
   * Its wrapper, command and their descendants in the first sample: never
   * a leftover (D6.1). The window measures them unless it runs remote.
   */
  readonly pids: readonly number[];
}

export interface PsModel {
  readonly now: EpochMs;
  readonly places: PsPlaces;
  readonly source: PsSource;
  readonly locksRead: LocksRead;
  readonly discovery: Discovery;
  readonly first: PsReading;
  readonly second: PsReading;
  readonly pool: PoolReading;
  /** Spec 030 D6.1 (row 030-05): the active held commands; absent: none read. */
  readonly heldCommands?: readonly HeldCommandModel[];
}

/** D7: the flags and information states, by what they are on. */
export interface FlagFindings {
  readonly daemons: ReadonlyMap<number, readonly PsFlag[]>;
  /** An information state that replaces a daemon's phase as its state word. */
  readonly states: ReadonlyMap<number, string>;
  /** While a daemon drains (D7 `draining`): the time until `daemon.idleExitMinutes` after its departure. */
  readonly drainLeftMs: ReadonlyMap<number, number>;
  readonly processes: ReadonlyMap<number, readonly PsFlag[]>;
  readonly orphans: readonly PsOrphan[];
  readonly files: readonly PsFileFlag[];
  /** The files that never get a flag, counted by kind; the snapshot keeps them with `--full` only (D7). */
  readonly unflagged: readonly PsUnflaggedFiles[];
  readonly unknown: readonly PsUnknown[];
}

// The stages (D11). Each module exports one function of its type.

/** `discover.ts` (014-06): `locks` is the window's first `/proc/locks` reading, read when not given. */
export type Discover = (
  source: PsSource,
  table: ProcessTable,
  places: PsPlaces,
  locks?: readonly LockEntry[] | null,
) => Discovery;
/** `work.ts` (014-06): one read-only `node:sqlite` connection per store, never `openStore`. */
export type ReadWork = (
  source: PsSource,
  table: ProcessTable,
  daemons: readonly FoundDaemon[],
) => { readonly work: ReadonlyMap<number, DaemonWork>; readonly unknown: readonly PsUnknown[] };
/** D2's phase table (014-06). */
export type PhaseOf = (daemon: FoundDaemon, work: DaemonWork | null, now: EpochMs) => DaemonPhase;
/**
 * `measure.ts` (014-07): with `since`, the processes born after it too (D4).
 * `Measure`'s second sample holds every process below its `pids` in the
 * first, and those born since it.
 */
export type TakeSample = (
  source: PsSource,
  pids?: readonly number[],
  since?: ProcessTable,
) => WindowSample;
export type Measure = (
  source: PsSource,
  first: Sample,
  second: Sample,
  pids: readonly number[],
) => ReadonlyMap<number, ProcessCost>;
/** `processes.ts` (014-07). */
export type Attribute = (
  source: PsSource,
  table: ProcessTable,
  owners: readonly ProcessOwner[],
) => Attribution;
/** `host.ts` (014-07). */
export type HostTotals = (first: HostReading, second: HostReading) => PsHost;
/**
 * `readings`: the window's `/proc/locks` readings in order; `cpus`, the
 * host's CPU count (D6). Each is read once when not given.
 */
export type ReadPool = (
  source: PsSource,
  places: PsPlaces,
  daemons: ReadonlySet<number>,
  readings?: readonly (readonly LockEntry[] | null)[],
  cpus?: number,
) => PoolReading;
/** `flags.ts` (014-10). */
export type Flag = (model: PsModel) => FlagFindings;
/** `render.ts` (014-11): the D8 text from the shape alone. */
export type Render = (snapshot: PsSnapshot, options: { readonly full: boolean }) => string;
