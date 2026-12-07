import type { CheckMoment } from "./check-groups.js";
import type { EpochMs } from "./common.js";
import type { TestFileRef } from "./keys.js";
import type { NotRunReason } from "./not-run.js";
import type { PendingPhase } from "./state.js";
import type { SlotWait, SlowTierWait } from "./status.js";

/*
 * Row 011-27 (011 C15 as amended 2026-10-20): where a test file without a
 * verdict stands, the input of `nextStep` (`src/core/status/next-step.ts`).
 * Row 011-29 moved the types here, so the status payload's `outstanding`
 * groups (011 C6 as amended 2026-10-20) can carry them.
 */

/** The host's load now, as `hostLoad` reads it. */
export interface LoadNow {
  readonly oneMinute: number | null;
  readonly cpus: number;
}

/** A project's global setup the store knows of: its file, `""` when its error named none. */
export interface KnownSetup {
  readonly file: string;
}

/** A file `retry` runs once: how many of the worktree's test files are not current, what `run --all --wait` runs. */
interface Retryable {
  readonly notCurrent?: number;
}

/**
 * Whether the tier a promoted file is queued behind yields to it (spec 011
 * C4 step 5 and C15 as amended 2026-10-21, row 011-51), as its daemon last
 * found: `yields`, it cancelled the tier; else why not: `remainder`, the
 * tier's estimated remainder was `remainderMs`, 30 s or less; `overrun`, it
 * has run past its estimate by less than 30 s and yields at `yieldsAt` if
 * it still runs (row 011-107); `cut`, it holds a file a yield already cut
 * at its key; `turn`, it is the backlog's turn after four tiers of the
 * first group; `runner`, its runner runs each tier to its end (node:test,
 * pytest); `named`, it has run 30 s and runs a file that the same or an
 * earlier open wait selected (C4 step 5 as amended 2026-10-24, row 011-184).
 */
export type TierYield =
  | { readonly kind: "yields" }
  | { readonly kind: "remainder"; readonly remainderMs: number }
  | { readonly kind: "overrun"; readonly yieldsAt: EpochMs }
  | { readonly kind: "cut" | "turn" | "runner" | "named" };

/**
 * The last yield of a worktree's daemon (row 011-209, `research/issue-91.md`
 * F2): when it cut a tier (`at`), what waited for the tier (`to`: an edit's
 * work, a promoted file or a named wait's focused checks, or the lane's
 * runner part), by which rule of C4 step 5 (`remainder`, its estimated
 * remainder `remainderMs` was over 30 s; `overrun`, it had run 30 s past its
 * estimate, `remainderMs` below 0), the files it cut, and the cut run's
 * start and end: `runEndedAt` is when the daemon recorded the cut run's end,
 * `null` while it stops; `runId` is the cut run's (`RunRecord.id`). The
 * daemon keeps it until a later tier that holds a cut file ends; a restart
 * keeps none.
 */
export interface LastYield {
  readonly at: EpochMs;
  readonly runId: string;
  readonly to: "edit" | "promoted" | "runner";
  readonly rule: "remainder" | "overrun";
  readonly remainderMs: number;
  readonly lane: string;
  readonly files: readonly TestFileRef[];
  readonly runStartedAt: EpochMs;
  readonly runEndedAt: EpochMs | null;
}

/**
 * The run in flight the runner part of an unlisted revision waits for (row
 * 011-209): the open run of the file's lane, its start, its test files and,
 * once the runner named one ended, how many did.
 */
export interface WaitedRun {
  readonly lane: string;
  readonly since: EpochMs;
  readonly files: number;
  readonly ended?: number;
}

/**
 * A running file its runner reported ended while its tier still runs (row
 * 011-274, gh-111; spec 011 C4 step 5, C15), as its daemon last published
 * the tier's ended files: its run's `revision`; `asOf`, when the daemon
 * wrote that; and the tier's files not reported ended then, the first
 * `unreported` of `unreportedCount`. A file not reported may have ended
 * since: the daemon writes at most once per 2 s from file ends. Ended is
 * never a result: the tier's report, stability check and completion
 * barrier still decide what it stores.
 */
export interface FileEnd {
  readonly revision: number;
  readonly asOf: EpochMs;
  readonly unreported: readonly TestFileRef[];
  readonly unreportedCount: number;
}

