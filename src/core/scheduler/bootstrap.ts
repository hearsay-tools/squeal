import { randomUUID } from "node:crypto";
import { testFileId } from "../keys/reverse-index.js";
import { type BusyRetry, retryWhileBusy } from "../store/busy.js";
import { isBusy } from "../store/connection.js";
import { type StoredClosureOf, storedClosures } from "../store/list-packages.js";
import type { CheckId } from "../types/check.js";
import type { RelativePath } from "../types/common.js";
import type { DormantListing } from "../types/dormant-listing.js";
import type { TestFileRef } from "../types/keys.js";
import { retriedWrites, type Writes } from "./busy-writes.js";
import { owedStrict, resumeOwed } from "./checkpoint-requests.js";
import { NOTHING_CHANGED, type SchedulerContext, tryRunner } from "./context.js";
import { cutAtStart } from "./edit-cut.js";
import { block, type Failures } from "./failures.js";
import { classify, durationOf, type FileState } from "./files.js";
import { catchUpDirect, handover, inheritedOf } from "./handover.js";
import { takeHeldFiles } from "./held.js";
import type { Ledger } from "./ledger.js";
import { forgetStartTouched, StartListings } from "./listing-view.js";
import { persistedNoteTexts, unlistedProjectDirs, unmatchedInputNotes } from "./notes.js";
import { listTestFilesOf, recordOmittedTestFiles } from "./omitted-test-files.js";
import { listTrust, namesStartTouched, unprovenWalks } from "./proven-walks.js";
import { priorityOf } from "./queue.js";
import { readRefined } from "./refined.js";
import { openMoves } from "./rekeyed-moves.js";
import { restoreReruns } from "./rerun.js";
import { isCatchUp, readEnvironments, resolveClosures } from "./revision.js";
import { listingGap, listsInFull } from "./runner-gate.js";
import { type RunnerPartBound, runnerPartBound } from "./runner-work-bound.js";
import { walkViews } from "./walk-view.js";

/**
 * Daemon start in a worktree: `scan`, then `baseline`, at once or, while no
 * dependencies are installed, at the install (task 001-100).
 *
 * Spec 001 D5: "On daemon start in a worktree, the baseline is a lookup (step
 * 3 for all test files) followed by a run of the misses, or lookup only, per
 * policy." ADR 0002: "compute keys from stored closure lists, look them up."
 *
 * 1. The stat cache: cached paths reconciled, other git-known files hashed.
 * 2. Environments, then every test file keyed from the stored closure list
 *    plus this worktree's declared inputs (review B1 scenario 3), or from the
 *    runner when no list is stored. Untracked closure paths are hashed first.
 * 3. Lookup. A hit is safe with another worktree's closure list only when
 *    that list is proven here (row 011-487, `listTrust`): equal contents
 *    import the same files (B1) only while every target the writing walk
 *    resolved exists here; a list not proven is walked before the lookup,
 *    as a file with no stored list is. A miss will run, so it is keyed
 *    again from this worktree's own closure and looked up once more. Under
 *    `lookup-only` the first lookup commits, with the listed counts, before
 *    that recheck, and the recheck commits again (011 C9 as amended
 *    2026-10-25, row 011-227): a file the recheck finds current is never
 *    queued for its first key. A miss is not walked again when the store
 *    holds a walk of it at the key the list gives here and the list is
 *    proven here (row 023-46, review wave-23-third B2, row 011-487,
 *    `proven-walks.ts`): that walk's closure is this one's.
 * 4. One checkpoint of kind `baseline` over the misses and the unkeyed
 *    files, run in tiers or, with `baseline.onStart: "lookup-only"` (the
 *    default, 001 D11 as amended 2026-10-23), abandoned unless empty. An
 *    unkeyed file ends it `abandoned` (D5). Whatever the policy, a miss
 *    whose row the last daemon left `queued` or `running` is queued, in the
 *    group its open re-key moves give it, and a pending re-run too
 *    (`handover`, 011 C4 as amended 2026-10-20, 011-33), and so is a miss
 *    whose key holds another worktree's unconfirmed fail, which only a
 *    local run confirms or clears (C4 step 3 as amended 2026-10-23, row
 *    011-159).
 *
 * What the last daemon of this worktree knew comes back from the store:
 * known checks and failures from `known_states`, the previous key from
 * `test_file_keys`. Test files that are gone from a successful listing are
 * forgotten and their checks retired. A failed listing keeps the previous
 * list; a failed environment or closure call blocks the project's files
 * (D5: "A runner call that fails is a state, never a skip").
 *
 * The baseline is the runner part of the revision it starts at, so its
 * commit records that revision as refined (D2 as amended). Policy `inputs`
 * entries that select nothing get a note each, unless an earlier start
 * persisted the same one (review wave 4.5, S5). Its runner calls are bounded
 * as a refinement's are (`RunnerPartBound`, task 001-259): it holds the
 * lock, at start or at the install that ends a wait, so a wedged runner
 * past the bound is noted and fails the calls, and the baseline commits.
 *
 * `scan` is step 1, which needs no runner: the `start` revision and the
 * revision the ledger starts at. It returns the paths no runner has seen
 * change, one set per revision: those of the `start` revision and of every
 * revision after the refined one (`readRefined`), which an earlier daemon
 * stored and never refined, as one that exited at a reinstall did (task
 * 001-113). The baseline queues them as edits (D5 step 4). A start that
 * resumes a rest counts the paths it hashed for the first time as its
 * `start` revision's (011 C9 as amended 2026-10-21, row 011-91).
 */
