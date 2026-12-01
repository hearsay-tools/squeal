import { readPolicy } from "../daemon/policy.js";
import { testFileId } from "../keys/reverse-index.js";
import { hostLoad } from "../retry/load.js";
import { claimBoundMs } from "../scheduler/claims.js";
import { publishedPoolWaits, runWaitKey } from "../scheduler/pool-wait.js";
import { publishedBatches } from "../scheduler/promotions-row.js";
import { type PublishedQuiet, publishedWaits } from "../scheduler/quiet.js";
import { runnerPartBoundMs } from "../scheduler/runner-work-bound.js";
import { groupView, laneFor, slowView } from "../scheduler/slow.js";
import { type FileClass, NO_STATES, type StatesTally } from "../state/file-class.js";
import { readHeaderOf } from "../state/header.js";
import { readWorktreeStates } from "../store/status-reads.js";
import type { ResolvedGroup } from "../types/check-groups.js";
import type { AbsolutePath, EpochMs, ProjectName, WorktreeId } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Policy } from "../types/policy.js";
import { kindOfProject } from "../types/runner-kinds.js";
import { isGroupLane, SLOW_GROUP, TESTS_GROUP } from "../types/scheduler.js";
import type {
  BatchPlace,
  FileEnd,
  LoadNow,
  SlowSlotHolders,
  Standing,
  TierYield,
} from "../types/standing.js";
import type { DaemonLiveness, StatusHeader, UnknownTestFile } from "../types/status.js";
import type { Store } from "../types/store.js";
import type { RunRecord, TestFileKeyRecord } from "../types/store-records.js";
import type { FileAnswer, NamedVerdict, WorktreeReads } from "../types/verdict.js";
import { classFrom, fileAnswer } from "../verdict/decide.js";
import { readHolds } from "./holds.js";
import { claimantOf, liveStartedAt, openRuns, openRunsOf } from "./open-runs.js";
import { overrunOf } from "./overrun-facts.js";
import { readRemoteSummary, unboundNotRun } from "./remote-status.js";
import { retriedRuns } from "./retried.js";
import { slowSlotOf } from "./slot-holders.js";
import { type Facts, once, setupsOf, unknownStanding } from "./standing-facts.js";
import { endOf, liveYieldRow, withYieldFacts } from "./standing-yields.js";
import { checksByFile, keyedUnlisted, unknownReasons } from "./unknown-files.js";

/*
 * Task 011-12 (011 C15, issues 17, 23, 24): what a named wait says of each
 * selected test file, its class and verdict, and for one still pending the
 * one thing that holds it, with its bound when the store knows one.
 */

/**
 * What holds a pending selected file (011 C15): its own run in its lane; the
 * tier running in its lane; another worktree's run of its key (C7); the slow
 * tier's turn (004 D2); the revision's runner part (C4); or nothing known,
 * `queued`. A queued one is `promoted` while a named wait's promotion
 * the live daemon published holds it (011-11, 011-13). Row 011-27: a run's
 * and a tier's count of test files, and a running slow file's global setup.
 */
export type PendingReason = Extract<
  Standing,
  {
    readonly kind:
      | "running"
      | "queued"
      | "claim"
      | "slow"
      | "unlisted"
      | "on-hold"
      | "remote-unbound";
  }
>;

export interface NamedFile {
  readonly testFile: TestFileRef;
  readonly state: FileClass;
  readonly verdict?: NamedVerdict;
  /** With `pending`. */
  readonly pending?: PendingReason;
  /** With `unknown`: why, as status names it (`unknownReasons`). */
  readonly unknown?: UnknownTestFile;
  /**
   * Row 011-27: where a file without a verdict stands, for its next step
   * (`nextStep`): a `stale` or `unknown` one's other worktree's claim first
   * (design 011-24 section 3, the order rule), else its own state.
   */
  readonly standing?: Standing;
  /** Row 011-274 (gh-111): a running file its runner reported ended; never in `standing`, which a group shares. */
  readonly end?: FileEnd;
}

