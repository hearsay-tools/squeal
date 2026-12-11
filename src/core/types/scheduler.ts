import type { CommitSha, EpochMs, ProjectName, RelativePath, RevisionNumber } from "./common.js";
import type { SyncAnswer, SyncRead } from "./daemon.js";
import type { CheckKey, TestFileRef } from "./keys.js";
import type { NotRunReason } from "./not-run.js";
import { type CancelCause, type ObservedInputs, SLOW_LANE_PREFIX } from "./runner.js";
import type { CheckpointKind, CheckpointLane, CheckpointRecord } from "./store-records.js";
import type { CandidateBatch } from "./watcher.js";

/**
 * Row 026-32 (#283): the steps of a revision's runner part, in order
 * (`fetchRunnerPart`): `invalidating` the changed paths (a recreate and its
 * install included), reading the `environment`, `listing` the test files,
 * asking which are `affected`, resolving their `closures`, and the
 * `edit-cut` that classifies an edit's reach.
 */
export type RefinementStage =
  | "invalidating"
  | "environment"
  | "listing"
  | "affected"
  | "closures"
  | "edit-cut";

/** Row 026-32: the step a runner part runs; `done` of `total` test files while it counts them. */
export interface RefinementProgress {
  readonly revision: RevisionNumber;
  readonly stage: RefinementStage;
  readonly done?: number;
  readonly total?: number;
}

/** Spec 019 D2: the default group of every covered test file not marked slow. Its lanes are the runners'. */
export const TESTS_GROUP = "tests";
/** Spec 019 D2: the default group of every file marked slow (004 D1). Its lanes are `slow:<runner lane>`. */
export const SLOW_GROUP = "slow";

/** The lane of a file of a configured group is this, the group's name, `:` and its runner's lane. */
export const GROUP_LANE_PREFIX = "group:";

/**
 * Spec 019 D3, wave 2's lane contract: the lane of a file of `group` whose
 * runner names `runnerLane`. The default `tests` group keeps the runner's
 * lane and the default `slow` group `slow:<runner lane>`, as before groups,
 * so `ps` marks and an older daemon read the same; a configured group's is
 * `group:<name>:<runner lane>`.
 */
export function groupLane(group: string, runnerLane: string): string {
  if (group === TESTS_GROUP) return runnerLane;
  if (group === SLOW_GROUP) return SLOW_LANE_PREFIX + runnerLane;
  return `${GROUP_LANE_PREFIX}${group}:${runnerLane}`;
}

/** A lane of a group other than `tests`: the default `slow` group's or a configured group's. */
export function isGroupLane(lane: string): boolean {
  return lane.startsWith(SLOW_LANE_PREFIX) || lane.startsWith(GROUP_LANE_PREFIX);
}

/** The group whose lane `lane` is (`groupLane`): a group name has no `:` (019-07). */
export function laneGroup(lane: string): string {
  if (lane.startsWith(SLOW_LANE_PREFIX)) return SLOW_GROUP;
  if (!lane.startsWith(GROUP_LANE_PREFIX)) return TESTS_GROUP;
  const rest = lane.slice(GROUP_LANE_PREFIX.length);
  const end = rest.indexOf(":");
  return end === -1 ? rest : rest.slice(0, end);
}

/** A test file and a revision whose move of its key has no result yet (`answerMoves`). */
export interface RekeyedTestFile {
  readonly testFile: TestFileRef;
  readonly revision: RevisionNumber;
  /**
   * The move had its result, or became `unknown`, since the wait started
   * (task 001-196): the file's news is the window's, but it owes no work.
   * Absent while the move has no result.
   */
  readonly resolved?: true;
}

/** Spec 001 D7: status for agents is read from the store; the daemon reads only the revision. */
export interface SchedulerStatus {
  /** The worktree's current revision; `0` before its first revision. */
  readonly revision: RevisionNumber;
}

/**
 * One factual daemon note, persisted for status.
 *
 * Spec 001 D7: status shows "the latest persisted daemon notes (runner
 * failures, dropped watcher events, tier pump stopped), kept bounded per
 * worktree in `meta`". Stored by `core/notes.ts` as a JSON
 * array, newest last, at most `MAX_PERSISTED_NOTES` entries.
 */