/**
 * Row 011-399 (gh-233): a file of a tier in flight its daemon published as
 * overrunning (`TierOverrun`), with its last-known duration, `null` when it
 * has none.
 */
export interface OverrunFile extends TestFileRef {
  readonly usualMs: number | null;
}

/**
 * Row 011-405 (reviews 0.1.567 N1, 0.1.570 B2): what the next tiers of an
 * overrunning tier's lane wait for, from the tiers in flight now. `either`:
 * the lane holds a tier beside another and that other; no third instance
 * opens, so they wait for one of the two to end. `it`: the tier ran beside
 * one that has ended; no tier starts beside it, so they wait for it to end.
 */
export type LaneWaits = "either" | "it";

/**
 * Row 011-399 (gh-233): a tier in flight whose every unfinished file has run
 * 10 times its last-known duration and at least 60 s (`overrunAt`), as its
 * daemon published it in the `yields` row: its start and since when, both
 * moved by calendar steps, the run's deadline (`runner.timeoutMs` from that
 * start; `null` with none), and its files that had not ended then. Its lane's next tier starts beside it; it runs on.
 * Row 011-405: a tier that itself runs beside another is published too,
 * with what its lane's next tiers wait for (`laneWaits`).
 */
export interface TierOverrun {
  /**
   * The tier's start on the daemon's calendar now: its stored start moved by
   * the calendar steps since (review 0.1.567 B2). The threshold, the age and
   * the deadline all count from it; the run row keeps the stored start.
   */
  readonly startedAt: EpochMs;
  readonly at: EpochMs;
  readonly deadline: EpochMs | null;
  readonly files: readonly OverrunFile[];
  /** Row 011-405: what its lane's next tiers wait for; absent when the next tier starts beside it. */
  readonly laneWaits?: LaneWaits;
}

/**
 * Row 011-399 (gh-233): a running file whose tier overruns, as status words
 * it: its path, how long it has run as of the read, its last-known duration (`null`
 * with none), since when its tier overruns, and its run's deadline. It may
 * be hung; nothing about its result changes.
 */
export interface FileOverrun {
  /** The file's path from the worktree root, for the command that shows its run. */
  readonly path: string;
  readonly ranMs: number;
  readonly usualMs: number | null;
  readonly since: EpochMs;
  readonly deadline: EpochMs | null;
  /** Row 011-405: what its lane's next tiers wait for, as its tier's `TierOverrun`; absent otherwise. */
  readonly laneWaits?: LaneWaits;
}

/**
 * Where a selected file's batch stands (spec 011 C15 as amended
 * 2026-10-29, row 011-268): a named wait's queued files run as one batch,
 * the batches in request order. `position` counts from 1 among the `of`
 * batches its daemon published; `files` are the batch's files still queued
 * or running; `estimatedEnd` is when its tier is estimated to end, `null`
 * before one started.
 */
export interface BatchPlace {
  readonly position: number;
  readonly of: number;
  readonly files: number;
  readonly estimatedEnd: EpochMs | null;
}

/**
 * What the per-user pool read at a look (spec 011 C10 Capacity as amended
 * 2026-11-07, row 011-309): the cores its CPU gate counted in use, the
 * host's busy cores or the daemons' marks when more, `null` where it reads
 * no CPU; the host's CPUs; `capacity.hostSlots`; and the test slots, the
 * pool's permits, other daemons hold.
 */
export interface PoolGate {
  readonly busyCores: number | null;
  readonly cpus: number;
  readonly hostSlots: number;
  readonly grants: number;
}

/**
 * A lane's wait for the pool (C15 "A batch on a busy host", row 011-309):
 * since when the pool refused its tiers, and its gate at the last refusal.
 */
export interface PoolWait extends PoolGate {
  readonly since: EpochMs;
}

/**
 * Where a test file without a verdict stands, one state a file (the order
 * rule: another worktree's claim is tested before stale and unknown). The
 * pending kinds are `PendingReason`'s, each count of files additive.
 */