/**
 * Each of `files`, in their order, from one read of the store: the class
 * the verdict (`verdictOf`) counts it in, its verdict, and why it is pending or
 * `unknown`. `daemon` is the snapshot's liveness: only a live daemon's open
 * runs hold a file. Row 011-411 (gh-250): a caller that built the snapshot
 * passes the rows it read (`reads`), so no state is read again.
 */
export function readNamedFiles(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  files: readonly TestFileRef[],
  daemon: DaemonLiveness,
  now: EpochMs,
  load: () => LoadNow = hostLoad,
  reads?: WorktreeReads,
  answers?: readonly FileAnswer[],
): readonly NamedFile[] {
  return standingsOf(store, worktreeId, root, daemon, now, load, reads)(files, answers);
}

/**
 * `readNamedFiles` over any files of the worktree, from one read: status's
 * `Outstanding:` groups pass the rows its snapshot read (`reads`), so no
 * state is decoded twice (row 011-29).
 */
export function standingsOf(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  daemon: DaemonLiveness,
  now: EpochMs,
  load: () => LoadNow = hostLoad,
  reads?: WorktreeReads,
): (files: readonly TestFileRef[], answers?: readonly FileAnswer[]) => readonly NamedFile[] {
  const states = reads?.states ?? readWorktreeStates(store, worktreeId);
  const keys = reads?.keys ?? store.testFileKeys.list(worktreeId);
  const rows = new Map(keys.map((row) => [testFileId(row.testFile), row]));
  // Each file's own test and file checks counted; a global setup's state is never a test file's (011-476).
  const tally = (ref: TestFileRef) => states.files.get(testFileId(ref))?.checks ?? NO_STATES;
  // An unknown check's reason and every global setup are notable states.
  const notable = checksByFile(states.notable);
  const policy = readPolicy(root);
  const worktree = store.worktrees.get(worktreeId);
  const startedAt = liveStartedAt(worktree, daemon);
  const runs = reads?.runs ?? openRuns(store, worktree, daemon);
  // What the live daemon published: promotions, its tiers' yields (rows 011-51, 011-209) and the waits for quiet (row 011-82).
  // Row 011-268: each promoted file's batch, past its wait's deadline until its files settle.
  const promoted =
    startedAt === null
      ? new Map<string, BatchPlace | null>()
      : publishedBatches(store, worktreeId, startedAt, now);
  const batchOf = (ref: TestFileRef) => {
    const place = promoted.get(testFileId(ref));
    return place === null || place === undefined ? {} : { batch: place };
  };
  const row = liveYieldRow(store, worktreeId, startedAt);
  const yields = row.tiers;
  const quiet = startedAt === null ? null : publishedWaits(store, worktreeId, startedAt, now);
  // Row 011-309: the lanes whose tier the pool refused, with what the pool read.
  const pool = startedAt === null ? null : publishedPoolWaits(store, worktreeId, startedAt, now);
  const header = reads?.header ?? readHeaderOf(store, worktreeId, states, keys);
  const unlisted = unlistedReason(header, policy);
  const reasons = unknownReasons(store, worktreeId, states.notable, root, now);
  const setups = setupsOf(states.notable);
  const retried = retriedRuns(store, worktreeId);
  const alive = daemon.state === "alive";
  // Row 011-73 (C9, C15): while on hold no tier starts, so a queued file waits for the hold.
  const hold = (reads?.holds ?? readHolds(store, worktree, daemon, now))[0];
  const unboundOf = once(() => unboundNotRun(readRemoteSummary(store, worktreeId)));
  const slot = once(() =>
    reads?.slowSlot === undefined
      ? slowSlotOf(store, worktreeId, root, header, alive, now)
      : (reads.slowSlot ?? undefined),
  );
  const yieldReads = {
    row,
    startedAt,
    laneOf: (f: TestFileRef) => laneFor(policy, f, runnerLaneOf(policy, f.project)),
  };
  // A running file's own run; any other file's, the open run of its lane.
  const yieldFacts = (pending: PendingReason, lane: string, run: RunRecord | undefined) => {
    if (pending.kind === "running") return withYieldFacts(pending, lane, run, yieldReads);
    if (pending.kind !== "queued" && pending.kind !== "unlisted") return pending;
    return withYieldFacts(pending, lane, runIn(runs, lane, policy), yieldReads);
  };
  const facts: Facts = {
    lookupOnly: policy.baseline.onStart === "lookup-only",
    installCommand: header.installCommand ?? null,
    load: once(load),
    // What `run --all --wait` runs, from the rows and states read above: no further read.
    notCurrent: once(
      () => keys.filter((row) => fileAnswer(row, tally(row.testFile)).state !== "current").length,
    ),
  };
  /** One file's entry: its class and word from `given` when the caller decided them, else from its own checks. */
  const entryOf = (ref: TestFileRef, id: string, given: FileAnswer | undefined): NamedFile => {
    const row = rows.get(id);
    const own = tally(ref);
    const answer = resolveAnswer(given, row, own);
    const { state } = answer;
    if (state === "current") return { testFile: ref, ...answer };
    // The order rule (design 011-24 section 3): a run of its key elsewhere is waited for, not retried.
    const key = row?.key ?? null;
    const claimant =
      state === "pending" || key === null ? null : claimantOf(store, worktreeId, ref, key, now);
    const claim: Standing | null =
      claimant === null
        ? null
        : { kind: "claim", worktree: claimant.worktree.root, until: claimBound(policy, now) };
    if (state === "stale") {
      const standing: Standing = claim ?? {
        kind: "stale",
        verdict: answer.verdict ?? null,
        lookupOnly: facts.lookupOnly,
        notCurrent: facts.notCurrent(),
      };
      return { testFile: ref, ...answer, standing };
    }
    if (state === "unknown") {
      if (row === undefined) return { testFile: ref, state };
      const unknown = reasons.ofCounted(row, own.count, notable.get(testFileId(ref)) ?? []);
      // Row 011-443 (gh-142): a file keyed after the last listing waits for it, never "nothing queued it".
      const listing = unlisted !== null && keyedUnlisted(row, header.refinedRevision, own.count);
      return {
        testFile: ref,
        state,
        unknown,
        standing: claim ?? (listing ? unlisted : unknownStanding(unknown, facts)),
      };
    }
    const running = row?.pending === "running" || own.running;
    const lane = laneFor(policy, ref, runnerLaneOf(policy, ref.project));
    const run = running ? runOf(runs, ref) : undefined;
    // Row 019-16: every group lane's runs have their own instance and global setup (019-12).
    const setup = isGroupLane(lane) ? setups.get(ref.project) : undefined;
    const base: PendingReason = running
      ? {
          kind: "running",
          lane,
          since: run?.startedAt ?? null,
          ...(run === undefined ? {} : { files: run.testFiles.length }),
          ...(setup === undefined ? {} : { setup }),
        }
      : (unlisted ?? queuedReason(store, worktreeId, ref, key, lane, runs, policy, now));
    // Row 011-209 (issue-91 F1 to F4): the running line reads the standing the queued line reads.
    const told = yieldFacts(base, lane, run);
    // Row 011-283: a retry's run keeps its normal priority, and its line says so.
    const asRetry = told.kind === "queued" && !promoted.has(testFileId(ref)) && retried(ref, key);
    // Row 026-94: a returning run waiting for CPU, from the `pool-wait` row already read.
    const runPool =
      told.kind === "running" && run !== undefined ? pool?.get(runWaitKey(run.id)) : undefined;
    const pending: PendingReason =
      told.kind === "running"
        ? {
            ...told,
            ...batchOf(ref),
            ...overrunOf(ref, told, run, yieldReads.row, now),
            ...(runPool === undefined ? {} : { pool: runPool }),
          }
        : asRetry
          ? { ...told, retried: true }
          : told;
    if (hold !== undefined && (pending.kind === "queued" || pending.kind === "slow")) {
      const held: PendingReason = { kind: "on-hold", hold };
      return { testFile: ref, state, pending: held, standing: held };
    }
    // Spec 026 D21.4, D29.2 (row 026-70): a stack bound to no pool runs no queued file.
    const unbound = pending.kind === "queued" ? unboundOf() : null;
    if (unbound !== null) {
      const held: PendingReason = { kind: "remote-unbound", reason: unbound };
      return { testFile: ref, state, pending: held, standing: held };
    }
    // Row 011-82: no tier runs in its lane, which waits for quiet; the wait holds no promoted file.
    const wait = pending.kind === "queued" ? quietWait(quiet, pending.lane) : undefined;
    if (pending.kind === "queued" && pending.behind === null && wait !== undefined) {
      if (!promoted.has(testFileId(ref))) {
        const held: PendingReason = { ...pending, ...wait };
        return { testFile: ref, state, pending: held, standing: held };
      }
    }
    // Row 011-309: no tier runs in its lane, whose tier the pool refused; a batch's never waits.
    const refused = pending.kind === "queued" ? pool?.get(pending.lane) : undefined;
    if (pending.kind === "queued" && pending.behind === null && refused !== undefined) {
      if (!promoted.has(testFileId(ref))) {
        const held: PendingReason = { ...pending, pool: refused };
        return { testFile: ref, state, pending: held, standing: held };
      }
    }
    if (pending.kind === "queued" && promoted.has(testFileId(ref))) {
      // Row 011-51: whether the tier it is queued behind yields to it, as the daemon published.
      const tier = pending.behind === null ? undefined : yieldIn(runs, lane, policy, yields);
      const promotedReason: PendingReason = {
        ...pending,
        promoted: true,
        ...(tier === undefined ? {} : { yields: tier }),
        ...batchOf(ref),
      };
      return { testFile: ref, state, pending: promotedReason, standing: promotedReason };
    }
    if (pending.kind === "slow") {
      // Row 011-58 (gh-58): while the daemon waits for the slot, who holds it (`slotOf`).
      const held = slotOf(pending, slot);
      if (held !== undefined) {
        const waiting: PendingReason = { ...pending, slot: held };
        return { testFile: ref, state, pending: waiting, standing: waiting };
      }
    }
    if (pending.kind === "unlisted" && promoted.has(testFileId(ref))) {
      // C15: "; the run yields" when the run the runner part waits for is cancelled for it.
      const run = yieldIn(runs, lane, policy, yields);
      if (run?.kind === "yields") {
        const yielding: PendingReason = { ...pending, yields: run };
        return { testFile: ref, state, pending: yielding, standing: yielding };
      }
    }
    // Row 011-274 (gh-111): a running file its runner reported ended.
    return {
      testFile: ref,
      state,
      pending,
      standing: pending,
      ...endOf(ref, pending, run, yieldReads),
    };
  };
  return (files, answers) => {
    const givenById =
      answers === undefined
        ? undefined
        : new Map(answers.map((entry) => [testFileId(entry.testFile), entry]));
    return files.map((ref): NamedFile => {
      const id = testFileId(ref);
      const given = givenById?.get(id);
      if (given?.asked !== true) return entryOf(ref, id, given);
      // Review 0.1.716 B1: an asked file's own standing is read first, as before the rule moved
      // to the verdict module (its claim lookup and its unknown reason are store reads); the
      // asked standing then replaces it. `test/verdict/read-moments-all.test.ts` holds the calls.
      entryOf(ref, id, undefined);
      return { testFile: ref, state: "pending", standing: { kind: "asked" } };
    });
  };
}

