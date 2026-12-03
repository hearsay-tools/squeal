import type { CodeBound } from "../../delivery/code-delta.js";
import type { EpochMs, RelativePath } from "../../types/common.js";
import type { Consumer } from "../../types/delivery.js";
import type { LintCheckId, LintKnownState, LintViewEntry } from "../../types/lint.js";
import {
  LINT_LISTED_MAX,
  type LintNews,
  type LintNewsEntry,
  type LintReasons,
  type LintRegistration,
  type LintSummary,
} from "../../types/lint-delivery.js";
import { type LintKeying, readKeying } from "../pass/records.js";
import type { LintStore } from "../store/types.js";
import { candidatesOf, fromId, type LintPlan, planLintNews } from "./news.js";
import {
  countsOf,
  findingsOf,
  keyingLinted,
  noticesOf,
  progressOf,
  reasonsOf,
} from "./snapshot.js";
import { forAck, type LintStoreSource, readOrNull, withLint } from "./source.js";
import {
  forgetTold,
  type LintToldMark,
  lintCheckName,
  lintCheckOf,
  NO_MARK,
  readTold,
  sameMark,
  writeTold,
} from "./told.js";

/*
 * Spec 017 D8, after 015's `code-deliver.ts`: the registration seeds the
 * consumer's lint view by count, and each delivery tells what changed since,
 * read and acknowledged in the lint store. A first or config keying is one
 * summary once its files are linted, and the view is seeded again by count.
 */

/**
 * What a read leaves to acknowledge: the view and mark as the read saw
 * them, and the mark it read. It is written only while that mark is still
 * the consumer's, so an older read acknowledged after a newer one writes
 * nothing.
 */
export interface LintAck {
  /** The mark the read started from; `null`, none was written. */
  readonly prior: LintToldMark | null;
  /** The view is seeded again whole: a summary was told. */
  readonly reseed: boolean;
  readonly writes: readonly LintViewEntry[];
  readonly removals: readonly LintCheckId[];
  readonly mark: LintToldMark;
}

/** A read's news, `null` when none, and what to acknowledge, `null` when nothing changes. */
export interface LintNewsRead {
  readonly news: LintNews | null;
  readonly ack: LintAck | null;
  /**
   * Every change the news tells, before `news.entries` keeps the first
   * `LINT_LISTED_MAX` and counts the rest: what Stop decides from (review
   * 0.1.406 B3). Failures first, as the news lists them.
   */
  readonly untold: readonly LintNewsEntry[];
}

/** The view entries of every file whose last judged result fails, told by count. */
function seedEntries(states: readonly LintKnownState[], at: EpochMs): LintViewEntry[] {
  return states.flatMap((s) =>
    s.judged?.outcome === "fail"
      ? [
          {
            check: s.check,
            outcome: "fail" as const,
            fingerprint: s.judged.fingerprint,
            told: "count" as const,
            toldAt: at,
          },
        ]
      : [],
  );
}

/**
 * The last keying the consumer may count as told when it is seeded now: a
 * keying whose files still lint is not, so its summary comes once they are.
 */
function keyingSeen(store: LintStore, consumer: Consumer, states: readonly LintKnownState[]) {
  const seq = readKeying(store.meta, consumer.worktreeId)?.seq ?? 0;
  const linting = !keyingLinted(store, consumer.worktreeId, states);
  return Math.max(0, seq - (linting ? 1 : 0));
}

/** The summary due to `mark`: a keying it has not seen whose files are linted. */
function summaryOf(
  store: LintStore,
  consumer: Consumer,
  keying: LintKeying | null,
  mark: LintToldMark,
  states: () => readonly LintKnownState[],
): { readonly summary: LintSummary; readonly seq: number } | null {
  if (keying === null || keying.seq <= mark.keying) return null;
  const all = states();
  if (!keyingLinted(store, consumer.worktreeId, all)) return null;
  const { failing, stale } = countsOf(all);
  return {
    summary: { reason: keying.mode, revision: keying.revision, failing, stale },
    seq: keying.seq,
  };
}

/**
 * Where a delivery reads lint news. `stop`: at Stop, which a clean summary
 * alone never holds. `ride`: Stop already speaks for other news.
 */
export interface LintBoundary {
  readonly stop?: boolean;
  readonly ride?: boolean;
}

/** A summary with no failing and no stale file: news only when it clears a told failure. */
const isClean = (s: LintSummary) => s.failing === 0 && s.stale === 0;

/**
 * Row 017-39 (D8 as amended 2026-12-03, gh-284): which keying summary a
 * delivery takes (`due`, its mark and reseed) and tells (`summary`). A
 * clean summary over a view with no failing file (`0 -> 0`) is taken and
 * not told. One that clears told failures (`N -> 0`) is not taken where
 * telling it alone would hold the turn: at Stop with nothing else to say.
 */
