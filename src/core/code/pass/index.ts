import { rmSync } from "node:fs";
import { setImmediate as nextTurn } from "node:timers/promises";
import type { ObjectFormat } from "../../hash/blob.js";
import { withRecoveryLock } from "../../store/mark.js";
import { DEFAULT_BUSY_TIMEOUT_MS } from "../../store/open.js";
import { storePaths } from "../../store/paths.js";
import { withWriteKind } from "../../store-process/relay.js";
import type { AbsolutePath, EpochMs, RelativePath, WorktreeId } from "../../types/common.js";
import type { CheckKey } from "../../types/keys.js";
import type { Policy } from "../../types/policy.js";
import { Pace } from "../coverage/pace.js";
import { coverageOn } from "../coverage/runtime.js";
import { StepCache } from "../crap/cache.js";
import { type CoverageChecks, coverageChecks, sameChecks } from "../crap/checks.js";
import type { LoaderCondition, LoaderInputs } from "../crap/loaders.js";
import { clearCoverage } from "../crap/removed.js";
import { runCoverageStep } from "../crap/step.js";
import {
  codeStorePath,
  isCodeStoreOpenFailure,
  type OpenCodeStoreOptions,
  openCodeStore,
} from "../store/open.js";
import type { CodeStore } from "../store/types.js";
import { nextRetry, RETRY_AFTER_MS, readUncountable, restartRetries } from "./failed.js";
import { runPass } from "./pass.js";
import type { Counter, PassReport, PassSource } from "./types.js";

export type * from "./types.js";

export interface CodePassOptions {
  readonly worktreeId: WorktreeId;
  /** Spec 021 D22 (row 021-36): the code store's connection, through the store process. */
  readonly codeStore?: Pick<OpenCodeStoreOptions, "connection">;
  readonly root: AbsolutePath;
  readonly commonDir: AbsolutePath;
  readonly format: ObjectFormat;
  readonly source: PassSource;
  /** The policy now: the daemon's, which a revision may reload. */
  readonly policy: () => Policy;
  /** Loaded at the first pass with the policy on, so a daemon with it off loads no grammar. */
  readonly counter: () => Promise<Counter>;
  readonly now?: () => EpochMs;
  readonly log: (text: string) => void;
  readonly onError: (error: Error) => void;
  /** Each pass that did something. */
  readonly onPass?: (report: PassReport) => void;
  /** Blobs counted per slice; default `SLICE_FILES`. */
  readonly sliceFiles?: number;
  /**
   * Spec 015 D9 (row 015-12): what the coverage step reads beside the code
   * store, the main store's loaders, this worktree's own closures (review
   * 0.1.297 B3) and whether the records' writer has work in hand. Absent,
   * the pass judges no CRAP.
   */
  readonly coverage?: {
    readonly main: LoaderInputs["main"];
    readonly closures: () => LoaderInputs["closures"];
    readonly writing: () => boolean;
    /** The main thread's share, shared with the records' writer (row 015-45); absent, its own. */
    readonly pace?: Pace;
  };
}

/** A burst of results or records within this long gives one pass (`CodePass.soon`). */
export const COVERAGE_COALESCE_MS = 100;

/**
 * Spec 015 D4: the daemon's code pass. It runs in the daemon process,
 * outside the scheduler's lanes, and takes no test permit. Passes never
 * overlap: a nudge during one runs one more after it.
 */
export interface CodePass {
  /** A revision may be stored: run a pass soon. */
  nudge(): void;
  /**
   * Results or a coverage record were stored (row 015-12): one pass within
   * `COVERAGE_COALESCE_MS` for a burst. Nothing while coverage is off. The
   * loader map and decoded records it may change are revoked at the call.
   */
  soon(): void;
  /** Resolves once no pass runs or is due. */
  idle(): Promise<void>;
  /** Waits for the pass in flight, then closes the code store. */
  close(): Promise<void>;
}

/**
 * With `complexity.enabled` false a nudge opens nothing, so no
 * `code.sqlite` is created (goal 1), and the next pass with it on is a
 * first count. A corrupt code store is deleted and made again: every count
 * can be made again (notes 12). A newer one is left to the daemon that
 * wrote it. A failed count is tried again when its retry is due, by a
 * timer that nudges; opening the store gives each one a fresh budget (row
 * 015-18). A pass that throws, as on a busy store, keeps the timer, and a
 * retry overdue then waits 5 s, then 60 s at each pass that throws again
 * (review 0.1.293 B2). A counter that did not load is loaded again at the
 * next pass.
 */