export type Standing =
  | { readonly kind: "no-daemon"; readonly since: EpochMs | null; readonly revision: number }
  | {
      readonly kind: "unlisted";
      readonly revision: number;
      readonly callBoundMs: number;
      /** A selected file is promoted and the run the runner part waits for yields (row 011-51). */
      readonly yields?: TierYield;
      /** The run the runner part waits for (row 011-209); absent with none open in the file's lane. */
      readonly run?: WaitedRun;
      /** Row 011-311: the runners that list the revision (`StatusHeader.listingRunners`). */
      readonly runners?: readonly string[];
    }
  | ({
      readonly kind: "stale";
      readonly verdict: "pass" | "fail" | "skip" | null;
      readonly lookupOnly: boolean;
    } & Retryable)
  | ({ readonly kind: "never-run"; readonly lookupOnly: boolean } & Retryable)
  /** Timed out in a tier of its own (C4); `load` while it is at or above the CPU count. */
  | ({
      readonly kind: "timed-out";
      readonly reason: string;
      readonly load: LoadNow | null;
    } & Retryable)
  /** Ran and recorded nothing, or no result for a reason kept as words only. */
  | ({ readonly kind: "no-result"; readonly reason: string } & Retryable)
  | { readonly kind: "setup-failed" }
  /** No key, or a runner call failed: the runner's message, and its reason value when not run (row 026-74). */
  | { readonly kind: "runner"; readonly reason: string; readonly notRun?: NotRunReason }
  | { readonly kind: "no-install"; readonly command: string | null }
  | {
      readonly kind: "running";
      readonly lane: string;
      readonly since: EpochMs | null;
      /** The test files of its open run; one, or absent, is a run of its own. */
      readonly files?: number;
      /** A slow file's project's global setup, when the store knows it has one (gh-46). */
      readonly setup?: KnownSetup;
      /**
       * Whether its tier yields to a promoted file, as its daemon published it
       * for the queued line (row 011-209, `research/issue-91.md` F1); absent
       * when nothing waits for the tier, or from an older daemon.
       */
      readonly yields?: TierYield;
      /** How many test files of its run the runner named ended (row 011-209, F4); absent before one did. */
      readonly ended?: number;
      /** Its daemon's last yield in its lane, when its run is not the cut one (row 011-209, F2). */
      readonly lastYield?: LastYield;
      /** A selected file's batch (row 011-268); absent outside one, or from an older daemon. */
      readonly batch?: BatchPlace;
      /**
       * When its daemon started, while the run is the first tier that daemon
       * started in its lane: no yield before then is kept (row 011-209, rule C).
       */
      readonly yieldsSince?: EpochMs;
      /** Row 011-399 (gh-233): its tier overruns and it has not ended; absent otherwise, or from an older daemon. */
      readonly overrun?: FileOverrun;
      /**
       * Row 026-94: the run came back from the remote and the pool refused it;
       * since when and what the pool read, absent otherwise or from an older
       * daemon.
       */
      readonly pool?: PoolWait;
    }
  | {
      readonly kind: "queued";
      readonly lane: string;
      readonly behind: EpochMs | null;
      /** The test files of the tier it is queued behind. */
      readonly files?: number;
      readonly promoted?: boolean;
      /** Promoted: whether that tier yields to it (row 011-51); absent from an older daemon. */
      readonly yields?: TierYield;
      /**
       * Not promoted, with no tier running in its lane: when its lane's wait
       * for quiet after a backlog tier's cancel ends (C4 step 5 as amended
       * 2026-10-21, row 011-82); absent with no wait, or from an older daemon.
       */
      readonly quietUntil?: EpochMs;
      /**
       * `quietUntil` is the end of the lane's wait for quiet before its
       * catch-up of an edit (C4 step 5 as amended 2026-10-23, row 011-153).
       */
      readonly quietCatchUp?: true;
      /**
       * Not promoted, with no tier running in its lane: the pool refused
       * the lane's tier and its daemon asks again (row 011-309); absent
       * with no such wait, or from an older daemon.
       */
      readonly pool?: PoolWait;
      /** Its daemon's last yield in its lane (row 011-209, F2 and F3). */
      readonly lastYield?: LastYield;
      /** A promoted file's batch (row 011-268); absent from an older daemon. */
      readonly batch?: BatchPlace;
      /**
       * Not promoted: its run is a `squeal retry` request's that this
       * worktree's daemon queued, forced at the file's normal priority (C5),
       * which named-wait order does not change (row 011-283).
       */
      readonly retried?: true;
    }
  | { readonly kind: "claim"; readonly worktree: string; readonly until: EpochMs | null }
  /**
   * A named wait asked its one run (row 011-207, 011 C15) and the daemon has
   * not queued it yet; once queued, it reads `queued` as any promoted file.
   */
  | { readonly kind: "asked" }
  /** Queued while the worktree is on hold (C9, row 011-73): the first hold `holds` names. */
  | { readonly kind: "on-hold"; readonly hold: StatusHold }
  /**
   * Spec 026 D21.4, D29.2 (row 026-70): queued while the worktree's stack is
   * bound to no pool, waiting for a lease or under `whenFull: "not-run"`, so
   * nothing runs it until a lease is claimed or the next code edit or
   * `squeal run`; `reason` says which (`unboundNotRun`).
   */
  | { readonly kind: "remote-unbound"; readonly reason: string }
  | {
      readonly kind: "slow";
      readonly pausesOnly?: true;
      /** While its daemon waits for the slow slot: who holds it (row 011-58, gh-58). */
      readonly slot?: SlowSlotHolders;
      /**
       * A configured group's file (spec 019 D1, row 019-25): the group and
       * its moment, which say what runs it, in place of the slow tier's.
       * Absent for the default `slow` group's files.
       */
      readonly group?: { readonly name: string; readonly at: CheckMoment };
    }
  | { readonly kind: "checkpoint" };

