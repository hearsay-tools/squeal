import { type CoverageSummary, writeSummary } from "../../../src/core/code/crap/summary.js";
import type { Entry } from "../../../src/core/code/pass/blobs.js";
import { type FailedCount, writeUncountable } from "../../../src/core/code/pass/failed.js";
import { writeTooBigEdits } from "../../../src/core/code/pass/too-big.js";
import { isCodeStoreOpenFailure, openCodeStore } from "../../../src/core/code/store/open.js";
import type { CodeStore } from "../../../src/core/code/store/types.js";
import type { CodeKnownState, CodeMeasure, FunctionCount } from "../../../src/core/types/code.js";
import { codeState, fn, fnCheck, putFile } from "../../code/delivery/helpers.js";
import { ON } from "../../code/helpers.js";
import type { FakeRepo } from "../../status/helpers.js";
import { seed } from "../../status/slow-tier-seed.js";

/*
 * Spec 032 D7: the stores of `squeal code`'s parity cases, built with
 * today's fixtures and the production writers. Each returns the directory
 * the command runs in.
 */

/** The repository's code store, created; the caller closes it. */
export function codeStore(repo: FakeRepo): CodeStore {
  const code = openCodeStore(repo.commonDir, ON);
  if (isCodeStoreOpenFailure(code)) throw new Error(JSON.stringify(code));
  return code;
}

/** A complexity state of `measure` (`codeState`'s, any measure and outcome). */
export function measured(
  id: string,
  path: string,
  name: string,
  measure: CodeMeasure,
  outcome: CodeKnownState["outcome"],
  value: number | null,
  { threshold = 30 as number | null, changedAt = 1 } = {},
): CodeKnownState {
  return {
    worktreeId: id,
    check: fnCheck(name, path),
    measure,
    outcome,
    value,
    threshold,
    countedAt: changedAt,
    blob: `blob-${path}`,
    changedAt,
  };
}