function cleanRule<D extends { readonly summary: LintSummary }>(
  found: D | null,
  at: { readonly failed: boolean; readonly alone: boolean; readonly holds: boolean },
): { readonly due: D | null; readonly summary: LintSummary | null } {
  if (found === null || !isClean(found.summary)) {
    return { due: found, summary: found?.summary ?? null };
  }
  if (!at.failed) return { due: found, summary: null };
  if (at.holds && at.alone) return { due: null, summary: null };
  return { due: found, summary: found.summary };
}

/** One delivery's lint part, read only: what it tells and what acknowledging writes. */
function lintStep(
  store: LintStore,
  consumer: Consumer,
  at: EpochMs,
  seenUpTo: CodeBound | null,
  boundary: LintBoundary = {},
): LintNewsRead {
  const { worktreeId } = consumer;
  const prior = readTold(store.meta, consumer);
  const mark = prior ?? NO_MARK;
  const lastId = store.transitions.lastId(worktreeId);
  const transitions = store.transitions.after(worktreeId, fromId(mark));
  const paths = [...new Set(candidatesOf(mark, transitions).map((n) => lintCheckOf(n).path))];
  const listed = (filter: { paths?: readonly RelativePath[] }) =>
    store.states.list(worktreeId, filter);
  // Keyed by check: one path may have a check per tool (D11).
  const states = new Map(
    (paths.length === 0 ? [] : listed({ paths })).map((s) => [lintCheckName(s.check), s]),
  );
  const view = new Map(store.views.list(consumer).map((v) => [lintCheckName(v.check), v]));
  // Read with the transitions: the keying's cut and its summary are one record.
  const keying = readKeying(store.meta, worktreeId);
  const plan = planLintNews({
    view,
    states,
    transitions,
    keyedAfter: keying?.transition ?? 0,
    mark,
    seenUpTo,
    findings: (s) => findingsOf(store, s),
    at,
  });
  let all: readonly LintKnownState[] | null = null;
  const found = summaryOf(store, consumer, keying, mark, () => (all ??= listed({})));
  const told = plan.entries.slice(0, LINT_LISTED_MAX);
  const notices = noticesOf(store, worktreeId);
  const reasons = newReasons(reasonsOf(store, worktreeId), notices, mark);
  const { due, summary } = cleanRule(found, {
    failed: [...view.values()].some((v) => v.outcome === "fail"),
    alone: plan.entries.length === 0 && Object.keys(reasons).length === 0,
    holds: boundary.stop === true && boundary.ride !== true,
  });
  // A clean N -> 0 summary deferred at Stop keeps the consumer's failing view intact so
  // pre-keying removals cannot erase it before the next boundary tells the closure.
  if (found !== null && due === null) return { news: null, untold: plan.entries, ack: null };
  const next: LintToldMark = {
    transition: lastId,
    keying: due?.seq ?? mark.keying,
    deferred: due === null ? plan.deferred : [],
    ...notices,
  };
  const writes = writesOf(plan, told, due === null ? null : (all ?? []), at);
  const changed = due !== null || writes.length + plan.removals.length > 0 || !sameMark(mark, next);
  const reseed = due !== null;
  return {
    news: newsOf(plan, told, summary, reasons),
    untold: plan.entries,
    ack: changed
      ? { prior, reseed, writes, removals: reseed ? [] : plan.removals, mark: next }
      : null,
  };
}

/**
 * The view entries a delivery writes: the plan's, those past the cap told
 * by count (015 D6); with a summary (`reseed`, every state), the view seeded
 * again by count with the changes it lists told in full.
 */
function writesOf(
  plan: LintPlan,
  told: readonly LintNewsEntry[],
  reseed: readonly LintKnownState[] | null,
  at: EpochMs,
): LintViewEntry[] {
  const full = new Set(told.map((e) => lintCheckName({ path: e.path, tool: e.tool ?? "eslint" })));
  const isFull = (w: LintViewEntry) => full.has(lintCheckName(w.check));
  if (reseed === null) {
    return plan.writes.map((w) => (isFull(w) ? w : { ...w, told: "count" as const }));
  }
  return [...seedEntries(reseed, at).filter((w) => !isFull(w)), ...plan.writes.filter(isFull)];
}

/**
 * D9's reasons to tell: a keying failed in a pass since the mark and still
 * fails, so one line per failed pass while it lasts; lint went off since
 * the mark and is still off.
 */
function newReasons(
  reasons: LintReasons,
  notices: { readonly failures: number; readonly offs: number },
  mark: LintToldMark,
): Pick<LintReasons, "failed" | "off"> {
  const failed = notices.failures > mark.failures ? reasons.failed : undefined;
  const off = notices.offs > mark.offs ? reasons.off : undefined;
  return { ...(failed === undefined ? {} : { failed }), ...(off === undefined ? {} : { off }) };
}

