import type { KeyChange } from "../keys/key-index.js";
import { closuresToReresolve } from "../keys/resolution.js";
import { testFileId } from "../keys/reverse-index.js";
import { listPaths } from "../text.js";
import type { ProjectName, RelativePath, RevisionNumber } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Revision } from "../types/revision.js";
import type {
  InvalidatedPath,
  InvalidateResult,
  RunnerClosure,
  RunnerEnvironment,
} from "../types/runner.js";
import type { RefinementStage } from "../types/scheduler.js";
import { type SchedulerContext, tryRunner } from "./context.js";
import { demote, type EditCut, editWork, fetchEditCut, observedDirectOf } from "./edit-cut.js";
import { type Failures, failed, type RecordedFailure, settleFailures } from "./failures.js";
import { bindWalks } from "./fresh-walks.js";
import type { Ledger } from "./ledger.js";
import { listTestFilesOf, recordOmittedTestFiles } from "./omitted-test-files.js";
import { catchUpIds, quietCaughtUp, quietQueued } from "./quiet.js";
import {
  applyListing,
  type ContentRekey,
  isCatchUp,
  type RevisionEdit,
  storeClosures,
  toInvalidatedPath,
} from "./revision.js";
import { type RunnerPartBound, runnerPartBound } from "./runner-work-bound.js";
import { affectedAsk, askAffected } from "./stored-affected.js";

/**
 * Row 026-32 (#283): the most `runner.closure` calls of one runner part in
 * flight at once. Over a remote runner each call is a round trip, so 2,000
 * of them one after another held a revision's results for minutes.
 */
export const CLOSURE_CONCURRENCY = 16;

/** Row 026-32: told each step of a runner part as it starts, and each closure as it settles. */
export type RefinementListener = (stage: RefinementStage, done?: number, total?: number) => void;

/**
 * Calls `each` on every item, at most `limit` at a time, and returns the
 * answers in the items' order. Once `stop` is true no further call starts;
 * the items not called have no answer (`undefined`). `each` must not reject.
 */
export async function mapBounded<T, R>(
  items: readonly T[],
  limit: number,
  each: (item: T) => Promise<R>,
  stop: () => boolean = () => false,
): Promise<(R | undefined)[]> {
  const answers = new Array<R | undefined>(items.length).fill(undefined);
  let next = 0;
  const lane = async (): Promise<void> => {
    while (next < items.length && !stop()) {
      const index = next++;
      answers[index] = await each(items[index] as T);
    }
  };
  await Promise.all(Array.from({ length: Math.min(Math.max(1, limit), items.length) }, lane));
  return answers;
}

/**
 * What the runner said about one revision: the runner phase of its
 * refinement, fetched without the scheduler lock (review wave 4.5, S3).
 */
export interface RunnerPart {
  readonly revision: Revision;
  /** `ledger.broken` when the runner phase started: a failure is being retried. */
  readonly retrying: boolean;
  readonly failures: Failures;
  /** `null` when not read, or when the read failed (then in `failures`). */
  readonly environments: readonly RunnerEnvironment[] | null;
  /** `undefined` when not listed; `null` when the listing failed. */
  readonly listed: readonly TestFileRef[] | null | undefined;
  /**
   * How many files the listing left out, recorded by the apply (row
   * 011-498); absent or `null` when not listed, failed, or a deferred
   * runner's gap left no count.
   */
  readonly omitted?: number | null;
  /** `testFileId`s of the runner's direct importers (D5 step 4). */
  readonly direct: ReadonlySet<string>;
  /** The revision is catch-up (`ContentRekey.catchUp`, task 011-22). */
  readonly catchUp?: boolean;
  /** `ContentRekey.recent`: the files the content part left recent. */
  readonly recent?: readonly TestFileRef[];
  /** `ContentRekey.edits`: the revisions a superseding part stands for (row 011-396). */
  readonly edits?: readonly RevisionEdit[];
  /**
   * The edit cut (`fetchEditCut`, task 011-25); absent when `affected`
   * gave no answer or the revision is catch-up, so every reached file stays
   * an edit's work or is catch-up as before.
   */
  readonly cut?: EditCut;
  /** Every test file whose closure was asked for, whether or not the runner answered. */
  readonly reresolved: readonly TestFileRef[];
  readonly closures: readonly RunnerClosure[];
}

