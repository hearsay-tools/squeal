import { setTimeout as sleep } from "node:timers/promises";
import { acknowledgeLint, type LintNewsRead, readLintNews } from "../lint/surface/deliver.js";
import type { LintStoreSource } from "../lint/surface/source.js";
import { once } from "../presence/once.js";
import { toldOf } from "../presence/views.js";
import { baselineFindings } from "../state/baseline.js";
import { splitByValidity } from "../status/checks.js";
import { importSourceOf } from "../store/imports.js";
import { type ChangeMarker, changeMarker } from "../store/store.js";
import { relevantStates } from "../store/view-seed.js";
import type { CodeNews } from "../types/code-delivery.js";
import {
  type AbsolutePath,
  type EpochMs,
  PAYLOAD_SCHEMA_VERSION,
  type RevisionNumber,
} from "../types/common.js";
import type {
  Consumer,
  Delta,
  DeltaEntry,
  EndTurnOptions,
  HarnessDelivery,
  RegisterOptions,
  ToolBoundaryOptions,
  TurnState,
  ViewEntry,
} from "../types/delivery.js";
import type { LintNews } from "../types/lint-delivery.js";
import type { KnownState } from "../types/state.js";
import type { StatusBuilder } from "../types/status.js";
import type { Store } from "../types/store.js";
import {
  type HarnessProcess,
  HOOK_TIMEOUT_MS,
  type TestFileKeyRecord,
} from "../types/store-records.js";
import { annotate } from "./attribution.js";
import { loaderCounts } from "./closure.js";
import { tellCode } from "./code-deliver.js";
import { codeSeenUpTo } from "./code-since.js";
import type { CodeSource } from "./code-source.js";
import { commitNews, tellCommit } from "./commit-told.js";
import { payCounts } from "./counts-owed.js";
import { type DeltaPlan, isBaselineEntry, planDelta, restrictPlan } from "./delta.js";
import { type Boundary, type EditNotes, editNotes, editTold, tellEdits } from "./edits.js";
import { drop } from "./expiry.js";
import { showsOwnCount } from "./header.js";
import { holdFree } from "./held-connection.js";
import { holdChanges, holdsChange, tellHolds } from "./hold-told.js";
import { markLeaving } from "./leaving.js";
import {
  livenessChange,
  readLiveHeader,
  tellLiveness,
  tellRevision,
  toldLiveness,
  toldRevision,
  withTold,
} from "./liveness.js";
import { carriesEditResult } from "./own-count.js";
import { ownEditUnknown } from "./own-edit.js";
import { type Prepare, startHold } from "./prepared.js";
import { registerNow } from "./register.js";
import { oweRegistration } from "./registration-owed.js";
import { changedGroups, slowTierChanged, tellGroupTiers, tellSlowTier } from "./slow-told.js";
import { toldAtStop } from "./stop-news.js";
import {
  currentKeys,
  endTurn,
  owedScope,
  promptTurn,
  readTurn,
  startTurn,
  trimmed,
  waitedFor,
  writeTurn,
} from "./turn.js";
import { markedView, markedWrites, trustedMark } from "./view-mark.js";

export interface DeliveryOptions {
  /** Builds `status()`; task 001-22 owns the implementation. */
  readonly status: StatusBuilder;
  /** Clock for view and consumer times. Default `Date.now`. */
  readonly now?: () => EpochMs;
  /** How often `waitForDelta` re-reads the store. Default `DEFAULT_POLL_INTERVAL_MS`. */
  readonly pollIntervalMs?: number;
  /**
   * The harness process registering, asked once per registration and
   * recorded with it (lessons, defect 24); `null` records none. Default: none.
   */
  readonly harnessProcess?: () => HarnessProcess | null;
  /**
   * The registering hook's Squeal version, recorded with each registration
   * (task 001-130); `null` records none. Default: none.
   */
  readonly squealVersion?: string | null;
  /** Spec 015 D6: the code store, read while `complexity.enabled` holds. Default: none, so no code part. */
  readonly code?: CodeSource;
  /** Spec 017 D8: the lint store, read while `lint.enabled` holds. Default: none, so no lint part. */
  readonly lint?: LintStoreSource;
  /**
   * Row 011-288: a report's transaction stays open on this connection, its
   * report left to `reports` for the hook to commit after the hand-off.
   * Default: none, so every delivery commits before it returns.
   */
  readonly prepare?: Prepare;
  /**
   * Row 011-312: the worktree's root, where a registration reads the commit
   * `HEAD` names (`registrationHead`). Default: none, so it records none.
   */
  readonly root?: AbsolutePath;
  /**
   * Row 005-108: the worktree's git common dir, where the lock of a worktree
   * with no row yet is found, so a daemon in its start is told as starting.
   * Default: none, so such a worktree reads no start.
   */
  readonly commonDir?: AbsolutePath;
}