export interface DaemonNote {
  readonly at: EpochMs;
  /** The worktree's revision when the note was written; `null` before the scheduler started. */
  readonly revision: RevisionNumber | null;
  readonly text: string;
  /**
   * A stop's processes, written beside `text` by the daemon so status folds
   * notes by command without parsing the text (task 001-255). Absent on any
   * other note and on one an older daemon wrote, which stays unfolded.
   */
  readonly stopped?: StoppedProcesses;
  /**
   * The incarnation (`daemonIncarnation`) of the daemon whose shutdown wrote
   * this note, its first, so a reader tells that it left from any other note
   * (review wave-13af B1). Absent on any other note and on one a daemon
   * before task 001-272 wrote.
   */
  readonly exitOf?: string;
  /**
   * What the note is about, `<owner>:<subject>`, such as
   * `pytest-environment:<project>`: status lists only the latest stored
   * note of a topic, while the store keeps up to 3 (task 007-39, agreed
   * with 001). Absent on every note that replaces nothing.
   */
  readonly topic?: string;
  /**
   * Row 026-74 (decision 9): why a runner call that wrote this note did not
   * happen (such as a failed `testFiles` listing), as a value. Row 026-79:
   * `null` on a failed runner note with no not-run reason; absent on other
   * notes and in notes written before row 026-79.
   */
  readonly notRun?: NotRunReason | null;
}

/** The processes one stop stopped (`describe` in `src/core/daemon/terminate.ts`). */
export interface StoppedProcesses {
  /** What the stop was for, such as `a test left running after its tier`. */
  readonly what: string;
  /** Each process's command line, as the note's text names it. */
  readonly commands: readonly string[];
}

/** Notes kept per worktree; older ones are dropped. */
export const MAX_PERSISTED_NOTES = 20;

/** A recorded head move (`scheduler/head-move-record.ts`): `HEAD` and the dirty flag, seen at `revision`. */
export interface HeadMove {
  readonly head: CommitSha;
  readonly dirty: boolean;
  readonly revision: RevisionNumber;
}

/** The open checkpoint of a worktree, as `scheduler/checkpoint-progress.ts` stores it. */
export interface CheckpointProgress {
  /** The checkpoint whose id its results carry. */
  readonly id: string;
  /** `run-all` when a `run --all` request is among the records that end with it. */
  readonly kind: CheckpointKind;
  /** Revision it was requested at. */
  readonly revision: RevisionNumber;
  readonly startedAt: EpochMs;
  /** Test files with a result, of `total` requested. */
  readonly done: number;
  readonly total: number;
  /** Set when the daemon stopped first: what the next daemon resumes (task 001-219). */
  readonly owed?: OwedCheckpoint;
}

/** An explicit checkpoint a stopped daemon left for the next one (task 001-219). */
export interface OwedCheckpoint {
  /** The `run --all` records that end once it ends. */
  readonly ids: readonly string[];
  /** Test files still without a result. */
  readonly remaining: readonly TestFileRef[];
  /** Of `remaining`, those only a run of its own counts for (`run --all --force`). */
  readonly strict: readonly TestFileRef[];
}

/**
 * The checkpoint a `run --all` request recorded, and `owner`: the id of the
 * checkpoint whose tiers do its work. Its own id when it started or completed
 * at once, a warm-up's always (it never joins, task 001-312); the open
 * checkpoint's when it joined that one (`Checkpoints.join`, task 001-217).
 * The store's row holds no owner (review wave-3, B4).
 */
export interface FullSuiteCheckpoint extends CheckpointRecord {
  readonly owner: string;
  /**
   * Row 011-325: the id the request's covered files are recorded under
   * (`readCoveredFiles`); absent from a scheduler before it. The store's
   * checkpoint row holds none.
   */
  readonly coveredId?: string;
}

/** A `squeal run --all` request. Spec 001 D5. */
export interface FullSuiteRequest {
  /** Run every test file, even those with a result under their current key. */
  readonly force?: boolean;
  /**
   * A warm-up (task 001-307): the checkpoint's tiers report the gitignored
   * worktree paths each file read, stored for setup as `readIgnoredReads`
   * returns them. Keys, closures and results are as without it.
   */
  readonly observeIgnored?: boolean;
  /** Only this lane's test files (task 004-61); absent, both lanes. */
  readonly lane?: CheckpointLane;
}

/**
 * What a `squeal run --slow` request did (spec 004 D2, trigger (b)). The
 * slow tier then runs once no fast file is pending, whatever the consumers'
 * turns.
 */