export async function scan(
  context: SchedulerContext,
  ledger: Ledger,
  resumesRest = false,
): Promise<UnseenChanges> {
  const { store, keys, worktreeId } = context;
  const latest = store.revisions.latest(worktreeId);
  const refined = readRefined(store, worktreeId) ?? latest?.number ?? 0;
  // Row 025-65, repair 2: a touch this start finds deletes the stored records naming it; row
  // 025-58: with the listings it touches, and each listed directory whose identity moved.
  const listings = new StartListings({ root: context.root, store, worktreeId, now: context.now });
  keys.listingViews = listings;
  keys.forgetTouched = (paths) => forgetStartTouched(listings, store, worktreeId, paths);
  const started = await keys.bootstrap(context.head);
  const revision = started ?? latest;
  ledger.revision =
    revision === null
      ? { number: 0, ...(await context.head()) }
      : { number: revision.number, head: revision.head, dirty: revision.dirty };
  const unseen =
    revision === null
      ? []
      : store.revisions
          .range(worktreeId, refined, revision.number)
          .map(({ changes }) => new Set(changes.map((change) => change.path)));
  if (!resumesRest || keys.seededAtStart.length === 0) return unseen;
  // The start revision is the last of the range; with none, the new files are one of their own.
  const startPaths = started === null ? [] : [...(unseen.pop() ?? [])];
  return [...unseen, new Set([...startPaths, ...keys.seededAtStart])];
}

/**
 * Steps 2 to 4: environments, listing, keys, lookup and the baseline
 * checkpoint. `unseen` holds the paths no runner saw change, by revision:
 * those `scan` returned and those revisions changed while the daemon waited
 * for an install. A miss they edited or whose closure they touch is queued
 * recent, ahead of the rest (review wave 11, S2; D5 step 4), or as catch-up
 * when every revision that reached it holds 10 keyed paths or more
 * (`isCatchUp`, 011 C4 step 4 as amended 2026-10-20, task 011-22): each
 * revision is counted on its own, never their union (review wave 5, B3).
 * Of a smaller revision's reach, what the edit cut does not keep is
 * catch-up, by the runner's `affected` for its paths (`cutAtStart`, task
 * 011-25). Under `lookup-only` only a start that resumes a rest queues
 * that reach (011 C9 as amended 2026-10-21, row 011-91).
 *
 * `live` holds the edits this daemon saw while a dormant remote owed the
 * baseline (spec 026 D14, `forgetOwed`), which would have run at the edit
 * had a runner been open: their reach is cut and queued as one revision's,
 * under `lookup-only` too, so the edit that wakes the remote runs its
 * files at once and no other file runs (row 026-95, review 0.1.708 B1).
 */
