import { testFileId } from "../../src/core/keys/reverse-index.js";
import type { StatesTally } from "../../src/core/state/file-class.js";
import type { CheckId } from "../../src/core/types/check.js";
import type { RevisionNumber, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type {
  KnownOutcome,
  KnownState,
  PendingPhase,
  Validity,
} from "../../src/core/types/state.js";
import type { TestFileKeyRecord } from "../../src/core/types/store-records.js";
import type { FileRead, FullReading, ReadEnd } from "../../src/core/types/verdict.js";

/*
 * Row 011-477 (review 0.1.711 N1): pure builders shared by the `decide*.test.ts`
 * tables. Imports no store and no fixture that opens one.
 */

export const REV = 4 as RevisionNumber;
export const WT = "wt-1" as WorktreeId;
export const ref = (path: string, project = ""): TestFileRef => ({ project, path });

export const keyRow = (
  path: string,
  opts: { key?: string | null; pending?: PendingPhase | null } = {},
): TestFileKeyRecord => ({
  worktreeId: WT,
  testFile: ref(path),
  key: opts.key === undefined ? (`key-${path}` as CheckKey) : (opts.key as CheckKey | null),
  revision: REV,
  pending: opts.pending ?? null,
});

export const tally = (
  validity: Partial<StatesTally["validity"]> = {},
  outcome: Partial<StatesTally["outcome"]> = {},
  running = false,
): StatesTally => {
  const v = { current: 0, pending: 0, stale: 0, unknown: 0, ...validity };
  const o = { pass: 0, fail: 0, skip: 0, unknown: 0, ...outcome };
  return { count: v.current + v.pending + v.stale + v.unknown, validity: v, outcome: o, running };
};

export const file = (
  path: string,
  row: TestFileKeyRecord | undefined,
  checks: StatesTally | undefined,
  leftOut?: true,
): FileRead => {
  const testFile = ref(path);
  return {
    id: testFileId(testFile),
    testFile,
    row,
    checks,
    ...(leftOut ? { leftOut: true } : {}),
  };
};

export const pass = (path: string, leftOut?: true) =>
  file(path, keyRow(path), tally({ current: 1 }, { pass: 1 }), leftOut);

export const reading = (overrides: Partial<FullReading> = {}): FullReading => {
  const failedSetupChecks = overrides.failedSetupChecks ?? [];
  return {
    revision: REV,
    listingPending: false,
    awaitingInstall: false,
    whole: false,
    fixed: true,
    files: [pass("a.test.ts"), pass("b.test.ts")],
    failing: { tests: 0, testFiles: 0 },
    failedSetups: overrides.failedSetups ?? failedSetupChecks.length,
    failedSetupChecks,
    ...overrides,
  };
};

export const endOf = (overrides: Partial<ReadEnd> = {}): ReadEnd => ({
  outcome: "settled",
  passReached: true,
  unmatched: 0,
  notRun: 0,
  ...overrides,
});

export const A = keyRow("a.test.ts");
export const A_Q = keyRow("a.test.ts", { pending: "queued" });
export const A_R = keyRow("a.test.ts", { pending: "running" });
export const A_NO_KEY = keyRow("a.test.ts", { key: null });

export const knownState = (
  kind: CheckId["kind"],
  validity: Validity,
  outcome: KnownOutcome = "pass",
): KnownState => ({
  worktreeId: WT,
  check:
    kind === "test"
      ? { kind: "test", project: "", testPath: "a.test.ts", fullName: "works" }
      : { kind, project: "", testPath: "a.test.ts" },
  outcome,
  validity,
  pendingPhase: validity === "pending" ? "queued" : null,
  observedAt: validity === "unknown" ? null : REV,
  commit: "0000000",
  origin: validity === "current" ? { kind: "own" } : null,
  durationMs: null,
  location: null,
  summary: null,
  fingerprint: null,
});