export interface SlowSuiteRequest {
  /** The worktree's revision when the request arrived. */
  readonly revision: RevisionNumber;
  /**
   * Slow files the request put in the queue or found queued or running: 0
   * when none is declared or every slow file is current at the revision.
   */
  readonly queued: number;
  /**
   * Row 011-325: the id the request's covered files are recorded under
   * (`readCoveredFiles`); absent from a scheduler before it and for a lint
   * group, which covers no test file.
   */
  readonly coveredId?: string;
  /**
   * Row 011-324: why it queued nothing, set only by a group request's
   * install-wait answer: no dependencies are installed, or a reinstall
   * removed them (`IntakeHost.waiting`). Absent from a scheduler before it.
   */
  readonly installWait?: string;
}

/**
 * Spec 019 D6 "Narrow run" (row 019-49): what `squeal run <group>
 * <path>...` selected. A test file's path selects itself; another path, the
 * edit work 011 C4 step 4 keeps for it among a group's files.
 */
export interface NarrowRun {
  /** The group's test files the paths select, current ones included: what `--wait` waits for. */
  readonly selected: readonly TestFileRef[];
  /** The group's other test files the paths reach; they still wait for its moment. */
  readonly reached: number;
  /**
   * The test files other groups own that the paths select, by group in
   * policy order, each with the paths that select them there.
   */
  readonly others: readonly {
    readonly group: string;
    readonly files: number;
    readonly paths: readonly RelativePath[];
  }[];
  /** The paths that select no test file of any group. */
  readonly unmatched: readonly RelativePath[];
  /** Review 0.1.411, B2: the selected files current when the request was taken; none runs again. */
  readonly current: number;
  /**
   * Review 0.1.411, B2: the selected files neither current nor queued, each
   * with why. They do not run and are not current.
   */
  readonly notRun: readonly NarrowNotRun[];
  /**
   * Row 011-397 (gh-181): the selected files in a named wait's batch once
   * the request was taken, its own included (011 C15), so they run ahead of
   * the other queued files. Absent: a daemon before it, which promoted none.
   */
  readonly promoted?: number;
}

/** A selected file a narrow run could not queue (review 0.1.411, B2). */
export interface NarrowNotRun {
  readonly testFile: TestFileRef;
  /** Why, as a clause: its runner failed, Squeal cannot key it, or no install. */
  readonly reason: string;
}

/** A narrow run's request (row 019-49): `queued` counts the selected files that are not current. */
export interface NarrowRunRequest extends SlowSuiteRequest {
  readonly narrow: NarrowRun;
  /**
   * Row 023-36 (T3; review wave-20 third look): the selected files this
   * request put in the queue itself, none current, queued by another or
   * running then: what a `status --at --run` request flags. In the daemon's
   * process only; no answer on the socket carries it.
   */
  readonly newlyQueued?: readonly TestFileRef[];
}

/**
 * Row 023-34 (review wave-20 B2): a narrow run of `status --at --run`.
 * `lead`, the call named its files, puts them ahead of every earlier
 * batch. Row 023-41 removed `owner`, the take-back's key.
 */
export interface NarrowRunOptions {
  readonly lead?: boolean;
  /**
   * Row 023-36 (T3): a `status --at --run` request; the daemon flags its
   * accepted files, keyed by the request's covered-files id, so what their
   * runs start is stopped. Row 023-68 (round 8 X3): its batch keeps the
   * request's path order, so the two daemons one call asks run its files in
   * one order.
   */
  readonly at?: true;
}

/** `Scheduler.slowWaiting`: what a departure drain's waiting slow lane would leave queued (row 011-163). */
export interface SlowWaiting {
  /** Since when no slow file ran and the drain's fast work was done, or the drain began. */
  readonly since: EpochMs;
  /** The slow files queued, in the lane's order. */
  readonly paths: readonly RelativePath[];
}

/**
 * Spec 017 D7 (agreed with 011, 2026-10-26): the side of the scheduler's
 * pool, its `TierCapacity`, the lint pass takes a slot from. `take` gives a
 * lease, `"wait"` when the pool refused, `null` when it failed and the part
 * runs ungranted; `running` marks a part without a grant until it ends.
 */