export async function baseline(
  context: SchedulerContext,
  ledger: Ledger,
  unseen: UnseenChanges = [],
  resumesRest = false,
  retry?: StartRetry,
  live?: ReadonlySet<RelativePath>,
): Promise<void> {
  const { store, keys, worktreeId, policy } = context;
  const bound = runnerPartBound(context);
  const failures: Failures = new Map();
  // Row 011-498 (spec 021 D2): each write before the last commit is tried again on a busy store.
  const writes = retriedWrites(retry, "scheduler:baseline");
  // The lookup below finds a file a heal left held as a miss (review wave 13i, B1).
  await writes("the held files", () => takeHeldFiles(store, worktreeId));
  await readEnvironments(context, failures, bound, writes);
  const listing = await tryRunner(context, "testFiles", () => listTestFilesOf(context, bound));
  const listed = listing?.listed ?? null;
  ledger.listingFailed = listed === null;
  const omitted = listing?.omitted ?? null;
  // Row 011-498: after the call, so a busy store's refusal is no failed listing.
  if (omitted !== null) {
    await writes("the listing's omitted count", () =>
      recordOmittedTestFiles(store, worktreeId, omitted),
    );
  }
  const previousKeys = new Map(
    store.testFileKeys.list(worktreeId).map((row) => [testFileId(row.testFile), row]),
  );
  const refs = listed ?? [...previousKeys.values()].map((row) => row.testFile);
  const known = knownChecks(context, ledger);
  const deferred = keepDeferred(context, ledger, listed, previousKeys.values(), known);
  const fromStore = new Set<string>();
  const unresolved: TestFileRef[] = [];
  const trust = listTrust(context);
  // Row 025-59: a stored list keys with its walk's packages where the view here proves them.
  const stored = storedOf(context);
  for (const ref of refs) {
    const file = ledger.addFile(ref);
    restore(file, known.get(file.id));
    const record = store.testFiles.get(ref);
    // Row 011-487: a stored list not proven here is walked, as a file with none is.
    const proven = record !== null && trust(ref, record.closure.paths) === null;
    if (record !== null && proven && !keys.runtimeSelected(ref)) {
      keys.setClosure(stored(record), true);
      fromStore.add(file.id);
    } else {
      if (keys.runtimeSelected(ref))
        keys.setClosure({ testFile: ref, paths: record?.closure.paths ?? [ref.path] }, true);
      unresolved.push(ref);
    }
  }
  await resolveClosures(context, unresolved, failures, bound, writes);
  if (failures.size > 0 || listed === null) {
    keys.unverifyRuntime(listed === null ? [null] : [...failures.keys()]);
    await writes("the untracked paths", () => keys.trackUntracked());
  }
  if (listed !== null) retireUnlisted(ledger, listed, previousKeys.values(), known);

  const touchedBefore = new Set(keys.startTouched);
  const runtimeRevision = await writes("the start's runtime files", () =>
    keys.reconcileRuntime(context.head),
  );
  if (runtimeRevision !== null) {
    ledger.revision = {
      number: runtimeRevision.number,
      head: runtimeRevision.head,
      dirty: runtimeRevision.dirty,
    };
    unseen.push(new Set(runtimeRevision.changes.map((change) => change.path)));
    await readEnvironments(context, failures, bound, writes);
  }
  await walkTouchedLate(context, refs, touchedBefore, fromStore, failures, bound, writes);

  const checkpointId = randomUUID();
  const heldFails = new Set<string>();
  const lookup = (files: Iterable<TestFileRef>) =>
    ledger.settle(files, NOTHING_CHANGED, { checkpointId, queueMisses: false, heldFails });
  const first = lookup(refs);
  const recheck = first.filter((file) => fromStore.has(file.id));
  const lookupOnly = policy.baseline.onStart === "lookup-only";
  // The handover reads the moves as the last daemon left them, before this ledger's first commit.
  const open = openMoves(store, worktreeId);
  // Row 011-227: the listed counts show before the recheck; the recheck commits again.
  const handedMisses = first.filter(
    (file) => (previousKeys.get(file.id)?.pending ?? null) !== null,
  );
  if (lookupOnly && recheck.length > 0) {
    await commitFirst(ledger, { refined: ledger.revision.number }, handedMisses);
  }
  await resolveClosures(context, unprovenWalks(context, recheck), failures, bound, writes);
  const misses = [
    ...first.filter((file) => !fromStore.has(file.id)),
    ...lookup(recheck.map((file) => file.ref)),
  ];

  for (const file of misses) {
    const previous = previousKeys.get(file.id)?.key ?? null;
    // `usedAt` 0 never advances last-used: reading a duration is not a lookup hit (D8).
    const results = previous === null ? [] : store.results.byKey(previous, 0);
    if (results.length === 0) {
      // No previous key, as at a new worktree's first start (row 011-154), or one stored at a
      // revision the last daemon never ran (task 004-54): no held fail, only a duration.
      file.durationMs = durationOf(store.results.newestForTestFile(file.ref));
      continue;
    }
    // A miss at its previous key is a held inherited fail (task 001-170): no result stands here yet.
    if (previous !== file.key) file.resultKey = previous;
    file.durationMs = durationOf(results);
  }
  const unkeyed = [...ledger.files.values()].filter(
    (file) => file.key === null && !deferred.has(file.id),
  );
  const owed = ledger.checkpoints.takeOwed();
  const forced = outside(owedStrict(ledger, owed), [...misses, ...unkeyed]);
  // Row 026-20 (lessons D1): with the listing failed no baseline starts: which files the suite
  // holds is not known, so neither an empty list nor a stored one reads as a completed suite.
  if (listed !== null) {
    ledger.checkpoints.start(
      checkpointId,
      "baseline",
      ledger.revision.number,
      [...misses, ...unkeyed, ...forced].map((file) => file.ref),
    );
  }
  if (lookupOnly) ledger.checkpoints.finish("abandoned");
  // Only a predecessor's queued work runs, unless the start resumes a rest (011-33, 011-91).
  const holds = lookupOnly && !resumesRest;
  const handed = handover(context, ledger, previousKeys, open);
  ledger.releasePredecessorRows();
  // What no runner saw change is its revision's edit here, catch-up from 10 keyed paths (011-22).
  const changed = new Set([
    ...unseen.flatMap((paths) => [...paths]),
    ...(live ?? []),
    ...handed.changed,
  ]);
  const reach: Reach = {
    recent: new Set(handed.first),
    catchUp: new Set(handed.catchUp),
    direct: new Set<string>(),
    catchUpPaths: new Set(handed.catchUpChanged),
  };
  const { recent, catchUp } = reach;
  const missed = new Set(misses.map((file) => file.id));
  for (const paths of unseen) await reachOf(context, ledger, paths, holds, missed, bound, reach);
  // Row 026-95: the live edits that woke a dormant remote run as any edit does, whatever the policy.
  const edited =
    live === undefined
      ? new Set<string>()
      : await reachOf(context, ledger, live, false, missed, bound, reach);
  const queued = misses.filter((file) => {
    // A predecessor's queued work is handed over whatever the policy (011 C4, task 011-33);
    // a resumed rest's reach too (011 C9, row 011-91), a live edit's (row 026-95), and a held
    // fail (row 011-159).
    const reached = resumesRest ? recent.has(file.id) || catchUp.has(file.id) : edited.has(file.id);
    return !lookupOnly || handed.pending.has(file.id) || reached || heldFails.has(file.id);
  });
  await enqueueReached(context, ledger, queued, reach, changed, bound);
  // Row 011-283 (C15): the predecessor's batches of the files queued again at the same key.
  ledger.queue.takeOver(inheritedOf(context, ledger, previousKeys));
  restoreReruns(context, ledger);
  for (const file of unkeyed) ledger.checkpoints.failed(file.ref);
  resumeOwed(ledger, owed);
  if (failures.size > 0) block(ledger, failures);
  const { number } = ledger.revision;
  await commitLast(ledger, { refined: number }, retry);
  // Row 025-65: every listed file naming a touched path was walked or is left unknown; the
  // stored records naming one went with the reconciliation that found it (`WorktreeKeys.reconcile`).
  keys.startTouched.clear();
  const persisted = persistedNoteTexts(store, worktreeId);
  const testFiles = testFilePaths(ledger);
  const unlisted = unlistedProjectDirs(context.policy, testFiles);
  for (const text of unmatchedInputNotes(
    keys.unmatchedInputs(testFiles),
    testFiles.length,
    unlisted,
  )) {
    if (!persisted.has(text)) context.note(text);
  }
}

