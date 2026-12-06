import type { RelativePath, RevisionNumber } from "../../types/common.js";
import { type JudgeAt, pendingState, unknownState } from "./judge.js";
import {
  countOne,
  failedKey,
  failuresKey,
  lintScope,
  readCursor,
  readQuiet,
  writeCursor,
  writeQuiet,
  writeReason,
} from "./records.js";
import { isConfigOf } from "./refresh.js";
import type { RekeyContext } from "./rekey.js";

/*
 * Row 017-41 (gh-140; the human, 2026-12-06: "Retry once, never turn
 * off"): the provider's load D3's start budget ended. Once, the tool's
 * files wait for the load again (`waitLoad`); twice in a row, they read
 * `unknown` until a config or package change (`failLoad`). Neither counts
 * toward D9's failures that turn lint off.
 */

export type LoadContext = Pick<RekeyContext, "worktreeId" | "tool" | "store" | "now" | "recorded">;

/**
 * The load timed out once and the pass looks again soon (review 0.1.762
 * B1): every file of the tool with a current `pass` or `fail` reads
 * `pending`, its judged result kept for the next transition, so no surface
 * reads the old result as current while the load waits. When the revisions
 * since the cursor changed a config, the keying after the load is a config
 * keying: the pending files join the quiet set now, as that keying's
 * would, so status reads `linting` until they are linted (D8).
 */
export function waitLoad(
  ctx: LoadContext,
  latest: RevisionNumber,
  changed: readonly RelativePath[],
): void {
  const { worktreeId, tool, store } = ctx;
  const scope = lintScope(worktreeId, tool);
  const at: JudgeAt = { worktreeId, tool, revision: latest, now: ctx.now() };
  const states = store.states.list(worktreeId, { tool });
  const waiting = states
    .filter((s) => (s.outcome === "pass" || s.outcome === "fail") && !s.stale)
    .map((s) => pendingState(s, s.check.path, at));
  const config = changed.some(isConfigOf(tool));
  if (waiting.length === 0 && !config) return;
  store.transaction(() => {
    store.states.upsertMany(waiting);
    if (config) {
      const quiet = readQuiet(store.meta, scope);
      for (const s of states) if (s.outcome === "pending") quiet.add(s.check.path);
      for (const s of waiting) quiet.add(s.check.path);
      writeQuiet(store.meta, scope, quiet);
    }
  });
  ctx.recorded();
}

/**
 * The load timed out twice in a row (D3's start budget). Every file of the
 * tool reads `unknown` with why, told as a failed keying is (D9, one line
 * per pass), and the cursor keeps no environment: the keying after the load
 * comes back keys every file again, so none stays `unknown`.
 */
export function failLoad(ctx: LoadContext, latest: RevisionNumber, reason: string): void {
  const { worktreeId, tool, store } = ctx;
  const scope = lintScope(worktreeId, tool);
  const at: JudgeAt = { worktreeId, tool, revision: latest, now: ctx.now() };
  const unknown = store.states
    .list(worktreeId, { tool })
    .filter((s) => s.outcome !== "unknown" || s.reason !== reason)
    .map((s) => unknownState(s, s.check.path, at, reason));
  const cursor = readCursor(store.meta, scope);
  store.transaction(() => {
    store.states.upsertMany(unknown);
    writeReason(store.meta, failedKey(scope), reason);
    countOne(store.meta, failuresKey(scope));
    if (cursor !== null && cursor.environment !== "") {
      writeCursor(store.meta, scope, { ...cursor, environment: "" });
    }
  });
  ctx.recorded();
}