/**
 * A hold on the worktree's validation (spec 011 C9 as amended 2026-10-21,
 * row 011-73), as status gives it in `holds` (C6): an unresolved merge, with
 * the first 50 paths git lists unmerged and how many it lists; or one
 * `squeal hold -- <command>`, with the command's pid (the wrapper's when the
 * command's is not recorded) and the latest end. `gone`: every process its
 * holder recorded is gone; `expired`: `until` passed. The daemon ends such a
 * hold at its next heartbeat.
 */
export type StatusHold =
  | {
      readonly cause: "merge";
      readonly since: EpochMs;
      readonly revision: number;
      readonly paths: readonly string[];
      readonly pathCount: number;
    }
  | {
      readonly cause: "command";
      readonly since: EpochMs;
      readonly command: string;
      readonly pid: number | null;
      readonly until: EpochMs;
      readonly gone?: true;
      readonly expired?: true;
      /**
       * Spec 030 D6.2: where the command runs, as its start recorded it
       * (`CommandHoldEntry.placement`); absent when not recorded.
       */
      readonly placement?: "local" | "remote";
      /** Spec 030 D6.2: the remote machine's id, with `placement: "remote"`. */
      readonly remoteMachineId?: string;
    };

/**
 * A hold that ended, as a delivery names it (row 011-73): the merge, or one
 * command hold by its command and, when recorded, its pid (two holds may run
 * the same command).
 */
export type HoldEnded =
  | { readonly cause: "merge" }
  | { readonly cause: "command"; readonly command: string; readonly pid?: number | null };

/**
 * One change of the holds a consumer was last told (row 011-73; spec 011 C8
 * as amended 2026-10-21: told as liveness is, once per change, in one line):
 * `on-hold`, `hold` started; `ended`, a hold ended while `holds` still hold,
 * or before another ends (none); `resumed`, the last hold ended, no hold
 * holds now, and `queued` test files wait to start, `running` already run.
 */
export type HoldChange =
  | { readonly kind: "on-hold"; readonly hold: StatusHold }
  | { readonly kind: "ended"; readonly ended: HoldEnded; readonly holds: readonly StatusHold[] }
  | {
      readonly kind: "resumed";
      readonly ended: HoldEnded;
      readonly queued: number;
      readonly running: number;
    };

/**
 * What holds a retry's run that is queued and has not started (row 011-272,
 * gh-114; 011 C5, 004 D2 and D8), as the live daemon's recorded state names
 * it: `running`, a run of the file is open since `since`; `tier`, a fast
 * file's lane runs a tier since `since`; `fast`, fast work goes first for a
 * slow file, with its earliest open run's start when one is open; `slow`,
 * the slow tier runs other files since `since`; `slot`, `pool`, `load` or
 * `idle`, the slow tier's published wait (`pool` since row 011-291);
 * `unknown`, no recorded state names one. Row 019-27 (spec 019 D3, D6):
 * `group`, a file a configured group owns, held by that group's lane.
 */