/**
 * Row 025-65: the files of `refs` whose list in the index names a path the
 * runtime reconciliation found touched (`reconcileRuntime`, after the first
 * keying and the first walks; `earlier` holds the paths found before it)
 * are walked again before the lookup. A list the first keying took from the
 * store (`fromStore`, which they leave) and a walk that ran before the touch
 * was found (review 025-w20-r2 B1a) may each stand for other bytes. Each
 * leaves the index first, so a failed walk leaves it unkeyed, unknown; its
 * stored records went with the reconciliation (`WorktreeKeys.reconcile`).
 */
async function walkTouchedLate(
  context: SchedulerContext,
  refs: readonly TestFileRef[],
  earlier: ReadonlySet<RelativePath>,
  fromStore: Set<string>,
  failures: Failures,
  bound: RunnerPartBound,
  writes: Writes,
): Promise<void> {
  const { keys } = context;
  const late = new Set([...keys.startTouched].filter((path) => !earlier.has(path)));
  if (late.size === 0) return;
  const again = refs.filter((ref) =>
    (keys.index.closure(ref)?.paths ?? []).some((path) => late.has(path)),
  );
  for (const ref of again) {
    fromStore.delete(testFileId(ref));
    keys.removeTestFile(ref);
  }
  if (again.length > 0) await resolveClosures(context, again, failures, bound, writes);
}