/**
 * The runner phase of a revision's refinement, after `rekeyContent` stored
 * the revision. Calls the runner and reads scheduler state, but writes none,
 * so it runs without the scheduler lock and a batch is never held behind it
 * (D2: "Creating a revision never waits on the runner"). `applyRunnerPart`
 * applies the result under the lock.
 *
 * Spec 001 D5: "1. invalidates changed paths in the runner [...]; 2.
 * computes the affected test files and recomputes their keys". In detail:
 *
 * - `runner.invalidate` with every change, and as `touch` each path its
 *   batch touched with no change (task 001-159), whose referencing test
 *   files' closures are fetched again, and each path a named request sent
 *   (`named`, row 011-493), which fetches none; after a recheck that recreated
 *   projects (`recheckRunner`, task 007-26), those projects instead;
 * - the environment is read again when the runner recreated a project, when
 *   an environment input changed, or while a runner failure is outstanding;
 * - the test file list is re-read after an add, a delete, a recreate, a
 *   failed listing, or an `invalidate` that reports `relist` (row 011-493);
 * - closures are fetched again from the runner for files whose content key
 *   moved, the union of `closuresToReresolve` and the affected set (review:
 *   a rekey alone misses a newly created import target or snapshot), new
 *   files, every file of a recreated project, every blocked file, and the
 *   files an earlier refinement found changed while it ran (`carried`).
 *
 * Each call is bounded (`RunnerPartBound`, task 001-228): one past the
 * bound is abandoned as if it failed, with a note, and the calls after it
 * are not made, so a stalled runner holds a revision's results and every
 * wait for them no longer than the bound. Closures are asked for
 * `CLOSURE_CONCURRENCY` at a time (row 026-32), and kept in the order they
 * were asked for, as are their failures.
 *
 * `onProgress` is told each step as it starts (row 026-32), so a request
 * waiting on the runner part can say which one holds it.
 *
 * Refinements run one at a time and in revision order, so each sees the
 * runner as every earlier one left it. A queued one that has not started
 * stands for every later revision too (`supersede`, row 011-396). They run beside the tiers in flight
 * (task 001-140), whose stability check covers what changes meanwhile.
 */
/**
 * Whether a runner part lists (step 1's `testFiles`): after an add or a
 * delete (`structural`), a recreated project, or a failed listing. Row
 * 011-485: a failed listing is a failure (D5), and a retry lists again, so a
 * file gone from disk is retired by the first listing that works. Row
 * 011-493 (C4, amended 2026-12-06): and when `invalidate` reports `relist`,
 * a changed or touched test file the runner's listing lacks.
 */
function listsAgain(
  structural: boolean,
  invalidated: InvalidateResult | null,
  ledger: Ledger,
): boolean {
  if (structural || ledger.listingFailed || ledger.broken) return true;
  return (invalidated?.recreatedProjects.length ?? 0) > 0 || invalidated?.relist === true;
}