/**
 * Four polls a second keep an idle wake-up prompt; a poll that finds the
 * store unchanged reads only its change marker (task 001-178).
 */
export const DEFAULT_POLL_INTERVAL_MS = 250;

interface DeliverOptions {
  readonly heardFrom: boolean;
  readonly keep?: ((entry: DeltaEntry) => boolean) | null;
  readonly liveness?: boolean;
  readonly idle?: boolean;
  readonly stop?: boolean;
  /** Deliver only while the worktree's latest revision is this one (`ToolBoundaryOptions`). */
  readonly atRevision?: RevisionNumber;
  /** A tool boundary that is not a Stop: where late and caught up are said (row 005-97). */
  readonly boundary?: boolean;
}

interface Selection {
  readonly only: ((entry: DeltaEntry) => boolean) | null;
  readonly trim: TurnState | null;
}

const sameMarker = (a: ChangeMarker, b: ChangeMarker) => a.others === b.others && a.own === b.own;

/** Row 015-27: the known failures as status counts them, the `current` ones (011 C6). */
const currentFailures = (states: readonly KnownState[]) =>
  splitByValidity(states.filter((s) => s.outcome === "fail")).current.length;

/** Spec 015 D6, 017 D8: a delta's code and lint parts, with the known failures beside either. */
function sideParts(
  code: CodeNews | null,
  lint: LintNews | null,
  states: readonly KnownState[],
): Pick<Delta, "code" | "lint" | "knownFailures"> {
  if (code === null && lint === null) return {};
  return {
    ...(code === null ? {} : { code }),
    ...(lint === null ? {} : { lint }),
    knownFailures: currentFailures(states),
  };
}

/**
 * Spec 017 D8 (wave 2, rule 2): writes the lint news a delivery read once
 * the delivery committed, never before, so a delivery that fails after its
 * read leaves the news to the next one.
 */
function acknowledged(
  source: LintStoreSource | undefined,
  consumer: Consumer,
  read: LintNewsRead | null,
): void {
  if (read?.ack != null) acknowledgeLint(source, consumer, read.ack);
}

/**
 * Spec 024 D2: the states a delivery plans on, and every state, read once when needed. A
 * consumer with a trusted mark plans on those it can be told (`relevantStates`); every state is
 * read only for the live header and the annotation, so a silent boundary never reads it. The
 * waiter (`idle`) trims its turn state by every state.
 */
function deliveryStates(
  store: Store,
  consumer: Consumer,
  idle: boolean,
): { readonly states: readonly KnownState[]; readonly all: () => readonly KnownState[] } {
  const all = once(() => store.knownStates.list(consumer.worktreeId));
  const mark = idle ? null : trustedMark(store, consumer);
  return { states: mark === null ? all() : relevantStates(store, consumer, mark.mark), all };
}

const isEmpty = (plan: DeltaPlan) =>
  plan.entries.length === 0 && plan.writes.length === 0 && plan.removals.length === 0;

/**
 * The store-backed `HarnessDelivery` (spec 001 D6, D9). Hooks and the daemon
 * can both use it: it needs only the store.
 *
 * A consumer that is not registered (never, unregistered or expired) gets
 * `null` from `onToolBoundary` and `waitForDelta` and no view is written:
 * only `register` seeds a view, so failures that exist before it are never
 * delivered as transitions.
 */
