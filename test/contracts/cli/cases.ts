import { isCodeStoreOpenFailure, openCodeStore } from "../../../src/core/code/store/open.js";
import { codeState, fn, fnCheck, putFile } from "../../code/delivery/helpers.js";
import { ON } from "../../code/helpers.js";
import { check, state } from "../../status/helpers.js";
import { FAST, NOW, SLOW_A, seed } from "../../status/slow-tier-seed.js";

/*
 * Spec 032 D7: the parity cases. A case is a store recipe built with
 * today's fixtures, the argv after `squeal`, and a pinned clock. The
 * parity test runs each through TypeScript's `main()` in process and
 * through `$SQUEAL_BIN`, and compares stdout bytes and the exit code.
 * Its contract test id is `cli/<id>` (`../binary-gaps.ts`).
 */

export interface CliCase {
  /** Unique; names the case in the gap list as `cli/<id>`. */
  readonly id: string;
  /** The arguments after `squeal`. */
  readonly argv: readonly string[];
  /** The clock both sides read: `now` in process, `SQUEAL_TEST_NOW_MS` for the binary. */
  readonly nowMs: number;
  /** Builds the stores on disk and returns the directory the command runs in. */
  recipe(): string;
}

/**
 * The main worktree at revision 2 with a live daemon (heartbeat a second
 * before the clock), three keyed test files, one known failure and one pass.
 */
function statusRecipe(): string {
  const { repo, store } = seed();
  store.knownStates.upsertMany([
    state(repo.mainId, check(FAST, "adds"), { observedAt: NOW - 5_000 }),
    state(repo.mainId, check(SLOW_A, "settles"), {
      outcome: "fail",
      observedAt: NOW - 4_000,
      summary: "expected 401, received 500",
      fingerprint: "f1",
    }),
  ]);
  return repo.main;
}

/** Complexity on, two functions over the threshold of 20 in one file, one under it in another. */
function codeRecipe(): string {
  const { repo } = seed({ complexity: { enabled: true } });
  const id = repo.mainId;
  const code = openCodeStore(repo.commonDir, ON);
  if (isCodeStoreOpenFailure(code)) throw new Error(JSON.stringify(code));
  const tiers = "src/core/scheduler/tiers.ts";
  const ledger = "src/ledger.ts";
  putFile(code, id, tiers, [fn("planTier", 30, 40), fn("selectTier", 23, 120)]);
  putFile(code, id, ledger, [fn("settle", 4, 10)]);
  code.states.upsertMany([
    codeState(id, fnCheck("planTier"), 30, { revision: 1 }),
    codeState(id, fnCheck("selectTier"), 23, { revision: 2 }),
    codeState(id, fnCheck("settle", ledger), 4),
  ]);
  code.close();
  return repo.main;
}

export const CASES: readonly CliCase[] = [
  { id: "status-json", argv: ["status", "--json"], nowMs: NOW, recipe: statusRecipe },
  { id: "code-json", argv: ["code", "--json"], nowMs: NOW, recipe: codeRecipe },
];

/** The case's contract test id in `BINARY_GAPS`. */
export const caseTestId = (c: CliCase): string => `cli/${c.id}`;