export function createCodePass(options: CodePassOptions): CodePass {
  const now = options.now ?? Date.now;
  const retry = new Set<RelativePath>();
  let store: CodeStore | null = null;
  let counter: Promise<Counter> | null = null;
  let lastError: string | null = null;
  let wasOff = false;
  let refused: string | null = null;
  let running: Promise<void> | null = null;
  let again = false;
  let closed = false;
  let timer: NodeJS.Timeout | null = null;
  let soonTimer: NodeJS.Timeout | null = null;
  /** When the coverage step's waiting record turns `unknown`. */
  let coverageWake: number | null = null;
  /** Results, records or a wake came since the last coverage step, or none ran on this store. */
  let coverageDue = true;
  /** Loader conditions that cannot change at their key (D9), for the open store. */
  const settled = new Map<CheckKey, LoaderCondition>();
  /** What a chain of coverage steps keeps while keys and results stay (row 015-42). */
  const cache = new StepCache();
  /** Row 015-42: a coverage step that took `d` ms of the main thread gives the feed `d` ms. */
  const pace = options.coverage?.pace ?? new Pace(now);
  /** A recount waits with its step: the step that runs seeds for it. */
  let reseedDue = false;
  /** The failed counts of the open store have had this daemon's fresh budget. */
  let budgeted = false;
  /** Passes in a row that threw. */
  let aborted = 0;
  /** Row 015-64: the checks of the last policy a step was given, and that policy. */
  let checks: { readonly of: Policy; readonly checks: CoverageChecks } | null = null;

  const shut = () => {
    store?.close();
    store = null;
    budgeted = false;
    settled.clear();
    cache.invalidate();
    cache.settle();
    cache.dropSeed();
    coverageWake = null;
    coverageDue = true;
  };
  const open = (policy: Policy): CodeStore | null => {
    if (store !== null) return store;
    let opened = openCodeStore(options.commonDir, policy, options.codeStore);
    if (isCodeStoreOpenFailure(opened) && opened.reason === "corrupt") {
      options.log(`complexity: the code store was corrupt (${opened.error}); counting again`);
      opened = withRecoveryLock(storePaths(options.commonDir), DEFAULT_BUSY_TIMEOUT_MS, () => {
        const reopened = openCodeStore(options.commonDir, policy, options.codeStore);
        if (!isCodeStoreOpenFailure(reopened) || reopened.reason !== "corrupt") return reopened;
        for (const suffix of ["", "-wal", "-shm"]) {
          rmSync(`${codeStorePath(options.commonDir)}${suffix}`, { force: true });
        }
        return openCodeStore(options.commonDir, policy, options.codeStore);
      });
    }
    if (!isCodeStoreOpenFailure(opened)) {
      store = opened;
      return store;
    }
    const text = `complexity: the code store did not open: ${JSON.stringify(opened)}`;
    if (refused !== text) options.log(text);
    refused = text;
    return null;
  };
  const once = async () => {
    const policy = options.policy();
    if (!policy.complexity.enabled) {
      wasOff = true;
      shut();
      return;
    }
    const opened = open(policy);
    if (opened === null) return;
    // Spec 021 D22.3 (row 021-36): a pass and a coverage step read what the last ones wrote.
    await opened.sent();
    if (!budgeted) {
      restartRetries(opened.meta, options.worktreeId, now());
      // The pass reads the budget back.
      await opened.sent();
    }
    budgeted = true;
    counter ??= options.counter();
    const loaded = await counter.catch((error: unknown) => {
      counter = null;
      throw error;
    });
    // Spec 021 D22.3 (row 021-36): the counts of a revision are the code store's edit-tier results.
    const report = await withWriteKind("edit", () =>
      runPass({
        worktreeId: options.worktreeId,
        root: options.root,
        format: options.format,
        store: opened,
        source: options.source,
        counter: loaded,
        complexity: policy.complexity,
        switchedOn: wasOff,
        retry,
        now,
        log: options.log,
        coverageExcluded: checksOf(policy).excluded,
        ...(options.sliceFiles === undefined ? {} : { sliceFiles: options.sliceFiles }),
      }),
    );
    if (report !== null) {
      wasOff = false;
      options.onPass?.(report);
      // Row 015-48: the coverage step takes a turn of its own, not the pass's last one.
      await nextTurn();
    }
    coverageStep(opened, policy, report);
    // Row 021-36: a step's batch that failed fails this run, as a write that threw at once did,
    // and a seed in it goes back to seed those files again (review of the rebuild, N2).
    await cache.seedSettled(opened.sent());
  };
  /** The next coverage step, once the step before had its own time back. */
  const paced = () => {
    coverageDue = true;
    if (!closed) pace.after(() => self.nudge());
  };
  /** Row 015-64: a change of the checks steps at once, and a seed of the old ones begins again. */
  const checksOf = (policy: Policy): CoverageChecks => {
    if (checks?.of === policy) return checks.checks;
    const next = coverageChecks(policy);
    if (checks !== null && !sameChecks(checks.checks, next)) {
      cache.dropSeed();
      coverageDue = true;
    }
    checks = { of: policy, checks: next };
    return next;
  };
  /** Spec 015 D9 after the complexity pass; with coverage off, the states it left go. */
  const coverageStep = (opened: CodeStore, policy: Policy, report: PassReport | null) => {
    const revised = report !== null;
    const recount = revised && report.mode !== "edit";
    reseedDue ||= recount;
    const inputs = options.coverage;
    if (inputs === undefined) return;
    if (!coverageOn(policy)) {
      coverageWake = null;
      cache.dropSeed();
      clearCoverage(opened, options.worktreeId);
      coverageDue = true;
      return;
    }
    const judged = checksOf(policy);
    // A seed begun before a recount seeds again (row 015-47).
    if (recount) cache.dropSeed();
    // A function there as a seed began stays one where an edit moves it (D2; review 0.1.311 B1).
    else if (revised) cache.follow(report);
    // A revision may move keys: the loader map is read again (row 015-42).
    if (revised) cache.invalidate();
    // A pass with no revision, result or record to read since the last step leaves it as it is,
    // its wake included: a nudge between must not drop it (row 015-75, research Q5).
    if (!reseedDue && !coverageDue && !revised) return;
    if (!pace.due()) {
      paced();
      return;
    }
    coverageDue = false;
    const step = pace.measure(() =>
      runCoverageStep({
        store: opened,
        main: inputs.main,
        closures: inputs.closures(),
        worktreeId: options.worktreeId,
        revision: options.source.latestRevision(),
        threshold: policy.crap.threshold,
        now,
        writing: inputs.writing(),
        settled,
        reseed: reseedDue,
        cache,
        checks: judged,
      }),
    );
    if (step?.reading !== true && step?.seeding !== true) reseedDue = false;
    coverageWake = step?.wakeAt ?? null;
    // Past the step's budget: the rest once the feed and hooks had the step's own time.
    if (step?.more === true) paced();
    else cache.settle();
  };
  /**
   * The earliest failed count's retry; after `aborted` passes that threw,
   * not before a backoff, so a store that stays busy makes no tight loop.
   */
  const nextWake = (): number | null => {
    if (store === null) return null;
    const retry = nextRetry(readUncountable(store.meta, options.worktreeId));
    const at =
      retry === null || coverageWake === null
        ? (retry ?? coverageWake)
        : Math.min(retry, coverageWake);
    if (at === null || aborted === 0) return at;
    const wait = RETRY_AFTER_MS[Math.min(aborted, RETRY_AFTER_MS.length) - 1] ?? 0;
    return Math.max(at, now() + wait);
  };
  /** One timer at `at`; a nudge sooner reschedules it. */
  const retryLater = (at: number | null) => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
    if (at === null || closed) return;
    timer = setTimeout(
      () => {
        timer = null;
        // A wake is a record wait that ended: the loaders' conditions move with the time.
        coverageDue = true;
        cache.invalidate();
        self.nudge();
      },
      Math.max(0, at - now()),
    );
    timer.unref();
  };
  const loop = async () => {
    do {
      again = false;
      try {
        await once();
        lastError = null;
        aborted = 0;
      } catch (error) {
        // A failure that repeats at every pass, such as a counter that cannot load, is told once.
        const failure = error instanceof Error ? error : new Error(String(error));
        if (failure.message !== lastError) options.onError(failure);
        lastError = failure.message;
        aborted++;
      }
      try {
        retryLater(nextWake());
      } catch (error) {
        options.onError(error instanceof Error ? error : new Error(String(error)));
      }
    } while (again && !closed);
    running = null;
  };

  const self: CodePass = {
    nudge() {
      if (closed) return;
      if (running !== null) again = true;
      else running = loop();
    },
    soon() {
      // Each notification revokes what the steps decoded, at once, also while its timer is
      // set: a paced step may run before it (review 0.1.305-r2 B1). The timer delays the work.
      cache.invalidate();
      if (closed || soonTimer !== null || !coverageOn(options.policy())) return;
      soonTimer = setTimeout(() => {
        soonTimer = null;
        coverageDue = true;
        self.nudge();
      }, COVERAGE_COALESCE_MS);
      soonTimer.unref();
    },
    idle: () => running ?? Promise.resolve(),
    async close() {
      closed = true;
      if (soonTimer !== null) clearTimeout(soonTimer);
      soonTimer = null;
      pace.cancel();
      await running;
      retryLater(null);
      shut();
    },
  };
  return self;
}