/** The baseline's reach by queue: recent, catch-up, and the runner's direct readers (011-22, 011-25). */
interface Reach {
  readonly recent: Set<string>;
  readonly catchUp: Set<string>;
  readonly direct: Set<string>;
  /** What the catch-up revisions changed, for catch-up's direct class (review wave-152 B2). */
  readonly catchUpPaths: Set<RelativePath>;
}

/**
 * Queues `queued` by `reach`: recent in the first group, else catch-up as a
 * catch-up revision reached it, each in its class (`priorityOf`). A
 * catch-up file's class reads the catch-up revisions' paths as edited and
 * their direct readers (`catchUpDirect`), asked only when one is queued
 * (011 C4 step 4 as amended for row 011-492, review wave-152 B2).
 */
async function enqueueReached(
  context: SchedulerContext,
  ledger: Ledger,
  queued: readonly FileState[],
  reach: Reach,
  changed: ReadonlySet<RelativePath>,
  bound: RunnerPartBound,
): Promise<void> {
  const { recent, catchUp, direct, catchUpPaths } = reach;
  const lateOf = (file: FileState) => !recent.has(file.id) && catchUp.has(file.id);
  const late =
    catchUpPaths.size > 0 && queued.some(lateOf)
      ? {
          changed: new Set([...changed, ...catchUpPaths]),
          direct: new Set([...direct, ...(await catchUpDirect(context, catchUpPaths, bound))]),
        }
      : { changed, direct };
  for (const file of queued) {
    const inCatchUp = lateOf(file);
    const classes = inCatchUp ? late : { changed, direct };
    const priority = priorityOf(file, classes.changed, classes.direct);
    ledger.enqueue(file, priority, false, recent.has(file.id), inCatchUp);
  }
}

/**
 * One revision's reach, added to `reach`: catch-up from 10 keyed paths
 * (011-22); else a small revision keeps its namesakes and the shortest
 * direct importers (011-25), the runner asked only when the revision
 * reached a file that runs, so never while `holds`. Returns the ids reached.
 */
async function reachOf(
  context: SchedulerContext,
  ledger: Ledger,
  paths: ReadonlySet<RelativePath>,
  holds: boolean,
  missed: ReadonlySet<string>,
  bound: RunnerPartBound,
  reach: Reach,
): Promise<Set<string>> {
  const large = isCatchUp(context, ledger, paths);
  if (large) for (const path of paths) reach.catchUpPaths.add(path);
  const recentOf = ledger.recentOf(paths);
  const cut =
    holds || large || ![...recentOf].some((id) => missed.has(id))
      ? null
      : await cutAtStart(context, ledger, paths, bound);
  for (const id of cut?.direct ?? []) reach.direct.add(id);
  const reached = new Set(cut?.reached ?? recentOf);
  for (const id of reached) {
    const kept = !large && (cut === null || cut.kept === null || cut.kept.has(id));
    (kept ? reach.recent : reach.catchUp).add(id);
  }
  return reached;
}

/**
 * Spec 026 D1.2, D1.3 (row 026-05): the start of a worktree whose runner
 * keying is deferred, with no runner call. The test files are those the last
 * daemon keyed, each with its stored closure, so the key index answers
 * which files read a path; with no environment read, no file has a key, so
 * each is unknown, never current by a key from before the start. The
 * `baseline` runs at the first explicit request (D1.4), and takes the
 * files a heal left held then. The rows a predecessor left pending stay as
 * they were until that baseline hands them over (011 C4, row 011-491).
 */