/** Complexity on, two functions over the threshold of 20 in one file, one under it in another. */
export function codeRecipe(): string {
  const { repo } = seed({ complexity: { enabled: true } });
  const id = repo.mainId;
  const code = codeStore(repo);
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

/** A function count with `decisions` of its own. */
const counted = (
  name: string,
  cc: number,
  line: number,
  decisions: FunctionCount["decisions"],
  occurrence = 0,
): FunctionCount => ({ ...fn(name, cc, line, occurrence), decisions });

/**
 * Threshold 15 and a 4 KiB file limit from the config; every reason a file
 * is not judged; decisions that tie; a second occurrence; a failing state
 * whose count is not stored (no line) and one with no value.
 */
export function filesRecipe(): string {
  const { repo } = seed({ complexity: { enabled: true, threshold: 15, maxFileBytes: 4096 } });
  const id = repo.mainId;
  const code = codeStore(repo);
  const ok = "src/ok.ts";
  putFile(code, id, ok, [
    counted("route", 19, 12, { logical: 5, if: 5, loop: 7, case: 1 }),
    counted("route", 16, 80, { if: 15 }, 1),
    counted("flat", 17, 140, {}),
  ]);
  const broken = "src/broken.ts";
  const brokenBlob = "blob-broken";
  code.files.upsertMany(id, [
    {
      path: broken,
      blob: brokenBlob,
      language: "typescript",
      counterVersion: 1,
      size: 900,
      revision: 1,
    },
    {
      path: "src/new.ts",
      blob: "blob-new",
      language: "typescript",
      counterVersion: 1,
      size: 10,
      revision: 2,
    },
    {
      path: "src/spent.ts",
      blob: "blob-spent",
      language: "python",
      counterVersion: 1,
      size: 77,
      revision: 2,
    },
  ]);
  const range = { startLine: 3, startColumn: 1, endLine: 9, endColumn: 2 };
  code.counts.put(
    { blob: brokenBlob, language: "typescript", counterVersion: 1, functions: [], errors: [range] },
    1_000,
  );
  const failure: FailedCount = {
    blob: "blob-spent",
    attempts: 3,
    retryAt: null,
    error: "Unexpected token (4:2)",
    threshold: 15,
  };
  writeUncountable(code.meta, id, new Map([["src/spent.ts", failure]]));
  const big = "src/big.ts";
  writeTooBigEdits(code, id, new Map([[big, 2]]), [
    { kind: "big", path: big, file: { hash: "blob-big" } } as unknown as Entry,
  ]);
  code.files.upsertMany(id, [
    {
      path: big,
      blob: "blob-big",
      language: "javascript",
      counterVersion: 1,
      size: 10_000,
      revision: 2,
      tooBig: true,
    },
  ]);
  code.states.upsertMany([
    measured(id, ok, "route", "complexity", "fail", 19, { threshold: 15, changedAt: 3 }),
    {
      ...measured(id, ok, "route", "complexity", "fail", 16, { threshold: 15, changedAt: 3 }),
      check: fnCheck("route", ok, 1),
    },
    measured(id, ok, "flat", "complexity", "fail", 17, { threshold: 15, changedAt: 2 }),
    measured(id, "src/gone.ts", "lost", "complexity", "fail", 22, { threshold: 15, changedAt: 2 }),
    measured(id, "src/gone.ts", "unvalued", "complexity", "fail", null, {
      threshold: null,
      changedAt: 1,
    }),
    measured(id, broken, "a", "complexity", "unknown", null, { threshold: 15 }),
    measured(id, broken, "b", "complexity", "unknown", null, { threshold: 15 }),
  ]);
  code.close();
  return repo.main;
}

/**
 * Paths that differ only in case, punctuation, digits and accents, each
 * with a failing function at revision 3, so ICU's order decides; one path
 * twice (its lines decide) and one newer, which leads.
 */
export const SORTED_PATHS = [
  "src/a-b.ts",
  "src/a_b.ts",
  "src/A_b.ts",
  "src/a.b.ts",
  "src/ab.ts",
  "src/Ab.ts",
  "src/äb.ts",
  "src/a b.ts",
  "src/a/b.ts",
  "src/a1.ts",
  "src/a10.ts",
  "src/a2.ts",
  "src/Z.ts",
  "src/z.ts",
  "src/é.ts",
  "src/e.ts",
  "src/ß.ts",
  "src/ss.ts",
];

export function sortRecipe(): string {
  const { repo } = seed({ complexity: { enabled: true } });
  const id = repo.mainId;
  const code = codeStore(repo);
  const states: CodeKnownState[] = [];
  for (const [i, path] of SORTED_PATHS.entries()) {
    putFile(code, id, path, [fn("f", 21 + i, 1 + i)]);
    states.push(
      measured(id, path, "f", "complexity", "fail", 21 + i, { threshold: 20, changedAt: 3 }),
    );
  }
  putFile(code, id, "src/twice.ts", [fn("late", 25, 30), fn("early", 26, 5)]);
  putFile(code, id, "src/newest.ts", [fn("n", 40, 2)]);
  states.push(
    measured(id, "src/twice.ts", "late", "complexity", "fail", 25, { threshold: 20, changedAt: 3 }),
    measured(id, "src/twice.ts", "early", "complexity", "fail", 26, {
      threshold: 20,
      changedAt: 3,
    }),
    measured(id, "src/newest.ts", "n", "complexity", "fail", 40, { threshold: 20, changedAt: 4 }),
  );
  code.states.upsertMany(states);
  code.close();
  return repo.main;
}

/**
 * Review wave 2, B1: one function over the threshold of 20 in each of
 * `ss.ts` and `ś.ts`, whose order differs between the Polish tailoring
 * (`ss`, `ś`) and the root collation (`ś`, `ss`).
 */
export function localeRecipe(): string {
  const { repo } = seed({});
  const id = repo.mainId;
  const code = codeStore(repo);
  for (const path of ["ss.ts", "ś.ts"]) {
    putFile(code, id, path, [fn("f", 21, 1)]);
  }
  code.states.upsertMany(
    ["ss.ts", "ś.ts"].map((path) =>
      measured(id, path, "f", "complexity", "fail", 21, { threshold: 20, changedAt: 2 }),
    ),
  );
  code.close();
  return repo.main;
}

/** The coverage step's summary of a worktree. */
export function summary(
  files: CoverageSummary["files"],
  more: Partial<CoverageSummary> = {},
): CoverageSummary {
  return { v: 1, since: 1, provider: 1, files, ...more };
}

/**
 * Coverage judged: CRAP over (a tie value that rounds up, an integer), CRAP
 * passing, untested, and files pending, not measured by runners that give no
 * record, and not loaded by any test file, with `coverage.children`.
 */
export function coverageRecipe(
  checks: CoverageSummary["checks"] | undefined = ["crap", "uncovered"],
  children = true,
): string {
  const { repo } = seed({ complexity: { enabled: true } });
  const id = repo.mainId;
  const code = codeStore(repo);
  putFile(code, id, "src/a.ts", [fn("hot", 25, 3), fn("warm", 8, 30)]);
  code.states.upsertMany([
    measured(id, "src/a.ts", "hot", "complexity", "fail", 25, { threshold: 20, changedAt: 2 }),
    measured(id, "src/a.ts", "hot", "crap", "fail", 30.25, { changedAt: 2 }),
    measured(id, "src/a.ts", "warm", "crap", "pass", 8.5, { changedAt: 1 }),
    measured(id, "src/b.ts", "big", "crap", "fail", 45, { changedAt: 3 }),
    measured(id, "src/b.ts", "big", "uncovered", "fail", null, { threshold: null, changedAt: 3 }),
    measured(id, "src/b.ts", "small", "uncovered", "pass", null, { threshold: null, changedAt: 1 }),
    measured(id, "src/d.ts", "lonely", "complexity", "pass", 3, { threshold: 20 }),
  ]);
  const files: CoverageSummary["files"] = {
    "src/a.ts": { state: "judged", blob: "blob-src/a.ts", signature: "s" },
    "src/b.ts": { state: "pending", blob: "b", reason: "record", waiting: 1 },
    "src/c.ts": {
      state: "unknown",
      blob: "c",
      cause: "no-record",
      runners: ["node-test", "pytest"],
    },
    "src/c2.ts": {
      state: "unknown",
      blob: "c2",
      cause: "no-record",
      runners: ["node-test", "deno"],
    },
    "src/d.ts": { state: "unknown", blob: "d", cause: "no-loader" },
    "src/e.ts": { state: "pending", blob: "e", reason: "imports", waiting: 2 },
  } as CoverageSummary["files"];
  writeSummary(
    code.meta,
    id,
    summary(files, {
      ...(checks === undefined ? {} : { checks }),
      ...(children ? { children: true as const } : {}),
    }),
  );
  code.close();
  return repo.main;
}
