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

const small = (rows) =>
  rows.filter((r) => r.kind === "step" && r.type !== "status" && r.type !== "broad");

/**
 * The edits without a result 60 s after the edit, with the longest of the store locks `holds`
 * (lock-watch.mjs) that overlaps each. `ms` is null when no result came at all.
 */
export function slowEdits(rows, holds = []) {
  return small(rows)
    .filter((r) => r.outcome !== "settled" || r.verdictMs > USUAL_MS)
    .map((r) => {
      // A row is written when its result came or its wait ended.
      const over = holds.filter((h) => h.at < r.t && h.at + h.ms > r.t - r.verdictMs);
      return {
        wt: r.wt,
        step: r.step,
        type: r.type,
        ms: r.outcome === "settled" ? r.verdictMs : null,
        waitedMs: r.verdictMs,
        lockMs: over.length ? Math.max(...over.map((h) => h.ms)) : null,
      };
    });
}

/** Each worktree's limit for an edit, and the first step with a shorter one, if any. */
export function limitsOf(rows) {
  return [...Map.groupBy(small(rows), (r) => r.wt)].map(([wt, edits]) => {
    const ms = edits[0].limitMs ?? null;
    return { wt, ms, shortFrom: edits.find((r) => r.limitMs < ms)?.step ?? null };
  });
}
