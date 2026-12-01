import { describe, expect, it } from "vitest";
import {
  type AtReport,
  compareSides,
  countsOf,
  exitCode,
  jsonAt,
  type SideState,
  stateOf,
} from "../../src/cli/status-at-report.js";
import { fileLines } from "../../src/cli/status-at-report-files.js";
import { statusWords } from "../../src/cli/status-at-side-words.js";
import type { CheckId } from "../../src/core/types/check.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { ResultRecord } from "../../src/core/types/store-records.js";
import { result, testCheck } from "../store/helpers.js";

/*
 * Row 023-107 (spec 023 D3): pins for a side whose results hold skipped tests,
 * on both the current side (`stateOf`) and the commit side (`statusWords`),
 * in text (`fileLines`) and JSON (`jsonAt`).
 *
 * Real runs (`recordsForFile` in `src/core/scheduler/records.ts`, pinned by
 * `test/scheduler/skipped-files.test.ts`) always store a passing file-level
 * check record beside the test records when a file loads with no file error,
 * even when every test in the file was skipped; case (e) pins that shape.
 */

const OWN = "own-worktree-id1";
const COMMIT = "1234567890abcdef";
const SHORT = "123456789";
const HEAD = "fedcba0987654321";
const NOW = 100 * 86_400_000;
const PATH = "src/a.test.ts";
const REF: TestFileRef = { project: "", path: PATH };
const KEY = "key-a";
const FILE_CHECK: CheckId = { kind: "file", project: "", testPath: PATH };

const commitSide = (records: readonly ResultRecord[]): SideState =>
  statusWords(
    { state: "result", key: KEY, records, byTree: true, ranHere: true },
    { commit: COMMIT, own: OWN },
  );

const failCommit: SideState = statusWords(
  {
    state: "result",
    key: "key-fail",
    records: [result(testCheck("adds", PATH), "key-fail", { outcome: "fail", worktreeId: OWN })],
    byTree: true,
    ranHere: true,
  },
  { commit: COMMIT, own: OWN },
);

const failNow: SideState = stateOf(
  "key-fail",
  [result(testCheck("adds", PATH), "key-fail", { outcome: "fail", worktreeId: OWN })],
  OWN,
);

const passCommit: SideState = statusWords(
  {
    state: "result",
    key: "key-pass",
    records: [result(testCheck("adds", PATH), "key-pass", { outcome: "pass", worktreeId: OWN })],
    byTree: true,
    ranHere: true,
  },
  { commit: COMMIT, own: OWN },
);

const passNow: SideState = stateOf(
  "key-pass",
  [result(testCheck("adds", PATH), "key-pass", { outcome: "pass", worktreeId: OWN })],
  OWN,
);

const linesOf = (at: SideState, now: SideState, named = false) =>
  fileLines(
    compareSides(
      [REF],
      () => at,
      () => now,
    ),
    SHORT,
    false,
    named,
  ).lines;

function jsonFile(at: SideState, now: SideState) {
  const report: AtReport = {
    commit: COMMIT,
    commitTimeMs: NOW - 86_400_000,
    head: HEAD,
    dirty: false,
    now: { kind: "daemon", revision: 3 },
    checkoutMs: null,
    failure: null,
    files: compareSides(
      [REF],
      () => at,
      () => now,
    ),
  };
  return JSON.parse(jsonAt(report)).files[0];
}