export async function fetchRunnerPart(
  context: SchedulerContext,
  ledger: Ledger,
  revision: Revision,
  content: ContentRekey,
  carried: Iterable<TestFileRef>,
  touched: readonly InvalidatedPath[] = [],
  rechecked?: readonly ProjectName[],
  onProgress: RefinementListener = () => {},
): Promise<RunnerPart> {
  const { keys, runner } = context;
  const bound = runnerPartBound(context);
  const changes = revision.changes;
  const paths = changes.map((c) => c.path);
  const structural = changes.some((c) => c.oldHash === null || c.newHash === null);
  const failures: Failures = new Map();
  const retrying = ledger.broken;
  const invalidations: InvalidatedPath[] = [...changes.map(toInvalidatedPath), ...touched];

  if (rechecked === undefined) onProgress("invalidating");
  const invalidated =
    rechecked === undefined
      ? await tryRunner(
          context,
          `invalidate (${listPaths(invalidations.map((p) => p.path))})`,
          () => bound.call(() => runner.invalidate(invalidations)),
          (reason, notRun) => failed(failures, null, reason, notRun),
        )
      : { recreatedProjects: rechecked };
  const recreated = new Set<ProjectName>(invalidated?.recreatedProjects ?? []);
  const reads = recreated.size > 0 || content.environment || retrying;
  if (reads) onProgress("environment");
  const environments = reads
    ? await tryRunner(
        context,
        "environment",
        () => bound.call(() => runner.environment()),
        (reason, notRun) => failed(failures, null, reason, notRun),
      )
    : null;
  const lists = listsAgain(structural, invalidated, ledger);
  if (lists) onProgress("listing");
  const listing = lists
    ? await tryRunner(
        context,
        "testFiles",
        () => listTestFilesOf(context, bound),
        (reason, notRun) => failed(failures, null, reason, notRun),
      )
    : undefined;
  const listed = listing === undefined ? undefined : (listing?.listed ?? null);

  // Test files as the listing leaves them: the ones to re-resolve are among these.
  const exists = new Set(
    listed ? listed.map(testFileId) : [...ledger.files.values()].map((f) => f.id),
  );
  const reresolve = new Map<string, TestFileRef>();
  const pick = (refs: Iterable<TestFileRef>) => {
    for (const ref of refs) {
      const id = testFileId(ref);
      if (exists.has(id)) reresolve.set(id, ref);
    }
  };
  pick((listed ?? []).filter((ref) => !keys.index.closure(ref)));
  pick(
    [...ledger.files.values()]
      .filter((file) => recreated.has(file.ref.project) || file.blocked !== null)
      .map((file) => file.ref),
  );
  pick(content.rekeyed);
  pick(keys.runtimeUnresolved());
  pick(carried);
  // Task 001-159: a closure fetched while a touched file held other bytes may name their imports.
  // Review 0.1.767 B2: a named touch wrote nothing.
  pick(keys.index.reverse.referencing(touched.filter((p) => p.named !== true).map((p) => p.path)));
  const moved = changes.filter((c) => !keys.isDeclaredInput(c.path));
  pick(closuresToReresolve(moved, keys.index.reverse, keys.isDeclaredInput));
  // Row 021-30: the stored import graph answers where it can vouch; the host walks otherwise.
  const ask = affectedAsk(changes, content, { recreated, retrying, listed, failures });
  onProgress("affected");
  const { affected, stored } = await askAffected(context, ledger, ask, paths, () =>
    tryRunner(context, `affected (${listPaths(paths)})`, () =>
      bound.call(() => runner.affected(paths)),
    ),
  );
  pick(affected?.direct ?? []);
  pick(affected?.transitive ?? []);

  const closures = await fetchClosures(
    context,
    bound,
    [...reresolve.values()],
    failures,
    onProgress,
  );
  // Last, so an abandoned call for the bare sources costs no closure (011-25).
  const cuts = affected !== null && content.catchUp !== true;
  if (cuts) onProgress("edit-cut");
  const cut = !cuts
    ? undefined
    : await fetchEditCut(context, refsOf(ledger, listed), paths, affected, bound, closures, stored);
  return {
    revision,
    retrying,
    failures,
    environments,
    listed,
    ...(listing?.omitted === undefined ? {} : { omitted: listing.omitted }),
    direct: new Set((affected?.direct ?? []).map(testFileId)),
    ...contentFields(content),
    ...(cut === undefined ? {} : { cut }),
    reresolved: [...reresolve.values()],
    closures,
  };
}

/**
 * The closures of `refs`, `CLOSURE_CONCURRENCY` at a time (row 026-32),
 * in `refs`' order; a failed call is left out and its reason recorded in
 * `failures` in that order too, so the first failure of a project names it
 * as when they were asked one by one. Once the bound abandons a call the
 * rest fail at once with its reason (`RunnerPartBound`).
 */