/** The delivery's lint news; `null` when none. */
function newsOf(
  plan: LintPlan,
  told: readonly LintNewsEntry[],
  summary: LintSummary | null,
  reasons: Pick<LintReasons, "failed" | "off">,
): LintNews | null {
  if (plan.entries.length === 0 && summary === null && Object.keys(reasons).length === 0) {
    return null;
  }
  return {
    v: 1,
    entries: told,
    more: plan.entries.length - told.length,
    ...(summary === null ? {} : { summary }),
    ...reasons,
  };
}

/**
 * Writes what a read saw, only while the consumer's mark is still the one
 * it read: a newer read acknowledged first, a registration or a drop
 * since, and this one writes nothing. Its news is then still owed, never
 * written over a newer view.
 */
function apply(store: LintStore, consumer: Consumer, ack: LintAck): void {
  store.transaction(() => {
    if (!sameMark(readTold(store.meta, consumer), ack.prior)) return;
    if (ack.reseed) store.views.clear(consumer);
    store.views.removeMany(consumer, ack.removals);
    store.views.writeMany(consumer, ack.writes);
    writeTold(store.meta, consumer, ack.mark);
  });
}

/**
 * Spec 017 D8: the registration's lint line, with the consumer's view
 * seeded by count, so no file failing now is told one by one. `undefined`
 * while the policy is off or the store cannot be read in time.
 */
export function registerLint(
  source: LintStoreSource | undefined,
  consumer: Consumer,
  at: EpochMs,
): LintRegistration | undefined {
  const { worktreeId } = consumer;
  const read = withLint(source, ({ store }) =>
    store.transaction((): LintRegistration => {
      const states = store.states.list(worktreeId);
      store.views.clear(consumer);
      store.views.writeMany(consumer, seedEntries(states, at));
      const reasons = reasonsOf(store, worktreeId);
      writeTold(store.meta, consumer, {
        transition: store.transitions.lastId(worktreeId),
        keying: keyingSeen(store, consumer, states),
        deferred: [],
        ...noticesOf(store, worktreeId),
      });
      const { failing, stale } = countsOf(states);
      const linting = progressOf(store, worktreeId, states, at);
      return { v: 1, failing, stale, ...(linting === undefined ? {} : { linting }), ...reasons };
    }),
  );
  if ("read" in read) return read.read;
  // No daemon has made the store yet: its first keying has not started.
  if (read.closed === "missing")
    return { v: 1, failing: 0, stale: 0, linting: { done: 0, total: 0 } };
  if (read.closed === "unreadable") return { v: 1, failing: 0, stale: 0, unreadable: read.reason };
  return undefined;
}

/**
 * Spec 017 D8: what `consumer` would be told of lint now, read only, and
 * what `acknowledgeLint` writes once the caller presented it. A change the
 * pass records after this read is past the mark the acknowledgement writes,
 * so the next read tells it. `null` while the policy is off or the store
 * cannot be read.
 */
export function readLintNews(
  source: LintStoreSource | undefined,
  consumer: Consumer,
  at: EpochMs,
  since: () => CodeBound | null,
  boundary: LintBoundary = {},
): LintNewsRead | null {
  return readOrNull(
    withLint(source, ({ store }) =>
      store.read(() => lintStep(store, consumer, at, since(), boundary)),
    ),
  );
}

/** Writes what a `readLintNews` saw: the consumer was told it. */
export function acknowledgeLint(
  source: LintStoreSource | undefined,
  consumer: Consumer,
  ack: LintAck,
): void {
  withLint(forAck(source), ({ store }) => apply(store, consumer, ack));
}

/**
 * Spec 017 D8, as `tellCode`: what `consumer` is told of lint at a
 * delivery, its view written in the same lint store transaction. Read only
 * first, so a delivery with nothing to write takes no lock the pass waits
 * for. `since` reads the revisions its changes are its own in
 * (`codeSeenUpTo`). `null` when there is nothing to tell, the policy is
 * off or the store cannot be read.
 */
export function tellLint(
  source: LintStoreSource | undefined,
  consumer: Consumer,
  at: EpochMs,
  since: () => CodeBound | null,
): LintNews | null {
  const told = withLint(source, ({ store }) => {
    const seen = since();
    const probe = store.read(() => lintStep(store, consumer, at, seen));
    if (probe.ack === null) return probe.news;
    return store.transaction(() => {
      const step = lintStep(store, consumer, at, seen);
      if (step.ack !== null) apply(store, consumer, step.ack);
      return step.news;
    });
  });
  return readOrNull(told);
}

/**
 * Lessons round 1, P5, as `dropCode`: the views and marks of `gone`, which
 * just unregistered. Nothing while the policy is off or the store cannot be
 * read.
 */
export function dropLint(source: LintStoreSource | undefined, gone: readonly Consumer[]): void {
  withLint(source, ({ store }) =>
    store.transaction(() => {
      for (const consumer of gone) {
        store.views.clear(consumer);
        forgetTold(store.meta, consumer);
      }
    }),
  );
}