export type RetryWait =
  | { readonly kind: "running"; readonly since: EpochMs }
  | { readonly kind: "tier" | "slow"; readonly since: EpochMs }
  | { readonly kind: "fast"; readonly since: EpochMs | null }
  | { readonly kind: "pool" | "load" | "idle" | "unknown" }
  /** Row 023-83: `slot`, why when the daemon recorded it. */
  | { readonly kind: "slot"; readonly slot?: SlotWait }
  | {
      readonly kind: "group";
      /** The group that owns the file, its moment and the groups it follows (D1). */
      readonly group: string;
      readonly at: CheckMoment;
      readonly after: readonly string[];
      /**
       * What its lane published: a run of other files since `since`, or a
       * wait (`fast` is a wait for the groups of `after`); `null` with none.
       */
      readonly lane:
        | { readonly kind: "running"; readonly since: EpochMs }
        | { readonly kind: "waiting"; readonly for: SlowTierWait; readonly slot?: SlotWait }
        | null;
    };

/**
 * What holds a group of `status`'s `Outstanding:` block (row 011-29): a
 * file's `Standing`; the daemon still listing the worktree's test files
 * (C15's discovery); or a retry asked at the file's key and not ended (C5),
 * `elsewhere` while another worktree's daemon queued its run, `waits` while
 * this worktree's daemon queued it and its run has not started (row 011-272).
 */
export type OutstandingStanding =
  | Standing
  | { readonly kind: "listing" }
  | {
      readonly kind: "retry";
      readonly reason: "load" | "environment";
      readonly noResult: boolean;
      readonly runningSince: EpochMs | null;
      readonly elsewhere: boolean;
      readonly waits?: RetryWait;
    };

/**
 * One group of test files that are not current and read alike, with what
 * holds them (spec 011 C6 as amended 2026-10-20, row 011-29), as `status`
 * prints it under `Outstanding:`. `files` are every one of them, path order;
 * none for the worktree's own state: no daemon, the files not listed, the
 * revision's runner part, a checkpoint in progress.
 */
export interface OutstandingGroup {
  readonly standing: OutstandingStanding;
  readonly files: readonly TestFileRef[];
}

/**
 * The first test files of one phase, path order, and how many the list
 * leaves out (row 011-58, gh-61; 011 C6): `files` and `omitted` add up to
 * the phase's count in `testFilesByPhase`.
 */
export interface PhaseFiles {
  readonly files: readonly TestFileRef[];
  readonly omitted: number;
}

/**
 * The pending test files by phase, as `testFilesByPhase` counts them (row
 * 011-58); `onRequest` the queued ones that wait for a request (row 011-426),
 * absent with none and from payloads before the field.
 */
export type PendingTestFiles = Readonly<Record<PendingPhase, PhaseFiles>> & {
  readonly onRequest?: PhaseFiles;
};

/**
 * The holders of the slow slot's permits this worktree's daemon may take
 * (row 011-58, gh-58; 004 D2, which lets several daemons hold permits at
 * once), while its slow tier waits for them, as the permits' lock files
 * record them.
 */
export interface SlowSlotHolders {
  /** This repository's `slow.maxParallel`: the permits its daemon may take. */
  readonly permits: number;
  /** The held ones by holder, the longest held first; none when every one is free now. */
  readonly holders: readonly SlotHolder[];
}

/**
 * The permits one holder record names: `live` while its pid runs, `stale`
 * when it does not, so whatever holds the lock wrote no record; or the
 * permits that record none (`missing`) or none that reads (`unreadable`).
 */
export type SlotHolder =
  | {
      readonly kind: "live" | "stale";
      readonly permits: number;
      readonly pid: number;
      readonly worktreeId: string;
      /** Its root, when this repository's store records the worktree; `null` otherwise. */
      readonly root: string | null;
      /** The record names this worktree. */
      readonly self?: true;
      /** When it took the first of them, and how long before the read that was. */
      readonly since: EpochMs;
      readonly heldMs: number;
      /** Its slow files running, as its daemon published them; absent when the store does not say. */
      readonly running?: readonly string[];
      /** Its slow files pending, the running ones included; absent when the store does not say. */
      readonly pending?: number;
    }
  | { readonly kind: "missing" | "unreadable"; readonly permits: number };