/**
 * The wait that holds `lane`'s queued files longest: after a cancel (row
 * 011-82) or before its catch-up (row 011-153), whose files the store does
 * not tell apart from the rest of the lane's queue.
 */
function quietWait(
  quiet: PublishedQuiet | null,
  lane: string,
): { quietUntil: EpochMs; quietCatchUp?: true } | undefined {
  const backlog = quiet?.backlog.get(lane);
  const catchUp = quiet?.catchUp.get(lane);
  if (catchUp !== undefined && (backlog === undefined || catchUp > backlog))
    return { quietUntil: catchUp, quietCatchUp: true };
  return backlog === undefined ? undefined : { quietUntil: backlog };
}

/**
 * A claim's bound: the waiter's runs from when its daemon first saw the
 * claim, which only that daemon knows and is no later than now, so now plus
 * the bound is a true "at most". The claimant's run start says nothing: its
 * own policy, not this one, bounds its run (review wave-1.11 B1, re-review).
 */
function claimBound(policy: Policy, now: EpochMs): EpochMs {
  return now + claimBoundMs(policy.runner.timeoutMs);
}

/**
 * Task 004-78 (research `atomic-flags-0215.md` 4, item 1): the ids of
 * `files` that run only on a pause, each a slow file still queued with
 * nothing holding it but the slow tier's turn (`queuedReason`'s `slow`): no
 * run of its own, none in its lane, no other worktree's claim. A named wait
 * leaves them out of what it holds for, since nothing runs them inside the
 * agent's turn but `run --slow` (004 D2, D9). Only under `slow.trigger:
 * "idle"`: a continuous lane runs them in the turn once the revision is
 * `slow.quietMs` old, so the wait holds for them as for any file (004-80).
 * Row 019-25 (spec 019 D1): by the moment of the group that owns the file.
 * A group at `pause`, `stop` or `commit` runs outside the turn, under every
 * trigger; one at `edit` runs in it. The default `slow` group is at `edit`
 * exactly under `"continuous"` (D2), so without `checks` this is 004-80's
 * rule.
 */