export interface SharedCapacity {
  take(
    want: number,
    lane: "fast" | "slow",
    least: number,
    kind: "backlog" | "checkpoint",
  ): { release(): void } | "wait" | null;
  running(workers: number): () => void;
}

/**
 * A worktree's own closure of each test file and the key made from it, as
 * its scheduler's key index holds them (spec 001 D3). The main store's
 * closure is the newest any worktree stored.
 */
export interface ClosureIndex {
  key(testFile: TestFileRef): CheckKey | null;
  closure(testFile: TestFileRef): { readonly paths: readonly RelativePath[] } | undefined;
  /**
   * Spec 015 D9 (row 015-75): the runner `project`'s environment names
   * (`RunnerEnvironment.runnerName`) and the files it was read with, such
   * as a node:test preload's closure; `undefined` before its first read.
   */
  environment?(
    project: ProjectName,
  ): { readonly runner: string; readonly files: readonly RelativePath[] } | undefined;
}

/**
 * Turns revisions into keys, lookups and tiered runs for one worktree.
 *
 * Spec 001 D5: "On each new revision the daemon: invalidates changed paths in
 * the runner and updates the stat cache and reverse index; computes the
 * affected test files and recomputes their keys; looks each new key up in the
 * store [...]; orders the misses [...]; runs them in tiers of a configurable
 * size". Batches are processed one at a time, never overlapping; a tier in
 * flight is never cancelled.
 */
/**
 * The task that holds the scheduler's lock (row 011-302): `operation`, in
 * words that follow "has been" ("applying revision 412"), `null` when its
 * caller named none, and when it took the lock.
 */
export interface LockHolder {
  readonly operation: string | null;
  readonly since: EpochMs;
}

/** Row 011-352: a wake an owner of the scheduler states, as `Scheduler.rest` reports it. */
export interface RestWake {
  /** The owner's wake reason (`WakeReason` in `src/core/scheduler/step-events.ts`). */
  readonly reason: string;
  readonly at: EpochMs;
}

/** Row 011-356: one scheduler step as `Scheduler.onStep` tells it. */
export interface StepSeen {
  /** It ran inside another lock turn (a revision's pass, applied runner work, a request, a queued check): no reads. */
  readonly inTurn: boolean;
  /** The reads it had from its iteration, by name (`install`, `probe`, `lanes`, `rewalk`). */
  readonly reads: readonly string[];
  /** Its decisions' kinds, in the order made. */
  readonly decisions: readonly string[];
  /** Runner work queued, not applied yet, when it decided. */
  readonly runnerWork: number;
  /** The wakes it stated: its next wake's kind; none for a step inside another turn. */
  readonly wakes: readonly string[];
}

/** Row 011-352: what `Scheduler.rest` reports: the next wake and each owner's, earliest first. */
export interface Rest {
  readonly next: RestWake | null;
  readonly wakes: readonly RestWake[];
  /** A busy store's resume is pending: it keeps its own timer (card 9), so a rest does not wait for it. */
  readonly busyResume: boolean;
}