export function deferredStart(context: SchedulerContext, ledger: Ledger): void {
  const { store, keys, worktreeId } = context;
  const known = knownChecks(context, ledger);
  const rows = store.testFileKeys.list(worktreeId);
  ledger.keepPredecessorRows(rows);
  const stored = storedOf(context);
  for (const row of rows) {
    const file = ledger.addFile(row.testFile);
    restore(file, known.get(file.id));
    const record = store.testFiles.get(row.testFile);
    if (record !== null) keys.setClosure(stored(record), true);
  }
  ledger.commit({ refined: ledger.revision.number });
}

/** What `dormantLookup` left owed: a held inherited failure, and the misses. */
export interface DormantLookup {
  /** A miss whose key holds another worktree's unconfirmed fail (D28.4). */
  readonly heldFail: boolean;
  /** Keyed files with no result at their key; each stays unknown. */
  readonly misses: number;
}

/**
 * Spec 026 D28.3 (row 026-67): applies the local listing of a dormant
 * worktree over the state `deferredStart` made, with no runner call: the
 * listing's environments, each listed file, its closure from the store
 * only (one with no stored closure, or one not proven here (row 011-487,
 * `listTrust`), stays unkeyed, so unknown; a
 * runtime-selected one is keyed tentatively, row 026-101), the stored
 * files of its projects it no longer holds retired (row 011-485), the
 * untracked closure paths, the runtime reconciliation (its revision keyed
 * again with the same environments), the omitted count, then one lookup. A
 * tentative key is kept only where the lookup found a stored result: a miss
 * or a conflict leaves the file unkeyed before the commit, and a held
 * failure at it still counts (D28.4). Nothing is queued, no checkpoint
 * starts, nothing is handed over; the commit, in slices, records the
 * ledger's revision as refined. Row 011-498: the omitted count is written
 * first, and a busy store's refusal of any write is thrown for the
 * listing's task to apply it all again in the same lock turn
 * (`DormantListingTask`). The baseline stays owed, the caller's to keep: the first
 * wake runs it in full and walks every closure taken from the store.
 */
export async function dormantLookup(
  context: SchedulerContext,
  ledger: Ledger,
  listing: DormantListing,
): Promise<DormantLookup> {
  const { store, keys, worktreeId } = context;
  // Row 011-498: first, before anything changes in memory; a refused apply is tried again.
  recordOmittedTestFiles(store, worktreeId, listing.omitted);
  await keys.setEnvironments(listing.environments);
  const known = knownChecks(context, ledger);
  const trust = listTrust(context);
  const stored = storedOf(context);
  for (const ref of listing.testFiles) {
    const file = ledger.addFile(ref);
    restore(file, known.get(file.id));
    const record = store.testFiles.get(ref);
    if (record === null) continue;
    // Row 011-487: a list not proven here leaves the file unkeyed, unknown until the wake walks
    // it; the list `deferredStart` set is keyed by the environments above, so it leaves the index.
    if (trust(ref, record.closure.paths) !== null) {
      keys.removeTestFile(ref);
      continue;
    }
    const closure = stored(record);
    // Row 026-101: a runtime-selected file is keyed tentatively, kept below only on a hit.
    if (keys.runtimeSelected(ref)) keys.keyTentatively(closure);
    else keys.setClosure(closure, true);
  }
  retireUnlistedOf(ledger, listing, known);
  await keys.trackUntracked();
  const runtimeRevision = await keys.reconcileRuntime(context.head);
  if (runtimeRevision !== null) {
    ledger.revision = {
      number: runtimeRevision.number,
      head: runtimeRevision.head,
      dirty: runtimeRevision.dirty,
    };
    await keys.setEnvironments(listing.environments);
  }
  // Review 025-w20 B2: a touch the runtime reconciliation found unkeys a list keyed above.
  unkeyTouched(keys, listing.testFiles);
  const heldFails = new Set<string>();
  const misses = ledger.settle(listing.testFiles, NOTHING_CHANGED, {
    queueMisses: false,
    heldFails,
  });
  // Row 026-101: a tentative key the lookup found no result at is dropped before the commit,
  // and the ledger takes the file unkeyed; it is no miss, as before the row.
  const back = keys.settleTentative((ref) => {
    const file = ledger.file(ref);
    return file !== undefined && classify(file) === "current";
  });
  ledger.settle(back, NOTHING_CHANGED, { queueMisses: false });
  const unkeyed = new Set(back.map(testFileId));
  // In slices, as the baseline's (row 025-10). Row 011-498: a busy store's refusal is thrown, and
  // the listing's task applies it again in the same lock turn; what no slice wrote stays owed (011-126).
  await ledger.commitInSlices({ refined: ledger.revision.number });
  return {
    heldFail: heldFails.size > 0,
    misses: misses.filter((file) => !unkeyed.has(file.id)).length,
  };
}