export function pauseOnlyIds(
  store: Store,
  worktreeId: WorktreeId,
  root: AbsolutePath,
  files: readonly TestFileRef[],
  daemon: DaemonLiveness,
  now: EpochMs,
): ReadonlySet<string> {
  const policy = readPolicy(root);
  const groups = groupView(policy);
  const slow = files.filter((ref) => outsideTurn(groups.of(ref)));
  if (slow.length === 0) return new Set();
  const rows = new Map(
    store.testFileKeys.list(worktreeId, slow).map((row) => [testFileId(row.testFile), row]),
  );
  // Task 011-42: a named wait calls this on each poll; it reads the slow files' states only.
  const checks = checksByFile(store.knownStates.list(worktreeId, slow));
  const runs = openRunsOf(store, worktreeId, daemon);
  const ids = new Set<string>();
  for (const ref of slow) {
    const id = testFileId(ref);
    const row = rows.get(id);
    const own = checks.get(id) ?? [];
    if (classFrom(row, own) !== "pending") continue;
    if (row?.pending === "running" || own.some((s) => s.pendingPhase === "running")) continue;
    const lane = laneFor(policy, ref, runnerLaneOf(policy, ref.project));
    const reason = queuedReason(store, worktreeId, ref, row?.key ?? null, lane, runs, policy, now);
    if (reason.kind === "slow") ids.add(id);
  }
  return ids;
}

