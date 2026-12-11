import type { CoverageSummary } from "../../../src/core/code/crap/summary.js";
import { writeSummary } from "../../../src/core/code/crap/summary.js";
import type { Entry } from "../../../src/core/code/pass/blobs.js";
import { type FailedCount, writeUncountable } from "../../../src/core/code/pass/failed.js";
import { writeTooBigEdits } from "../../../src/core/code/pass/too-big.js";
import { park, tellRegistered } from "../../../src/core/delivery/registered.js";
import type {
  CodeMeasure,
  CodeTransition,
  CodeTransitionKind,
} from "../../../src/core/types/code.js";
import type { Consumer } from "../../../src/core/types/delivery.js";
import type { Store } from "../../../src/core/types/store.js";
import { fn, fnCheck, putFile } from "../../code/delivery/helpers.js";
import { seed } from "../../status/slow-tier-seed.js";
import { codeStore, measured, summary } from "./code-recipes.js";

/*
 * Spec 032 D7: stores for `squeal code --changed` and `--told`. Two
 * sessions are registered: `s-one` since revision 2, which a start scan at
 * revision 3 moves to 3, and `s-two` since 4, away over (5, 6]. The shell's
 * session (`CLAUDE_CODE_SESSION_ID`, `CODEX_SESSION_ID`,
 * `ANTIGRAVITY_CONVERSATION_ID`) picks one; without it the oldest, or every
 * registered one, counts.
 */

export const ONE = "s-one";
export const TWO = "s-two";
const AT = 1_000;

function consumer(worktreeId: string, sessionId: string): Consumer {
  return { worktreeId, sessionId, agentId: "main" };
}

/** Revisions 1 and 2 (watch, the seed's), 3 (start), 4 to 7 (watch), and the two registrations. */
function sessions(store: Store, worktreeId: string): readonly [Consumer, Consumer] {
  const one = consumer(worktreeId, ONE);
  const two = consumer(worktreeId, TWO);
  const append = (trigger: "watch" | "start") =>
    store.revisions.append({
      worktreeId,
      createdAt: 9,
      head: null,
      dirty: true,
      trigger,
      changes: [{ path: "src/a.ts", oldHash: "h0", newHash: "h9" }],
    });
  store.consumers.register(one, AT);
  store.consumers.register(two, AT);
  tellRegistered(store, one, 2, { at: AT, scanned: null });
  append("start");
  append("watch");
  tellRegistered(store, two, 4, { at: AT, scanned: null });
  append("watch");
  park(store, two, AT);
  append("watch");
  tellRegistered(store, two, 6, { at: AT, scanned: null });
  append("watch");
  return [one, two];
}

function transition(
  worktreeId: string,
  path: string,
  name: string,
  kind: CodeTransitionKind,
  revision: number,
  measure: CodeMeasure = "complexity",
): CodeTransition {
  const to = kind === "fail-to-pass" ? "pass" : "fail";
  return {
    worktreeId,
    check: fnCheck(name, path),
    measure,
    kind,
    from: kind === "first-seen-fail" ? null : to === "pass" ? "fail" : "pass",
    to,
    fromValue: null,
    toValue: null,
    threshold: 20,
    revision,
    at: AT + revision,
  };
}

const A = "src/a.ts";
const B = "src/b.ts";

/**
 * Functions whose last transition is at revision 2 (nobody's), 4 (`s-one`'s
 * only), 5 and 6 (`s-one`'s; in `s-two`'s gap) and 7 (both), CRAP and
 * untested crossings, and the views: `s-one` told `hot` in full and `held`
 * by count, `s-two` told `newer` in full, each one CRAP failure.
 */
export function sessionsRecipe(): string {
  const { repo, store } = seed({ complexity: { enabled: true } });
  const id = repo.mainId;
  const [one, two] = sessions(store, id);
  const code = codeStore(repo);
  putFile(code, id, A, [fn("old", 30, 3), fn("hot", 31, 20), fn("held", 22, 40)]);
  putFile(code, id, B, [fn("cooled", 9, 5), fn("newer", 28, 15), fn("away", 12, 30)]);
  const state = (path: string, name: string, outcome: "pass" | "fail", cc: number, at: number) =>
    measured(id, path, name, "complexity", outcome, cc, { threshold: 20, changedAt: at });
  code.states.upsertMany([
    state(A, "old", "fail", 30, 2),
    state(A, "hot", "fail", 31, 4),
    state(A, "held", "fail", 22, 5),
    state(B, "cooled", "pass", 9, 6),
    state(B, "newer", "fail", 28, 7),
    state(B, "away", "pass", 12, 5),
    measured(id, A, "hot", "crap", "fail", 61.75, { changedAt: 4 }),
    measured(id, B, "newer", "crap", "fail", 40, { changedAt: 7 }),
    measured(id, B, "newer", "uncovered", "fail", null, { threshold: null, changedAt: 7 }),
  ]);
  code.transitions.append([
    transition(id, A, "old", "pass-to-fail", 2),
    transition(id, A, "hot", "first-seen-fail", 4),
    transition(id, A, "held", "pass-to-fail", 5),
    transition(id, B, "cooled", "fail-to-pass", 6),
    transition(id, B, "newer", "pass-to-fail", 7),
    transition(id, B, "away", "fail-to-pass", 5),
    transition(id, A, "hot", "pass-to-fail", 4, "crap"),
    transition(id, B, "newer", "pass-to-fail", 7, "crap"),
    transition(id, B, "newer", "first-seen-fail", 7, "uncovered"),
  ]);
  const view = (
    name: string,
    path: string,
    measure: CodeMeasure,
    told: "full" | "count" | "still",
  ) => ({
    check: fnCheck(name, path),
    measure,
    outcome: "fail" as const,
    threshold: 20,
    told,
    toldAt: AT,
  });
  code.views.writeMany(one, [
    view("hot", A, "complexity", "full"),
    view("held", A, "complexity", "count"),
    view("hot", A, "crap", "full"),
  ]);
  code.views.writeMany(two, [
    view("newer", B, "complexity", "still"),
    view("newer", B, "uncovered", "full"),
  ]);
  writeSummary(
    code.meta,
    id,
    summary({ [A]: { state: "judged", blob: "a", signature: "s" } } as CoverageSummary["files"]),
  );
  // Files changed and not judged: too big since revision 5, could not count since 7.
  writeTooBigEdits(code, id, new Map([["src/huge.ts", 5]]), [
    { kind: "big", path: "src/huge.ts", file: { hash: "blob-huge" } } as unknown as Entry,
  ]);
  const failure: FailedCount = {
    blob: "blob-odd",
    attempts: 3,
    retryAt: null,
    error: "Unexpected token",
    threshold: 20,
    editedAt: 7,
  };
  writeUncountable(code.meta, id, new Map([["src/odd.ts", failure]]));
  code.files.upsertMany(id, [
    {
      path: "src/huge.ts",
      blob: "blob-huge",
      language: "typescript",
      counterVersion: 1,
      size: 700_000,
      revision: 5,
      tooBig: true,
    },
    {
      path: "src/odd.ts",
      blob: "blob-odd",
      language: "typescript",
      counterVersion: 1,
      size: 120,
      revision: 7,
    },
  ]);
  code.close();
  return repo.main;
}