describe("status --at skipped-test sides (row 023-107)", () => {
  it("(a) one skipped test", () => {
    const records = [result(testCheck("t1", PATH), KEY, { outcome: "skip", worktreeId: OWN })];
    const now = stateOf(KEY, records, OWN);
    const at = commitSide(records);

    // 023-107: every test skipped
    expect(now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(linesOf(failCommit, now)).toEqual([
      "src/a.test.ts: fail -> pass (every test skipped) (at 123456789: adds; run in the commit's worktree; now: run in this worktree)",
    ]);
    // 023-107: every test skipped
    expect(linesOf(at, failNow)).toEqual([
      "src/a.test.ts: pass (every test skipped) -> fail (at 123456789: run in the commit's worktree; now: adds; run in this worktree)",
    ]);
    // 023-107: every test skipped
    expect(jsonFile(failCommit, now).now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(jsonFile(at, failNow).at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
  });

  it("(b) two skipped tests", () => {
    const records = [
      result(testCheck("t1", PATH), KEY, { outcome: "skip", worktreeId: OWN }),
      result(testCheck("t2", PATH), KEY, { outcome: "skip", worktreeId: OWN }),
    ];
    const now = stateOf(KEY, records, OWN);
    const at = commitSide(records);

    // 023-107: every test skipped
    expect(now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(linesOf(failCommit, now)).toEqual([
      "src/a.test.ts: fail -> pass (every test skipped) (at 123456789: adds; run in the commit's worktree; now: run in this worktree)",
    ]);
    // 023-107: every test skipped
    expect(linesOf(at, failNow)).toEqual([
      "src/a.test.ts: pass (every test skipped) -> fail (at 123456789: run in the commit's worktree; now: adds; run in this worktree)",
    ]);
    // 023-107: every test skipped
    expect(jsonFile(failCommit, now).now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(jsonFile(at, failNow).at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
  });

  it("(c) one skipped and one passed", () => {
    const records = [
      result(testCheck("t1", PATH), KEY, { outcome: "skip", worktreeId: OWN }),
      result(testCheck("t2", PATH), KEY, { outcome: "pass", worktreeId: OWN }),
    ];
    const now = stateOf(KEY, records, OWN);
    const at = commitSide(records);

    expect(now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
    });
    expect(at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
    });
    expect(linesOf(failCommit, now)).toEqual([
      "src/a.test.ts: fail -> pass (at 123456789: adds; run in the commit's worktree; now: run in this worktree)",
    ]);
    expect(linesOf(at, failNow)).toEqual([
      "src/a.test.ts: pass -> fail (at 123456789: run in the commit's worktree; now: adds; run in this worktree)",
    ]);
    expect(jsonFile(failCommit, now).now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
    });
    expect(jsonFile(at, failNow).at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
    });
  });

  it("(d) one skipped and one failed", () => {
    const records = [
      result(testCheck("t1", PATH), KEY, { outcome: "skip", worktreeId: OWN }),
      result(testCheck("t2", PATH), KEY, { outcome: "fail", worktreeId: OWN }),
    ];
    const now = stateOf(KEY, records, OWN);
    const at = commitSide(records);

    expect(now).toEqual({
      state: "fail",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      failed: ["t2"],
    });
    expect(at).toEqual({
      state: "fail",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      failed: ["t2"],
    });
    expect(linesOf(passCommit, now)).toEqual([
      "src/a.test.ts: pass -> fail (at 123456789: run in the commit's worktree; now: t2; run in this worktree)",
    ]);
    expect(linesOf(at, passNow)).toEqual([
      "src/a.test.ts: fail -> pass (at 123456789: t2; run in the commit's worktree; now: run in this worktree)",
    ]);
    expect(jsonFile(passCommit, now).now).toEqual({
      state: "fail",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      failed: ["t2"],
    });
    expect(jsonFile(at, passNow).at).toEqual({
      state: "fail",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      failed: ["t2"],
    });
  });

  it("(e) skipped tests beside a passing file-level check record", () => {
    const records = [
      result(testCheck("t1", PATH), KEY, { outcome: "skip", worktreeId: OWN }),
      result(testCheck("t2", PATH), KEY, { outcome: "skip", worktreeId: OWN }),
      result(FILE_CHECK, KEY, { outcome: "pass", worktreeId: OWN }),
    ];
    const now = stateOf(KEY, records, OWN);
    const at = commitSide(records);

    // 023-107: every test skipped
    expect(now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(linesOf(failCommit, now)).toEqual([
      "src/a.test.ts: fail -> pass (every test skipped) (at 123456789: adds; run in the commit's worktree; now: run in this worktree)",
    ]);
    // 023-107: every test skipped
    expect(linesOf(at, failNow)).toEqual([
      "src/a.test.ts: pass (every test skipped) -> fail (at 123456789: run in the commit's worktree; now: adds; run in this worktree)",
    ]);
    // 023-107: every test skipped
    expect(jsonFile(failCommit, now).now).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
    // 023-107: every test skipped
    expect(jsonFile(at, failNow).at).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "commit", worktreeId: "own-worktree-id1", commit: "abc123" },
      everySkipped: true,
    });
  });

  it("file-level-only pass, skipped tests beside a failing file check, unchanged counts, groups and named lines", () => {
    const fileOnly = stateOf(
      KEY,
      [result(FILE_CHECK, KEY, { outcome: "pass", worktreeId: OWN })],
      OWN,
    );
    expect(fileOnly).toEqual({
      state: "pass",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
    });

    const skippedWithFileError = stateOf(
      KEY,
      [
        result(testCheck("t1", PATH), KEY, { outcome: "skip", worktreeId: OWN }),
        result(FILE_CHECK, KEY, { outcome: "fail", worktreeId: OWN }),
      ],
      OWN,
    );
    expect(skippedWithFileError).toEqual({
      state: "fail",
      key: "key-a",
      origin: { kind: "own", worktreeId: "own-worktree-id1", commit: "abc123" },
      failed: ["(file-level error)"],
    });

    const skippedNow = stateOf(
      KEY,
      [result(testCheck("t1", PATH), KEY, { outcome: "skip", worktreeId: OWN })],
      OWN,
    );
    const unchanged = compareSides(
      [REF],
      () => passCommit,
      () => skippedNow,
    );
    expect(unchanged[0]?.change).toBe("unchanged");
    expect(countsOf(unchanged)).toEqual({
      "pass -> fail": 0,
      "fail -> pass": 0,
      unchanged: 1,
      unknown: 0,
    });
    expect(exitCode(unchanged)).toBe(0);
    expect(fileLines(unchanged, SHORT, false).lines).toEqual([]);
    // 023-107: every test skipped
    expect(fileLines(unchanged, SHORT, false, true).lines).toEqual([
      "src/a.test.ts: pass -> pass (every test skipped) (at 123456789: run in the commit's worktree; now: run in this worktree)",
    ]);

    const groupRefs = [1, 2, 3, 4].map((i) => ({ project: "", path: `src/s${i}.test.ts` }));
    const grouped = compareSides(
      groupRefs,
      () => ({ state: "no result", key: "k0" }),
      () => skippedNow,
    );
    // 023-107: every test skipped
    expect(fileLines(grouped, SHORT, false).lines).toEqual([
      "4 test files: no result -> pass (every test skipped) (now: run in this worktree): src/s1.test.ts, src/s2.test.ts, src/s3.test.ts and 1 more",
    ]);
  });
});