/**
 * Who holds the slow slot the file waits for (`slot`); none for a
 * configured group's file, whose slot is its group's (row 019-25).
 */
function slotOf(
  pending: Extract<PendingReason, { kind: "slow" }>,
  slot: () => SlowSlotHolders | undefined,
): SlowSlotHolders | undefined {
  return pending.group === undefined ? slot() : undefined;
}

/** Whether a group's moment runs its files outside the agent's turn: a group lane not at `edit`. */
function outsideTurn(group: ResolvedGroup): boolean {
  return group.name !== TESTS_GROUP && group.at !== "edit";
}

/** Whether the open run of `lane` yields, as `yields` holds it; `undefined` when not known. */
function yieldIn(
  runs: readonly RunRecord[],
  lane: string,
  policy: Policy,
  yields: ReadonlyMap<string, TierYield>,
): TierYield | undefined {
  const run = runIn(runs, lane, policy);
  return run === undefined ? undefined : yields.get(run.id);
}

/** The open run of `lane`, a tier holding one file of it. */
function runIn(runs: readonly RunRecord[], lane: string, policy: Policy): RunRecord | undefined {
  return runs.find((run) =>
    run.testFiles.some((f) => laneFor(policy, f, runnerLaneOf(policy, f.project)) === lane),
  );
}