async function fetchClosures(
  context: SchedulerContext,
  bound: RunnerPartBound,
  refs: readonly TestFileRef[],
  failures: Failures,
  onProgress: RefinementListener,
): Promise<RunnerClosure[]> {
  const { runner } = context;
  let done = 0;
  onProgress("closures", done, refs.length);
  const answers = await mapBounded(refs, CLOSURE_CONCURRENCY, async (ref) => {
    let failure: RecordedFailure | null = null;
    const closure = await tryRunner(
      context,
      `closure of ${ref.path}`,
      () => bound.call(() => runner.closure(ref)),
      (reason, notRun) => {
        failure = { reason, notRun };
      },
    );
    done += 1;
    onProgress("closures", done, refs.length);
    return { ref, closure, failure: failure as RecordedFailure | null };
  });
  const closures: RunnerClosure[] = [];
  for (const answer of answers) {
    if (answer === undefined) continue;
    if (answer.closure !== null) closures.push(answer.closure);
    if (answer.failure !== null)
      failed(failures, answer.ref.project, answer.failure.reason, answer.failure.notRun);
  }
  return closures;
}

/**
 * A quiet pass's look at what no watched file shows (`RunnerAdapter.recheck`,
 * task 007-26), bounded as a runner part's call: the projects it recreated,
 * which the caller refines as `fetchRunnerPart`'s `rechecked`. None when
 * the runner has no recheck or the call failed, which is a note and no
 * state: the next pass looks again.
 */
export async function recheckRunner(context: SchedulerContext): Promise<readonly ProjectName[]> {
  const recheck = context.runner.recheck?.bind(context.runner);
  if (recheck === undefined) return [];
  const result = await tryRunner(context, "recheck", () => runnerPartBound(context).call(recheck));
  return result?.recreatedProjects ?? [];
}

/**
 * The apply phase of a refinement, under the scheduler lock: environments,
 * the listing and the closures the runner phase fetched become keys, then
 * every file whose key may have moved is settled (D5 steps 2 to 4) and a
 * failed call blocks the files of its project (D5: "A runner call that fails
 * is a state, never a skip"). Untracked closure paths are hashed before
 * keying (review B2).
 *
 * Freshness, as the stability check does for tiers (`Tier.changes`): a
 * closure that names a path a revision changed while the runner phase ran
 * may describe the files before that change. It is applied, since it is the
 * newest the runner gave, and its test file is returned so the next
 * refinement, which that revision queued, resolves it again. No tier is
 * selected in between: selection waits for every queued refinement.
 *
 * `keyedAt` is the revision a refinement refines: the keys it moves are that
 * revision's edit (task 001-186). A runner-only refinement passes none.
 */