export interface Scheduler {
  /**
   * Seeds the stat cache, keys every test file, and starts the baseline
   * checkpoint: a lookup for every test file, then a run of the misses or
   * lookup only, per policy `baseline.onStart` (D5, D11).
   */
  start(): Promise<void>;
  /**
   * Reconciles one `ChangeFeed` batch and handles the revision it creates, if
   * any. Resolves once the revision is stored with its content re-key and
   * `queued` phases, without waiting on the runner; the runner part
   * (invalidation, affected set, closures, environment) follows after the
   * tier in flight, in batch order (D2, D5). `idle` waits for it.
   */
  handleBatch(batch: CandidateBatch): Promise<void>;
  /** Spec 001 D5 `squeal run --all`: one checkpoint of kind `run-all`, run in tiers. */
  requestFullSuite(request?: FullSuiteRequest): Promise<FullSuiteCheckpoint>;
  /**
   * Spec 004 D2 `squeal run --slow`: queues every slow file that is not
   * current, and lets the slow tier run behind pending fast work even while
   * a consumer is in a turn, until no slow file is left pending.
   */
  requestSlowSuite(): Promise<SlowSuiteRequest>;
  /**
   * Spec 019 D6 `squeal run <group>`: every file of group `group` that is
   * not current is queued, and its lane runs them whatever its moment, as
   * `requestSlowSuite` does for the default `slow` group (it is
   * `requestGroup("slow")`). `null` for a group the policy in force does not
   * have. For `tests` the files queue and the fast tiers run them. Review
   * 0.1.616 B4 (spec 026 D4.3): `paths` for a lint group only, whose
   * waiting checks at those paths alone are released and counted.
   */
  requestGroup(group: string, paths?: readonly RelativePath[]): Promise<SlowSuiteRequest | null>;
  /**
   * Spec 019 D6 "Narrow run" (row 019-49): of group `group`, only the test
   * files `paths` select (`NarrowRun`) run now, whatever its moment; one
   * that is current does not run again. The group's other files keep
   * waiting. `null` for a group the policy in force does not have; rejects
   * for a lint group. Absent: a scheduler before narrow runs.
   */
  requestGroupPaths?(
    group: string,
    paths: readonly RelativePath[],
    options?: NarrowRunOptions,
  ): Promise<NarrowRunRequest | null>;
  /**
   * Row 011-302: tells `listener` what holds the scheduler's lock at once,
   * then at each change, `null` while nothing does, until the returned
   * function is called. A daemon watches only while a `run-group` request
   * waits for the lock, so the lock's turnover costs nothing otherwise.
   * Absent: the scheduler does not say what holds it.
   */
  watchLock?(listener: (holder: LockHolder | null) => void): () => void;
  /**
   * Row 011-397: the worktree's newest revision while a runner part runs
   * with the lock free (the listing), so a request waiting for runner work
   * can name it; `null` while none runs. Absent: a scheduler before it.
   */
  listing?(): RevisionNumber | null;
  /**
   * Row 026-32 (#283): which step of the runner part runs while the lock is
   * free, with its progress where it counts files; `null` while none runs or
   * before its first step. Absent: a scheduler before it (`listing` only).
   */
  refinementProgress?(): RefinementProgress | null;
  /**
   * Row 026-32, row 026-73: queues again each `unknown` file whose recorded
   * not-run reason `match`es (a remote runner's outage, once it reconnects,
   * or a lease wait, once a lease is claimed) and whose key has not moved
   * since, then pumps. A blocked, queued or running file and one marked for
   * another reason stay. Returns how many were queued; `0` when closed or
   * not started. Row 026-108 S2: one asked before the start settled is
   * taken once it has. Absent: a scheduler before it.
   */
  requeueUnknown?(match: (reason: NotRunReason) => boolean): Promise<number>;
  /**
   * Row 026-38 (#304; review 0.1.662 B1): the paths of a remote run's
   * observation that its reader's key keeps, which the run's proof weighs.
   * Absent: a scheduler before it.
   */
  provenObserved?(observed: ObservedInputs): Promise<readonly RelativePath[]>;
  /**
   * Row 026-113 (spec 026 D28.3): `ref`'s `createdByRun` runtime files, which
   * a remote run checks on the remote tree at its end; none before the
   * scheduler starts. Absent: a scheduler before it.
   */
  createdByRun?(ref: TestFileRef): readonly RelativePath[];
  /**
   * Row 018-106 (spec 021 D11; review 0.1.800 B1): `ref`'s declared inputs
   * as the key of the run `runId` holds them, captured at its selection;
   * `null` when no run in flight is `runId`. Absent: a scheduler before it.
   */
  declaredInputs?(ref: TestFileRef, runId: string): readonly RelativePath[] | null;
  /**
   * Row 011-356: tells `listener` each scheduler step as it ends, until the
   * returned function is called (the model test's per-step checks).
   * Absent: the scheduler tells no step.
   */
  onStep?(listener: (seen: StepSeen) => void): () => void;
  /**
   * `squeal retry` (spec 001 D6, 001-368): claims and queues the pending
   * retry requests at this worktree's keys that may run now. A `load`
   * request whose load is too high waits for a later reconciliation pass.
   */
  requestRetries(): Promise<void>;
  /**
   * Spec 011 C15: a named wait promotes `testFiles`, queued in this
   * worktree, to the head of the first group for `withinMs` on this
   * daemon's clock or until their keys settle. Changes only the order of
   * queued files; nothing running is cancelled.
   */
  promote(testFiles: readonly TestFileRef[], withinMs: number, wakeCatchUp?: true): Promise<void>;
  /**
   * Spec 011 C15, focused checks (row 011-145): a named wait with `--check`
   * asks for the checks of each of `testFiles` whose full name holds one of
   * `texts`, run first and alone, until `withinMs` on this daemon's clock.
   * Their outcome is never a result (C5): it goes to the focused meta
   * row. A slow file or one whose runner does not focus gets no entry.
   * Absent: the daemon cannot focus.
   */
  focus?(
    testFiles: readonly TestFileRef[],
    texts: readonly string[],
    withinMs: number,
  ): Promise<void>;
  /**
   * A hook's nudge (task 001-281): a silent Stop ended a turn, so slow files
   * waiting for their consumers to go idle are planned now instead of at the
   * slow tier's recheck. Starts nothing a trigger does not allow.
   */
  nudge(): void;
  /**
   * Row 019-35 (lessons P9): the daemon's lint pass stored a record, so the
   * newest commit report may take its one update now (spec 019 D5 step 3)
   * instead of at the next pass that does not move `HEAD`. Resolves once
   * the update ran or found nothing to do; a failure is a note. Does
   * nothing before `start` and once closed.
   */
  lintRecorded(): Promise<void>;
  /**
   * Spec 003 D3, task 003-26: another worktree grew the shared observed
   * paths. Queues a runner-only refinement, which stores no revision: the
   * runner reports the test files and projects the growth re-keys, and their
   * closures and environments are fetched again. `idle` waits for it.
   * False when nothing took it: before the baseline ends, while waiting for
   * the install, or once closed (004 review wave 2.5, B3); the caller asks
   * again. Synchronous, and it writes no store: the daemon's lifecycle reads
   * its answer at once.
   */
  refreshObserved(): boolean;
  /**
   * Row 018-28: an import added observed entries for `projects`. They are
   * read again first, whatever their runner, so they key their files as a
   * start would; `imports` names those imports for status until their keys
   * are applied (`imports-waiting.ts`; review of 0.1.428, B1); then the
   * refinement `refreshObserved` queues is queued. Row 011-323: the mark is
   * written in a transaction tried again while the store is busy (spec 021
   * D2). False as `refreshObserved`'s; the caller asks again.
   */
  requestImports(projects: readonly ProjectName[], imports: readonly string[]): Promise<boolean>;
  /**
   * Spec 026 D14.5 as amended 2026-11-30 (row 026-61): a CI import's retry
   * request, after `requestImports`. `requestRetries` while runner work
   * waits for no request; while it is deferred (D1, a dormant remote) only
   * a pending retry request for a file this worktree lists takes it, so the
   * import wakes nothing otherwise.
   */
  requestImportRetries(): Promise<void>;
  status(): SchedulerStatus;
  /**
   * Row 011-234 (005 D2 as amended): a named wait's sync, its revision and,
   * for each of `paths`, the test files whose closure in this worktree's
   * key index holds it (`SyncAnswer.readers`). Absent: the daemon names no
   * readers, and the wait selects by the stored closures.
   */
  readers?(paths: readonly RelativePath[], read?: SyncRead): Promise<SyncAnswer>;
  /**
   * Spec 023 D4.5, D7.3 as amended (row 023-40c): the test files `paths`
   * select, from the key index alone (closures, environment files,
   * declared inputs), with no runner call. Absent: a scheduler before it.
   */
  changedSelects?(paths: readonly RelativePath[]): Promise<readonly TestFileRef[]>;
  /**
   * Spec 023 D4.9 (row 023-40c): per test file whose closure holds a path
   * `picks` picks, by `testFileId`, the first such path (sorted), from the
   * key index under the lock. Absent: a scheduler before it.
   */
  closureReads?(picks: (path: RelativePath) => boolean): Promise<ReadonlyMap<string, RelativePath>>;
  /**
   * Row 023-94 (spec 023 D7.3, spec 026 D1.4, D14.5): an explicit request
   * to open every runner: wakes a dormant remote, holds the runners open
   * and runs the owed baseline; resolves once that is done, or at once
   * when a stack waits for a lease. A commit daemon's start asks it.
   * Absent: a scheduler before it.
   */
  openRunners?(): Promise<void>;
  /**
   * Spec 026 D28.1, D29.1 (row 026-67): resolves once the local listing of a
   * dormant worktree was applied, dropped, answered `null`, or was never
   * started (the start decided so, or the scheduler closed). Never rejects.
   */
  dormantListingSettled(): Promise<void>;
  /**
   * Row 011-352: resolves once the scheduler rests (`GLOSSARY.md`, "Rest"):
   * no wake pass runs, none of its own async work is open, its lock has
   * nothing queued or running, no wake is due, and this still holds after
   * one `setImmediate`. A runner's run is set aside: a run that is held
   * counts as rest; its end does not. On a virtual clock a wake already due
   * fires only when time advances, so a test advances by 0 first.
   */
  rest(): Promise<Rest>;
  /**
   * A slow file (spec 004 D2) is queued or running. A daemon whose last
   * session left drains them before it exits (001 D10 as amended, task
   * 004-29). False before the scheduler started and once it closed.
   */
  slowPending(): boolean;
  /**
   * The daemon is in use (011 C9 as amended 2026-10-21, row 011-92): an
   * edit's work, a promoted file, an open explicit checkpoint, an open `run
   * --slow` request or a new failure's re-run is queued or running. The
   * backlog is no use, queued or running, slow files no request asked for
   * included, so the unused stop does not wait for it. False before the
   * scheduler started and once it closed.
   */
  inUse(): boolean;
  /** Test files queued, fast and slow: what an unused stop leaves to the next daemon (row 011-92). */
  queued(): number;
  /**
   * Row 018-12: how many test files that explicit requests queued (`run
   * --all`, `run --fast`, `run <group>`, `squeal retry`) have ended, a
   * running count. Each end is activity for the idle exit; the scheduler's
   * own work counts nothing. Absent on a scheduler before it.
   */
  requestProgress?(): number;
  /**
   * A departure drain runs only its session's work (011 C9 as amended
   * 2026-10-21, row 011-93): with `true` the backlog stays queued for the
   * next daemon and the slow tier yields the slot to another worktree's
   * fresh mark; `false`, a session registered, ends the pause.
   */
  pauseBacklog(on: boolean): void;
  /**
   * Spec 011 C9, "Holds" (row 011-74): reads the worktree's command holds
   * again (the `commandHold` row of `meta`) and removes, with one note each, those
   * whose processes are both gone or whose `until` passed. While one holds,
   * no tier starts, and the tiers in flight whose runner cancels are
   * cancelled, their unfinished files queued again; it resolves once those
   * tiers ended, with `true`. When none holds any more, the queued work
   * starts. Before the scheduler started it only reads.
   */
  commandHold(): Promise<boolean>;
  /**
   * What the worktree is owed and the last session's departure drains
   * before the exit, as the drain's notes name it: an explicit checkpoint
   * open, or a new failure's re-run queued or running (task 001-219).
   * `null` with nothing owed, before the scheduler started and once it closed.
   */
  owedWork(): string | null;
  /**
   * A departure drain's slow lane waits (011 C9 as amended 2026-10-23, row
   * 011-163): the drain's fast work is done, no slow file runs, and slow
   * files are queued. `null` otherwise, when no drain paused the backlog,
   * before the scheduler started and once it closed.
   */
  slowWaiting(): SlowWaiting | null;
  /** Paths the stat cache holds, for `ChangeFeed` reconciliation passes. */
  trackedPaths(): Iterable<RelativePath>;
  /**
   * Gitignored files watched anyway: closure paths (generated code) and the
   * installed lockfile (D2). For `ChangeFeed.setExtraFiles`.
   */
  extraFiles(): readonly RelativePath[];
  /** Spec 015 D9 (review 0.1.297 B3): this worktree's own closures and keys; `null` before `start`. */
  keyIndex(): ClosureIndex | null;
  /** Spec 017 D7 (agreed with 011, 2026-10-26): the pool its tiers share with the lint pass; `null` with none. */
  capacity(): SharedCapacity | null;
  /**
   * Waits for the tiers in flight, starts no other, abandons an open
   * checkpoint. With `cancel`, also during a close already begun, the tiers
   * in flight are cancelled first (`squeal stop`, D10, task 001-367).
   */
  close(options?: SchedulerCloseOptions): Promise<void>;
}

export interface SchedulerCloseOptions {
  /** Cancel every tier in flight, as a timeout stops one; what it cut short stays queued. */
  readonly cancel?: boolean;
  /** What the cancel's runs name as its cause (row 011-56); absent, a neutral text. */
  readonly cause?: Extract<CancelCause, "stop" | "step-down">;
}