export function createDelivery(store: Store, options: DeliveryOptions): HarnessDelivery {
  const now = options.now ?? Date.now;
  const pollIntervalMs = options.pollIntervalMs ?? DEFAULT_POLL_INTERVAL_MS;

  function plan(
    consumer: Consumer,
    states: readonly KnownState[],
    toldAt: EpochMs,
    keep: ((entry: DeltaEntry) => boolean) | null,
    view: readonly ViewEntry[] = store.views.list(consumer),
  ): DeltaPlan {
    const revision = store.revisions.latest(consumer.worktreeId)?.number ?? 0;
    const full = planDelta({
      // Row 005-106: a state with no entry born before the registration's mark was a told pass.
      view: markedView(store, consumer, view, states),
      states,
      isBaselineFinding: baselineFindings(store, consumer.worktreeId),
      toldAt,
      rootOf: (id) => store.worktrees.get(id)?.root ?? null,
      sourceOf: importSourceOf(store),
      revision,
      history: (check) => store.transitions.history(consumer.worktreeId, check),
      ownEdit: ownEditUnknown(store, consumer, revision),
    });
    return keep === null ? full : restrictPlan(full, keep);
  }

  /**
   * Reads the delta, writes the view and returns the delta, in one
   * transaction. `heardFrom` records the consumer as seen even when nothing
   * is delivered; a waiter's empty polls do not count. `keep` limits the
   * delivery to the entries it accepts (`peek`). `liveness` includes a
   * change of daemon liveness: tool boundaries only, since a peek is for
   * regressions and waking an idle agent to say the daemon stopped helps no
   * one (review wave 3, S2). `idle` is the waiter's (task 001-85): nothing
   * unless the consumer is idle, only entries it waited for, and a delivery
   * starts a turn, since it wakes the agent. A consumer heard from is in a
   * turn, delivered to or not (task 001-89, review wave 10 S2): a tool call
   * corrects an idle state a Stop that was not the last word, or a failed
   * UserPromptSubmit, left behind. A liveness or idle delivery also says
   * what the consumer's edits did (`editNotes`, tasks 001-223 and 001-224);
   * the 001-224 line delivers on its own at a liveness delivery that is not
   * a `stop`, and rides on the waiter's news. At a `stop`, a liveness or hold
   * change is told only beside a transition or when one names an action
   * (`toldAtStop`, row 011-215); else the next boundary tells it.
   */
  function deliver(
    consumer: Consumer,
    {
      heardFrom,
      keep = null,
      liveness = false,
      idle = false,
      stop = false,
      atRevision,
      boundary = false,
    }: DeliverOptions,
  ): Delta | null {
    /** What to deliver, and for the waiter the turn state trimmed of what is no longer owed. */
    const select = (
      states: readonly KnownState[],
      keys: readonly TestFileKeyRecord[] | null = null,
    ): Selection | "silent" => {
      if (!idle) return { only: keep, trim: null };
      const turn = readTurn(store, consumer);
      if (turn.turn !== "idle") return "silent";
      keys ??= store.testFileKeys.list(consumer.worktreeId);
      const current = currentKeys(keys);
      return {
        only: (entry) => waitedFor(turn, entry, current),
        trim: trimmed(turn, states, keys),
      };
    };
    if (!heardFrom) {
      // Read-only first: an idle waiter takes no write lock until there is something to write.
      if (store.consumers.get(consumer) === null) return null;
      const scope = idle ? owedScope(store, consumer) : null;
      if (scope === "nothing") return null;
      const states = scope?.states ?? store.knownStates.list(consumer.worktreeId);
      const selection = select(states, scope?.keys);
      if (selection === "silent") return null;
      const quiet =
        !liveness ||
        (livenessChange(store, consumer, now(), options.commonDir) === null &&
          holdsChange(store, consumer, now()) === null);
      const empty = isEmpty(plan(consumer, states, now(), selection.only, scope?.view));
      if (quiet && empty && selection.trim === null) return null;
    }
    // Spec 017 D8: lint news is read in the transaction and acknowledged once it commits.
    const lintRead: { read: LintNewsRead | null } = { read: null };
    // Row 011-288: with `prepare`, a report's transaction stays open until its hand-off.
    const hold = startHold(options.prepare);
    const delta = store.transaction((): Delta | null => {
      if (store.consumers.get(consumer) === null) return null;
      if (!atLatest(consumer, atRevision)) return null;
      if (heardFrom && readTurn(store, consumer).turn === "idle") startTurn(store, consumer);
      // Task 001-416: a consumer heard from after its SubagentStop marked it leaving goes on.
      if (heardFrom && !stop) markLeaving(store, consumer, null);
      const at = now();
      const { states, all } = deliveryStates(store, consumer, idle);
      const selection = select(states);
      if (selection === "silent") return null;
      const view = store.views.list(consumer);
      const delta = plan(consumer, states, at, selection.only, view);
      store.views.removeMany(consumer, delta.removals);
      // Row 005-113: the never-told passes are seeded as a registration's: the mark, no rows.
      store.views.writeMany(
        consumer,
        markedWrites(store, consumer, { view, at, restricted: selection.only !== null }, delta),
      );
      // Row 011-73 (C8 as amended 2026-10-21): a hold's start and end, told as liveness is.
      // Row 011-215: at Stop both wait for the next boundary, unless beside a transition or an action.
      const { live: changed, held: holds } = toldAtStop(
        { stop, transitions: delta.entries.length > 0 },
        {
          live: liveness ? livenessChange(store, consumer, at, options.commonDir) : null,
          held: liveness ? holdsChange(store, consumer, at) : null,
        },
      );
      if (changed !== null) tellLiveness(store, consumer, toldOf(changed));
      if (holds !== null) tellHolds(store, consumer, holds.now);
      const tests = delta.entries.length > 0 || changed !== null || holds !== null;
      const seen = () => codeSeenUpTo(store, consumer);
      // Spec 017 D8 "At Stop" (row 017-23): lint changes at every tool boundary and at Stop by
      // themselves, as test changes are. Read only; acknowledged once the delivery commits.
      lintRead.read = liveness ? readLintNews(options.lint, consumer, at, seen) : null;
      const lint = lintRead.read?.news ?? null;
      // Spec 015 D6, D7: code changes at tool boundaries; a Stop tells them only beside other news,
      // a test's or, since row 017-23, lint's. Row 015-27: test news, the waiter's too, counts the
      // functions told over.
      const changes = liveness && (tests || lint !== null || !stop);
      const code = tellCode(options.code, consumer, at, seen, {
        changes,
        toldOver: delta.entries.length > 0,
        // Row 015-65: an `untested` line's loaders, read from the closures only when one is told.
        loaders: () => loaderCounts(store, consumer.worktreeId),
        holds: hold.code,
      });
      // Row 019-16 (spec 019 D5 step 3): a commit report not yet told is news at a tool boundary,
      // and since row 019-38 (lessons Round 2 P8) at Stop too: once, with its hold or as news.
      const commit = liveness ? commitNews(store, consumer) : undefined;
      const news = tests || code !== null || lint !== null || commit !== undefined;
      // Row 005-97: the live header is read once, and only when late may be said or news goes out.
      const live = once(() =>
        withTold(
          readLiveHeader(store, consumer.worktreeId, at, {
            commonDir: options.commonDir,
            states: all(),
            since: toldRevision(store, consumer),
          }),
          toldLiveness(store, consumer),
          at,
        ),
      );
      const notes = ownNotes(store, consumer, states, {
        liveness,
        idle,
        news,
        boundary: boundary ? { at, header: live } : null,
      });
      // Row 005-97: late and caught up deliver by themselves; a new failure ends a late state.
      const told = editTold(notes, delta.entries, liveness && !stop);
      const delivered = news || told.speaks;
      if (heardFrom || delivered) store.consumers.touch(consumer, at, delivered);
      if (!delivered) {
        if (selection.trim !== null) writeTurn(store, consumer, selection.trim);
        return null;
      }
      if (idle) startTurn(store, consumer);
      tellRevision(store, consumer, live().revision);
      const { entries, header, stillFailing } = annotate(
        store,
        consumer,
        delta.entries,
        live(),
        all(),
      );
      // Task 001-407: a change delivery shows the slow-tier line when it changed; Stop always does.
      const slowChanged = slowTierChanged(store, consumer, header.slowTier);
      if (stop || slowChanged) tellSlowTier(store, consumer, header.slowTier);
      // Row 019-16 (spec 019 D6): the groups' lines follow the slow-tier line's rule.
      const groupsChanged = changedGroups(store, consumer, header.groupTiers);
      if (stop || groupsChanged.length > 0) tellGroupTiers(store, consumer, header.groupTiers);
      if (commit !== undefined) tellCommit(store, consumer, commit);
      // Row 011-205: once, the counts a consumer that registered before the listing is owed.
      const countsOwed = payCounts(store, consumer, header);
      tellEdits(store, consumer, notes, {
        shown: showsOwnCount(header, stop ? "full" : "news", countsOwed),
        failed: told.failed,
      });
      const sawEdit =
        notes === null ||
        carriesEditResult(
          notes,
          entries.map((e) => e.check),
          header,
        )
          ? undefined
          : notes.sawEdit;
      const label =
        delta.entries.length > 0 && delta.entries.every(isBaselineEntry)
          ? "baseline"
          : "transitions";
      return {
        schemaVersion: PAYLOAD_SCHEMA_VERSION,
        consumer,
        header,
        label,
        entries,
        stillFailing,
        ...(changed === null ? {} : { liveness: changed }),
        ...(holds === null ? {} : { holds: holdChanges(holds, header) }),
        ...(slowChanged ? { slowTierChanged: true as const } : {}),
        ...(groupsChanged.length > 0 ? { groupTiersChanged: groupsChanged } : {}),
        ...(commit === undefined ? {} : { commitChanged: true as const }),
        ...countsOwed,
        // Row 005-93 (c): the news header counts the consumer's own test files; row 005-97: late.
        ...told.parts(sawEdit),
        ...sideParts(code, lint, states),
      };
    });
    return hold.settle(delta, () => acknowledged(options.lint, consumer, lintRead.read));
  }

  /** Per consumer, the store as the waiter's last empty poll left it (task 001-178). */
  const quietAt = new Map<string, ChangeMarker>();

  /**
   * The waiter's poll: `deliver` lists every known state, 15,000 on a large
   * worktree, so a poll that finds the store as the last empty one left it
   * returns `null` without it (task 001-178). The marker is read before
   * `deliver`, so a commit during it is seen next poll; after an empty one
   * that wrote, the marker moved by its own write is kept unless another
   * connection committed meanwhile.
   */
  /** Whether `atRevision`, when given, is the worktree's latest revision. Inside a transaction. */
  function atLatest(consumer: Consumer, atRevision: RevisionNumber | undefined): boolean {
    if (atRevision === undefined) return true;
    return (store.revisions.latest(consumer.worktreeId)?.number ?? 0) === atRevision;
  }

  function deliverIdle(consumer: Consumer): Delta | null {
    const key = JSON.stringify([consumer.worktreeId, consumer.sessionId, consumer.agentId]);
    const before = changeMarker(store);
    const last = quietAt.get(key);
    if (before !== null && last !== undefined && sameMarker(before, last)) return null;
    const delta = deliver(consumer, { heardFrom: false, idle: true });
    quietAt.delete(key);
    if (delta !== null || before === null) return delta;
    const after = changeMarker(store);
    quietAt.set(key, after !== null && after.others === before.others ? after : before);
    return null;
  }

  /**
   * Row 011-288: a delivery of this thread holding the store (the Pi
   * worker's overlapping requests) is waited for, at most a hook's budget,
   * so this one never blocks the thread on its lock; `null` when none holds.
   */
  const free = () => holdFree(options.prepare?.connection, HOOK_TIMEOUT_MS);

  /**
   * Spec 021 D15 (row 021-16): one method's work, whose writes go to the
   * serving daemon under the worktree's write lease and are written before
   * it resolves (`Prepare.unit`); a delivery that tells keeps the lease
   * until its hand-off. Each waits first for a hold of this thread (`free`).
   * With none to wait for, `work` runs synchronously, so a unit whose last
   * write is a plain transaction sends it with the lease's release (spec 024
   * D2, `SendingConnection.unit`).
   */
  const unit = <T>(work: () => T): Promise<T> => {
    const freed = (): T | Promise<T> => {
      const wait = free();
      return wait === null ? work() : wait.then(work);
    };
    if (options.prepare?.unit !== undefined) return options.prepare.unit(freed);
    try {
      return Promise.resolve(freed());
    } catch (error) {
      return Promise.reject(error);
    }
  };

  return {
    register: (consumer, registerOptions: RegisterOptions = {}) =>
      unit(() => registerNow(store, options, now, consumer, registerOptions)),

    registrationSent: (consumer) =>
      unit(() => {
        const hold = startHold(options.prepare);
        store.transaction(() => oweRegistration(store, consumer, null));
        hold.settle(consumer, () => {});
      }),

    unregister: (consumer) => unit(() => store.transaction(() => drop(store, consumer, now()))),

    onToolBoundary: (consumer, { stop = false, atRevision }: ToolBoundaryOptions = {}) =>
      unit(() =>
        deliver(consumer, {
          heardFrom: true,
          liveness: true,
          stop,
          boundary: !stop,
          ...(atRevision === undefined ? {} : { atRevision }),
        }),
      ),

    peek: (consumer, { kinds }) => {
      const only = new Set(kinds);
      return unit(() => deliver(consumer, { heardFrom: true, keep: (e) => only.has(e.kind) }));
    },

    startTurn: (consumer) =>
      unit(() => {
        // Spec 019 D4 step 3 (row 019-14): a prompt starts the turn Stop's holds count in.
        promptTurn(store, consumer);
        return deliver(consumer, { heardFrom: true, liveness: true });
      }),

    endTurn: (consumer, { atRevision, handoff = false, waitFor }: EndTurnOptions = {}) =>
      unit(() =>
        store.transaction(() => {
          if (store.consumers.get(consumer) === null) return true;
          if (!atLatest(consumer, atRevision)) return false;
          const states = store.knownStates.list(consumer.worktreeId);
          if (waitFor === "pending") {
            endTurn(store, consumer, states, [], handoff ? now() : null);
            return true;
          }
          const at = now();
          endTurn(
            store,
            consumer,
            states,
            plan(consumer, states, at, null).entries,
            handoff ? at : null,
          );
          return true;
        }),
      ),

    waitForDelta: async (consumer, { timeoutMs, signal }) => {
      const deadline = performance.now() + timeoutMs;
      for (;;) {
        if (signal?.aborted) return null;
        const delta = await unit(() => deliverIdle(consumer));
        if (delta !== null) return delta;
        const left = deadline - performance.now();
        if (left <= 0) return null;
        try {
          await sleep(Math.min(pollIntervalMs, left), undefined, signal ? { signal } : {});
        } catch (error) {
          if (signal?.aborted) return null;
          throw error;
        }
      }
    },

    status: async (worktreeId) => options.status.build(worktreeId),
  };
}

/**
 * The notes on the consumer's own edits for a delivery. Review 0.1.534 B2: a peek (neither a
 * boundary's nor the waiter's delivery) counts the consumer's own files in its news header too,
 * and says no first-edit line.
 */
function ownNotes(
  store: Store,
  consumer: Consumer,
  states: readonly KnownState[],
  {
    liveness,
    idle,
    news,
    boundary,
  }: { liveness: boolean; idle: boolean; news: boolean; boundary: Boundary | null },
): EditNotes | null {
  if (!liveness && !news) return null;
  return editNotes(store, consumer, states, news, { countOnly: !liveness && !idle, boundary });
}