/**
 * Row 025-65 (review 025-w20 B2): of `refs`, those whose list in the index
 * names a path this start found touched (`namesStartTouched`, as
 * `walkTouchedLate` asks it) leave the index, runtime-selected or not, so
 * the lookup leaves them unknown and the wake walks them. The runtime
 * reconciliation finds a touch after the first keying took the list.
 */
function unkeyTouched(keys: SchedulerContext["keys"], refs: readonly TestFileRef[]): void {
  if (keys.startTouched.size === 0) return;
  for (const ref of refs) {
    if (namesStartTouched(keys, keys.index.closure(ref)?.paths ?? [])) keys.removeTestFile(ref);
  }
}

/**
 * Review 0.1.616-r2 N1 (row 026-17): the stored files a deferred runner not
 * listed yet left out of `listed` (`listsInFull`), each kept as
 * `deferredStart` keeps it: its stored closure and known checks, and no key
 * until that runner reads its environment, so it is unknown, never current
 * by a key from before the start, and it neither runs nor counts as
 * unkeyed. The runner's first listing, at an explicit request, retires the
 * ones that are gone (D1.3, D1.4). Returns their ids.
 */
function keepDeferred(
  context: SchedulerContext,
  ledger: Ledger,
  listed: readonly TestFileRef[] | null,
  rows: Iterable<{ readonly testFile: TestFileRef }>,
  known: ReadonlyMap<string, Known>,
): Set<string> {
  const kept = new Set<string>();
  if (listed === null || listingGap(listed) === null) return kept;
  const ids = new Set(listed.map(testFileId));
  const stored = storedOf(context);
  for (const { testFile } of rows) {
    if (ids.has(testFileId(testFile)) || listsInFull(listed, testFile)) continue;
    const file = ledger.addFile(testFile);
    restore(file, known.get(file.id));
    const record = context.store.testFiles.get(testFile);
    if (record !== null) context.keys.setClosure(stored(record), true);
    kept.add(file.id);
  }
  return kept;
}

/**
 * Issues 117 and 348 (row 011-485): the files a successful `listed` holds
 * no more, of a project it holds in full (`listsInFull`), are gone: each
 * the last daemon keyed (`rows`) and each the ledger holds already, as
 * `deferredStart` and `dormantLookup` left them for a woken baseline, is
 * forgotten and its known checks retired (`Ledger.removeFile`), so a moved
 * or deleted file is never queued at the wake and no `PASS -> FAIL` stands
 * on it.
 */
function retireUnlisted(
  ledger: Ledger,
  listed: readonly TestFileRef[],
  rows: Iterable<{ readonly testFile: TestFileRef }>,
  known: ReadonlyMap<string, Known>,
): void {
  const ids = new Set(listed.map(testFileId));
  const refs = new Map<string, TestFileRef>();
  for (const { testFile } of rows) refs.set(testFileId(testFile), testFile);
  for (const file of ledger.files.values()) refs.set(file.id, file.ref);
  for (const [id, ref] of refs) {
    if (ids.has(id) || !listsInFull(listed, ref)) continue;
    retire(ledger, ref, known);
  }
}

/**
 * Row 011-485: a file of the dormant listing's projects that the listing
 * no longer holds is gone, as `retireUnlisted` finds it at a baseline; a
 * file of a project with no environment there is kept for the wake.
 */
function retireUnlistedOf(
  ledger: Ledger,
  listing: DormantListing,
  known: ReadonlyMap<string, Known>,
): void {
  const projects = new Set(listing.environments.map((environment) => environment.project));
  const ids = new Set(listing.testFiles.map(testFileId));
  for (const file of [...ledger.files.values()]) {
    if (ids.has(file.id) || !projects.has(file.ref.project)) continue;
    retire(ledger, file.ref, known);
  }
}

/** Forgets `ref` with every check the sink holds of it (`Ledger.removeFile`). */
function retire(ledger: Ledger, ref: TestFileRef, known: ReadonlyMap<string, Known>): void {
  const file = ledger.file(ref) ?? ledger.addFile(ref);
  if (file.checks.length === 0) restore(file, known.get(file.id));
  ledger.removeFile(file);
}

