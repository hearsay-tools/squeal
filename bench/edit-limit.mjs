// How long one edit of a scripted session may take (README, "Limits for one edit"). Every cell
// waits 60 s for an alert and 60 s more for a result. The used-store cells name a limit of their
// own (`--edit-wait`): it runs from the edit and holds both, since one long store lock delays
// both. The edits it lets through after 60 s are counted and named, never hidden.

/** The limit of every other cell, and what an edit of a used-store cell must not pass unnamed. */
export const USUAL_MS = 60_000;
/** The broad edit's limit in a leg that already failed: it only looks for a result. */
export const FAILED_BROAD_MS = 300_000;
const IN_A_ROW = 3;

/**
 * The waits of one session. With `editMs`, three edits in a row without a result end the long
 * limits for the rest of the session: that leg has failed, and waiting longer shows no more.
 */
export function editLimit({ editMs, pushMs = USUAL_MS, broadMs }) {
  let unanswered = 0;
  let short = false;
  const limit = () => (short ? Math.min(editMs, USUAL_MS) : editMs);
  return {
    /** The limit to record with an edit; undefined where the cell has no limit of its own. */
    get editMs() {
      return limit();
    },
    get pushMs() {
      return limit() ?? pushMs;
    },
    /** What is left for the result, `elapsedMs` after the edit; at least one short look. */
    resultMs: (elapsedMs) =>
      editMs === undefined ? USUAL_MS : Math.max(1000, Math.round(limit() - elapsedMs)),
    get broadMs() {
      return short ? Math.min(broadMs, FAILED_BROAD_MS) : broadMs;
    },
    after(outcome) {
      unanswered = outcome === "settled" ? 0 : unanswered + 1;
      if (editMs !== undefined && unanswered >= IN_A_ROW) short = true;
    },
  };
}

/** Whether an edit had its result 60 s after it, whatever limit its cell has. */
export const inUsual = (r) => r.outcome === "settled" && r.verdictMs <= USUAL_MS;

const small = (rows) =>
  rows.filter((r) => r.kind === "step" && r.type !== "status" && r.type !== "broad");

/**
 * The edits without a result 60 s after the edit, with the longest of the store locks `holds`
 * (lock-watch.mjs) that overlaps each. `ms` is null when no result came at all.
 */
export function slowEdits(rows, holds = []) {
  return small(rows)
    .filter((r) => !inUsual(r))
    .map((r) => {
      // A row is written when its result came or its wait ended.
      const over = holds.filter((h) => h.at < r.t && h.at + h.ms > r.t - r.verdictMs);
      return {
        wt: r.wt,
        step: r.step,
        type: r.type,
        ms: r.outcome === "settled" ? r.verdictMs : null,
        waitedMs: r.verdictMs,
        overLimit: overLimit([r]).length > 0,
        lockMs: over.length ? Math.max(...over.map((h) => h.ms)) : null,
      };
    });
}

/**
 * A reason for each edit whose result or alert came after the limit recorded with it. The
 * session looks once more when the time is up, so an answer can come too late and still read
 * as settled. Rows without a limit of their own, of other cells or older runs, give none; an
 * edit without a result has its reason already (`checkSession`).
 */
export function overLimit(rows) {
  const late = (r, what, ms) =>
    ms > r.limitMs &&
    `wt${r.wt}: no ${what} within the limit: ${r.type} ${r.step} took ${ms / 1000} s, limit ${r.limitMs / 1000} s`;
  return small(rows)
    .filter((r) => r.limitMs !== undefined && r.outcome === "settled")
    .flatMap((r) => [late(r, "result", r.verdictMs), late(r, "alert", r.pushMs)])
    .filter(Boolean);
}

/** Each worktree's limit for an edit, and the first step with a shorter one, if any. */
export function limitsOf(rows) {
  return [...Map.groupBy(small(rows), (r) => r.wt)].map(([wt, edits]) => {
    const ms = edits[0].limitMs ?? null;
    return { wt, ms, shortFrom: edits.find((r) => r.limitMs < ms)?.step ?? null };
  });
}