/**
 * The lane the daemon's composite runner gives `project` (`RunnerAdapter.lane`
 * is its owner's name): a configured node:test, pytest or jest project's, else
 * Vitest's. Learned at run time by the daemon; the policy names the same.
 */
function runnerLaneOf(policy: Policy, project: ProjectName): string {
  return kindOfProject(policy, project);
}

/** Why a file not running is still queued, past the runner part (`readNamedFiles`). */
function queuedReason(
  store: Store,
  worktreeId: WorktreeId,
  ref: TestFileRef,
  key: string | null,
  lane: string,
  runs: readonly RunRecord[],
  policy: Policy,
  now: EpochMs,
): PendingReason {
  const claimant = key === null ? null : claimantOf(store, worktreeId, ref, key, now);
  // Row 011-124 (C7, `peekClaim`): with a result stored at its key the file waits on no claim;
  // the daemon takes it with no run, or runs the file here when that is a failure it holds.
  // `usedAt` 0: a read, not a lookup hit. An edit's work or a forced file is the daemon's to know.
  if (claimant !== null && store.results.byKey(key, 0).length === 0) {
    return { kind: "claim", worktree: claimant.worktree.root, until: claimBound(policy, now) };
  }
  const tier = runIn(runs, lane, policy);
  if (tier !== undefined) {
    return { kind: "queued", lane, behind: tier.startedAt, files: tier.testFiles.length };
  }
  const group = groupView(policy).of(ref);
  if (group.name !== SLOW_GROUP && group.name !== TESTS_GROUP) {
    // Row 019-25: a configured group's file waits for its group's moment.
    return { kind: "slow", group: { name: group.name, at: group.at } };
  }
  if (slowView(policy).isSlow(ref)) {
    return policy.slow.trigger === "idle" ? { kind: "slow", pausesOnly: true } : { kind: "slow" };
  }
  return { kind: "queued", lane, behind: null };
}

/**
 * While the runner part of the revision is pending no tier starts (C4): the
 * revision and the bound on each of its runner calls, `runnerPartBoundMs`;
 * `null` when it is listed.
 */
function unlistedReason(header: StatusHeader, policy: Policy): PendingReason | null {
  const refined = header.refinedRevision;
  if (header.runnerPartPending !== true || refined === null || refined === undefined) return null;
  // C4's bound is per runner call (an invalidate, then an affected call, each its own),
  // and the store keeps no call's start: the bound is said per call, never as a
  // countdown from the revision's age (review wave-1.11 B3).
  const callBoundMs = runnerPartBoundMs(policy.runner.timeoutMs);
  const runners = header.listingRunners;
  return {
    kind: "unlisted",
    revision: header.revision,
    callBoundMs,
    ...(runners === undefined ? {} : { runners }),
  };
}

function runOf(runs: readonly RunRecord[], ref: TestFileRef): RunRecord | undefined {
  const id = testFileId(ref);
  return runs.find((run) => run.testFiles.some((f) => testFileId(f) === id));
}

function resolveAnswer(
  given: FileAnswer | undefined,
  row: TestFileKeyRecord | undefined,
  own: StatesTally,
): Pick<FileAnswer, "state" | "verdict"> {
  if (given === undefined) return fileAnswer(row, own);
  return given.verdict === undefined
    ? { state: given.state }
    : { state: given.state, verdict: given.verdict };
}