/**
 * Row 011-227: commits the first lookup before the recheck. A busy store
 * gives up before writing anything and the ledger owes it all
 * again (row 011-126), so the baseline's last commit writes it. The misses
 * the last daemon left queued or running, `handed`, are written `queued`
 * (review 0.1.329 B2): a start that dies in the recheck leaves them owed to
 * the next one's handover, as its own rows were. Nothing queues them here,
 * so a recheck hit never runs at its first key; each row is written again
 * at the last commit, with the phase the handover gives it. Row 025-10: in
 * slices (`Ledger.commitInSlices`), so a large worktree's first commit
 * leaves the store's write lock free between them.
 */
async function commitFirst(
  ledger: Ledger,
  options: CommitOptions,
  handed: readonly FileState[],
): Promise<void> {
  const phases = handed.map((file) => file.phase);
  for (const file of handed) {
    file.phase = "queued";
    ledger.touch(file);
  }
  try {
    await ledger.commitInSlices(options);
  } catch (error) {
    if (!isBusy(error)) throw error;
  } finally {
    for (const [i, file] of handed.entries()) {
      file.phase = phases[i] ?? null;
      ledger.touch(file);
    }
  }
}

/**
 * How the baseline's last commit is tried again on a busy store (spec 021
 * D2): each try waits at most `sliceMs`, so the start's long wait never
 * holds the event loop, and the wait is told to `waits`. Absent: one wait.
 */
export type StartRetry = Pick<BusyRetry, "sliceMs" | "waits" | "stopped">;

/**
 * The baseline's last commit, in slices (row 025-10, `Ledger.commitInSlices`).
 * A busy store refuses a slice before it writes, so with `retry` each is
 * tried again until it lands or the scheduler closes (spec 021 D2); what
 * no slice wrote is owed again then (row 011-126).
 */
async function commitLast(
  ledger: Ledger,
  options: CommitOptions,
  retry: StartRetry | undefined,
): Promise<void> {
  if (retry === undefined) return ledger.commitInSlices(options);
  await ledger.commitInSlices(options, (write) =>
    retryWhileBusy(async () => write(), {
      ...retry,
      key: "scheduler:baseline",
      what: "the start's lookup",
    }),
  );
}

type CommitOptions = Parameters<Ledger["commitInSlices"]>[0];

/** `files` without those in `others`. */
function outside(files: readonly FileState[], others: readonly FileState[]): FileState[] {
  const elsewhere = new Set(others.map((file) => file.id));
  return files.filter((file) => !elsewhere.has(file.id));
}

function testFilePaths(ledger: Ledger): string[] {
  return [...ledger.files.values()].map((file) => file.ref.path);
}

interface Known {
  readonly checks: CheckId[];
  failing: boolean;
}

/** Checks the sink holds for this worktree, by test file. */
function knownChecks(context: SchedulerContext, ledger: Ledger): Map<string, Known> {
  const byFile = new Map<string, Known>();
  const states = context.store.knownStates.list(context.worktreeId);
  ledger.setups.restore(states);
  for (const state of states) {
    const id = testFileId({ project: state.check.project, path: state.check.testPath });
    let known = byFile.get(id);
    if (!known) {
      known = { checks: [], failing: false };
      byFile.set(id, known);
    }
    known.checks.push(state.check);
    known.failing ||= state.outcome === "fail";
  }
  return byFile;
}

function restore(file: FileState, known: Known | undefined): void {
  if (!known) return;
  file.checks = [...known.checks];
  file.failing = known.failing;
}

/**
 * The paths no runner saw change, one set per revision (`scan`): the
 * catch-up threshold is a revision's (011 C4 step 4, review wave 5, B3).
 */
export type UnseenChanges = ReadonlySet<RelativePath>[];

/**
 * Row 025-59 R2 (review 025-w17 B1): the stored closures of every start path
 * (`baseline`, `deferredStart`, `keepDeferred`, `dormantLookup`): a list's
 * packages only where this worktree's view of it, as it stands now, is the
 * view its walk stored them with (`list-packages.ts`), and (row 025-65)
 * never for a list that names a path this start found touched
 * (`namesStartTouched`).
 */
function storedOf(context: SchedulerContext): StoredClosureOf {
  const views = walkViews(context);
  // Row 025-65: a list naming a path this start found touched has no view its packages could match.
  return storedClosures(context.store, (ref, list) =>
    namesStartTouched(context.keys, list) ? undefined : views(ref, list),
  );
}