export async function applyRunnerPart(
  context: SchedulerContext,
  ledger: Ledger,
  part: RunnerPart,
  changedMeanwhile: ReadonlySet<RelativePath>,
  keyedAt?: RevisionNumber,
): Promise<TestFileRef[]> {
  const { keys } = context;
  const changed = new Set(part.revision.changes.map((c) => c.path));
  const touched = new Map<string, TestFileRef>();
  const touch = (refs: Iterable<TestFileRef>) => {
    for (const ref of refs) touched.set(testFileId(ref), ref);
  };
  const touchKeys = (keyChanges: readonly KeyChange[]) => touch(keyChanges.map((c) => c.testFile));

  // 016 D4 (O9): what other worktrees observed for module-load projects joins their keys.
  if (part.environments !== null) touchKeys(await keys.setEnvironments(part.environments));
  else touchKeys(await keys.regrowStartup());
  touchKeys(keys.regrowObserved());
  // Row 011-498: under the apply's busy retry, never inside the listing's `tryRunner`.
  if (part.omitted !== undefined && part.omitted !== null) {
    recordOmittedTestFiles(context.store, context.worktreeId, part.omitted);
  }
  if (part.listed !== undefined) applyListing(context, ledger, part.listed);

  const resolved: TestFileRef[] = [];
  for (const closure of part.closures) {
    const ref = closure.testFile;
    if (!ledger.file(ref)) continue;
    touchKeys(keys.setClosure(closure));
    resolved.push(ref);
  }
  if (part.failures.size > 0) touchKeys(keys.unverifyRuntime([...part.failures.keys()]));
  if (part.listed === null) touchKeys(keys.unverifyRuntime([null]));
  touchKeys(await keys.trackUntracked());
  // Row 015-119: a walk changed meanwhile is never stored under the key set now; its carried part is.
  const { stale, walks } = bindWalks(part, resolved, changedMeanwhile);
  storeClosures(context, resolved, walks);
  touch(part.reresolved);
  // 016 D4: read once the refresh above took another worktree's marks, over the closures applied.
  const observedDirect = observedDirectOf(keys, changed, part.direct);
  const catchUp = isCatchUpPart(context, ledger, part, changed, keyedAt);
  // Row 011-496: every revision a superseding part stands for, never a newer one that came meanwhile.
  const covered = coveredBy(part, keyedAt);
  if (catchUp && part.catchUp !== true) {
    // What another revision's edit made recent stays so (`Queue.toCatchUp`).
    for (const ref of part.recent ?? []) {
      for (const revision of covered) ledger.queue.toCatchUp(ref, revision);
    }
  }
  const options = {
    direct: new Set([...part.direct, ...observedDirect]),
    ...(keyedAt === undefined ? {} : { keyedAt }),
    ...(catchUp ? { catchUp: true } : {}),
  };
  // Row 011-495: read before the settle makes an edit's re-keyed catch-up recent.
  const wasCatchUp = catchUpIds(ledger, touched.values());
  const misses = ledger.settle(touched.values(), changed, options);
  // Review 0.1.772 B1: a superseding part's revision is its newest (`supersede`).
  const { number } = part.revision;
  quietQueued(context, ledger, misses, part.revision.changes, wasCatchUp, number);
  settleFailures(ledger, part.failures, part.retrying, changed, options);
  if (!catchUp && keyedAt !== undefined && part.cut !== undefined) {
    // The rest of a small revision's reach is catch-up (011 C4 step 4 as amended for 011-25).
    const { direct } = part;
    const { kept, reached } = editWork(context, ledger, part.cut, changed, direct, observedDirect);
    const ids = [...reached, ...(part.recent ?? []).map(testFileId)];
    demote(ledger, ids, kept, covered);
    // Its catch-up waits for quiet (011 C4 step 5 as amended 2026-10-23, row 011-153).
    quietCaughtUp(context, ledger, ids, number);
  }
  return stale;
}

/** What the runner part carries of its content part. */
function contentFields(content: ContentRekey): Pick<RunnerPart, "catchUp" | "recent" | "edits"> {
  return {
    ...(content.catchUp === true ? { catchUp: true } : {}),
    ...(content.recent === undefined ? {} : { recent: content.recent }),
    ...(content.edits === undefined ? {} : { edits: content.edits }),
  };
}

/**
 * Whether the part's revision is catch-up: the listing and the closures
 * count what the content part could not (review wave 5, B1). A superseding
 * part's revisions count each on their own, never their union (row
 * 011-396, review wave 5, B3).
 */
function isCatchUpPart(
  context: SchedulerContext,
  ledger: Ledger,
  part: RunnerPart,
  changed: ReadonlySet<RelativePath>,
  keyedAt: RevisionNumber | undefined,
): boolean {
  if (part.catchUp === true) return true;
  if (keyedAt === undefined) return false;
  const edits = part.edits ?? [{ revision: keyedAt, paths: changed, catchUp: false }];
  return edits.every((edit) => edit.catchUp || isCatchUp(context, ledger, edit.paths));
}

/**
 * The revisions whose edit the part's keys move (row 011-496): each a
 * superseding part stands for (`RunnerPart.edits`), else the one it refines.
 * Listed, never every revision up to `keyedAt`: one a newer revision's
 * content part marked meanwhile is not among them.
 */
function coveredBy(part: RunnerPart, keyedAt: RevisionNumber | undefined): RevisionNumber[] {
  if (part.edits !== undefined) return part.edits.map((edit) => edit.revision);
  return keyedAt === undefined ? [] : [keyedAt];
}

/** The test files as the runner part's listing leaves them. */
function refsOf(
  ledger: Ledger,
  listed: readonly TestFileRef[] | null | undefined,
): readonly TestFileRef[] {
  return listed ?? [...ledger.files.values()].map((file) => file.ref);
}
