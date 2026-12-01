import { describe, expect, it } from "vitest";
import type { StatesTally } from "../../src/core/state/file-class.js";
import type { RevisionNumber, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { PendingPhase } from "../../src/core/types/state.js";
import type { TestFileKeyRecord } from "../../src/core/types/store-records.js";
import type {
  FileRead,
  FileVerdict,
  FullReading,
  ReadEnd,
  Verdict,
} from "../../src/core/types/verdict.js";
import {
  codeOf,
  countsOf,
  fileAnswer,
  gapOf,
  resultCode,
  resultOf,
  verdictOf,
} from "../../src/core/verdict/decide.js";

/*
 * Row 011-476: pure table tests for `src/core/verdict/decide.ts`.
 * Imports no store and no fixture that opens one.
 */

const REV = 4 as RevisionNumber;
const WT = "wt-1" as WorktreeId;
const ref = (path: string, project = ""): TestFileRef => ({ project, path });

const keyRow = (
  path: string,
  opts: { key?: string | null; pending?: PendingPhase | null } = {},
): TestFileKeyRecord => ({
  worktreeId: WT,
  testFile: ref(path),
  key: opts.key === undefined ? (`key-${path}` as CheckKey) : (opts.key as CheckKey | null),
  revision: REV,
  pending: opts.pending ?? null,
});

const tally = (
  validity: Partial<StatesTally["validity"]> = {},
  outcome: Partial<StatesTally["outcome"]> = {},
  running = false,
): StatesTally => {
  const v = { current: 0, pending: 0, stale: 0, unknown: 0, ...validity };
  const o = { pass: 0, fail: 0, skip: 0, unknown: 0, ...outcome };
  return { count: v.current + v.pending + v.stale + v.unknown, validity: v, outcome: o, running };
};

const file = (
  path: string,
  row: TestFileKeyRecord | undefined,
  checks: StatesTally | undefined,
  leftOut?: true,
): FileRead => ({ testFile: ref(path), row, checks, ...(leftOut ? { leftOut: true } : {}) });

const pass = (path: string, leftOut?: true) =>
  file(path, keyRow(path), tally({ current: 1 }, { pass: 1 }), leftOut);

const reading = (overrides: Partial<FullReading> = {}): FullReading => ({
  revision: REV,
  listingPending: false,
  awaitingInstall: false,
  whole: false,
  fixed: true,
  files: [pass("a.test.ts"), pass("b.test.ts")],
  failing: { tests: 0, testFiles: 0 },
  failedSetups: 0,
  ...overrides,
});

const endOf = (overrides: Partial<ReadEnd> = {}): ReadEnd => ({
  outcome: "settled",
  passReached: true,
  unmatched: 0,
  notRun: 0,
  ...overrides,
});

const A = keyRow("a.test.ts");
const A_Q = keyRow("a.test.ts", { pending: "queued" });
const A_R = keyRow("a.test.ts", { pending: "running" });
const A_NO_KEY = keyRow("a.test.ts", { key: null });

describe("fileAnswer (row 011-476)", () => {
  type Row = [
    string,
    TestFileKeyRecord | undefined,
    StatesTally | undefined,
    ReturnType<typeof fileAnswer>,
  ];
  const cur = (o: Partial<StatesTally["outcome"]>) => tally({ current: 1 }, o);
  const st = (o: Partial<StatesTally["outcome"]>) => tally({ stale: 1 }, o);
  const rows: Row[] = [
    ["current pass", A, cur({ pass: 1 }), { state: "current", verdict: "pass" }],
    [
      "fail beats pass and skip",
      A,
      cur({ fail: 1, pass: 1, skip: 1 }),
      { state: "current", verdict: "fail" },
    ],
    ["pass beats skip", A, cur({ pass: 1, skip: 1 }), { state: "current", verdict: "pass" }],
    ["skip only", A, cur({ skip: 1 }), { state: "current", verdict: "skip" }],
    ["current with only unknown outcome", A, cur({ unknown: 1 }), { state: "current" }],
    ["stale keeps pass word", A, st({ pass: 1 }), { state: "stale", verdict: "pass" }],
    ["stale keeps fail word", A, st({ fail: 1 }), { state: "stale", verdict: "fail" }],
    ["stale keeps skip word", A, st({ skip: 1 }), { state: "stale", verdict: "skip" }],
    ["pending via row queued omits verdict", A_Q, cur({ pass: 1 }), { state: "pending" }],
    [
      "pending via row running omits verdict",
      A_R,
      tally({ pending: 1 }, { fail: 1 }, true),
      { state: "pending" },
    ],
    [
      "pending via check validity omits verdict",
      A,
      tally({ pending: 1 }, { pass: 1 }),
      { state: "pending" },
    ],
    ["unknown when row undefined", undefined, undefined, { state: "unknown" }],
    ["unknown when key is null", A_NO_KEY, undefined, { state: "unknown" }],
    ["unknown when checks empty", A, tally(), { state: "unknown" }],
    [
      "unknown when a check is unknown",
      A,
      tally({ current: 1, unknown: 1 }, { pass: 1, unknown: 1 }),
      { state: "unknown" },
    ],
  ];

  it.each(rows)("%s", (_, row, checks, expected) => {
    expect(fileAnswer(row, checks)).toEqual(expected);
  });
});

describe("verdictOf whole verdict table (row 011-476)", () => {
  const zero = { tests: 0, testFiles: 0 };
  const two = { current: 2, pending: 0, stale: 0, unknown: 0 };
  const bothPass = [
    { testFile: ref("a.test.ts"), state: "current" as const, verdict: "pass" as const },
    { testFile: ref("b.test.ts"), state: "current" as const, verdict: "pass" as const },
  ];

  const cases: [string, FullReading, ReadEnd | undefined, Verdict][] = [
    [
      "all current and passing (default end)",
      reading(),
      undefined,
      {
        files: bothPass,
        counts: { revision: REV, testFiles: 2, byClass: two, unlisted: false, failures: zero },
        gap: null,
        result: { result: "pass" },
        code: 0,
      },
    ],
    [
      "current failing test and file-level check",
      reading({
        files: [
          file("a.test.ts", A, tally({ current: 1 }, { fail: 1 })),
          file("b.test.ts", keyRow("b.test.ts"), tally({ current: 1 }, { fail: 1 })),
        ],
        failing: { tests: 2, testFiles: 1 },
      }),
      undefined,
      {
        files: [
          { testFile: ref("a.test.ts"), state: "current", verdict: "fail" },
          { testFile: ref("b.test.ts"), state: "current", verdict: "fail" },
        ],
        counts: {
          revision: REV,
          testFiles: 2,
          byClass: two,
          unlisted: false,
          failures: { tests: 2, testFiles: 1 },
        },
        gap: null,
        result: { result: "fail" },
        code: 1,
      },
    ],
    [
      "failed global setup fails passing files and adds setups key",
      reading({ failedSetups: 1 }),
      undefined,
      {
        files: bothPass,
        counts: {
          revision: REV,
          testFiles: 2,
          byClass: two,
          unlisted: false,
          failures: { tests: 0, testFiles: 0, setups: 1 },
        },
        gap: null,
        result: { result: "fail" },
        code: 1,
      },
    ],
    [
      "mixed classes: pending wins gap over stale and unknown",
      reading({
        files: [
          file("a.test.ts", A_Q, undefined),
          file("b.test.ts", keyRow("b.test.ts"), tally({ stale: 1 }, { fail: 1 })),
          file("c.test.ts", undefined, undefined),
        ],
        failing: { tests: 1, testFiles: 0 },
      }),
      undefined,
      {
        files: [
          { testFile: ref("a.test.ts"), state: "pending" },
          { testFile: ref("b.test.ts"), state: "stale", verdict: "fail" },
          { testFile: ref("c.test.ts"), state: "unknown" },
        ],
        counts: {
          revision: REV,
          testFiles: 3,
          byClass: { current: 0, pending: 1, stale: 1, unknown: 1 },
          unlisted: false,
          failures: { tests: 1, testFiles: 0 },
        },
        gap: "pending",
        result: { result: "none", reason: "pending" },
        code: 3,
      },
    ],
    [
      "leftOut file is answered in files but excluded from counts",
      reading({
        files: [
          pass("a.test.ts"),
          file("slow.test.ts", keyRow("slow.test.ts", { pending: "queued" }), undefined, true),
        ],
      }),
      undefined,
      {
        files: [
          { testFile: ref("a.test.ts"), state: "current", verdict: "pass" },
          { testFile: ref("slow.test.ts"), state: "pending" },
        ],
        counts: {
          revision: REV,
          testFiles: 1,
          byClass: { current: 1, pending: 0, stale: 0, unknown: 0 },
          unlisted: false,
          failures: zero,
        },
        gap: null,
        result: { result: "pass" },
        code: 0,
      },
    ],
  ];

  it.each(cases)("%s", (_, input, end, expected) => {
    const got = verdictOf(input, end);
    expect(got).toEqual(expected);
    const { failures: _failures, ...poll } = expected.counts;
    expect(countsOf(input)).toEqual(poll);
    expect(gapOf(got.counts)).toBe(expected.gap);
    expect(codeOf(got.counts)).toBe(expected.code);
  });

  it("keeps exact JSON key order for counts, poll counts, and failures with or without setups", () => {
    const noSetups = verdictOf(reading());
    expect(JSON.stringify(noSetups.counts)).toBe(
      '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":0,"testFiles":0}}',
    );
    expect(JSON.stringify(countsOf(reading()))).toBe(
      '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false}',
    );
    const withSetups = verdictOf(reading({ failing: { tests: 1, testFiles: 2 }, failedSetups: 3 }));
    expect(JSON.stringify(withSetups.counts)).toBe(
      '{"revision":4,"testFiles":2,"byClass":{"current":2,"pending":0,"stale":0,"unknown":0},"unlisted":false,"failures":{"tests":1,"testFiles":2,"setups":3}}',
    );
  });
});

describe("unlisted combinations (row 011-476)", () => {
  const cases: [boolean, boolean, boolean, boolean | undefined, boolean, boolean][] = [];
  for (const listingPending of [false, true]) {
    for (const fixed of [false, true]) {
      for (const whole of [false, true]) {
        for (const closuresMayChange of [undefined, false, true] as const) {
          for (const awaitingInstall of [false, true]) {
            const expected =
              (listingPending && (!fixed || whole || closuresMayChange === true)) ||
              awaitingInstall;
            cases.push([
              listingPending,
              fixed,
              whole,
              closuresMayChange,
              awaitingInstall,
              expected,
            ]);
          }
        }
      }
    }
  }

  it.each(cases)(
    "listingPending=%s fixed=%s whole=%s closuresMayChange=%s awaitingInstall=%s -> %s",
    (listingPending, fixed, whole, closuresMayChange, awaitingInstall, expected) => {
      const r = reading({
        listingPending,
        fixed,
        whole,
        ...(closuresMayChange === undefined ? {} : { closuresMayChange }),
        awaitingInstall,
      });
      expect(countsOf(r).unlisted).toBe(expected);
      expect(verdictOf(r).counts.unlisted).toBe(expected);
    },
  );
});

describe("resultOf selectionResult table (row 011-476)", () => {
  const PASSING = verdictOf(reading()).counts;
  const PND = { byClass: { current: 1, pending: 1, stale: 0, unknown: 0 } };
  const FAIL = { failures: { tests: 1, testFiles: 0 } };
  const STALE = { byClass: { current: 1, pending: 0, stale: 1, unknown: 0 } };
  const UNK_F = { byClass: { current: 1, pending: 0, stale: 0, unknown: 1 }, ...FAIL };
  const UNLISTED = { ...PND, unlisted: true };
  type Row = [string, string, Partial<ReadEnd>, Partial<FileVerdict> | undefined];
  const r = (
    name: string,
    word: string,
    end: Partial<ReadEnd> = {},
    counts?: Partial<FileVerdict>,
  ): Row => [name, word, end, counts];

  const rows: Row[] = [
    r("every file current and passing", "pass"),
    r("a current failure", "fail", {}, FAIL),
    r("failure beside unmatched path", "fail", { unmatched: 1 }, FAIL),
    r("failure beside not-run test file", "fail", { notRun: 1 }, FAIL),
    r("focused answer with no failed check", "none: focused", { outcome: "focused" }),
    r("focused answer with a failed check", "fail", { outcome: "focused", focusFailed: true }),
    r("no daemon", "none: no-daemon", { outcome: "no-daemon" }, PND),
    r(
      "lapsed heartbeat beside pending file",
      "none: lapsed",
      { outcome: "timeout", lapsed: true },
      PND,
    ),
    r("lapsed heartbeat beside unstored pass", "none: lapsed", {
      outcome: "timeout",
      lapsed: true,
      passReached: false,
    }),
    r("lapsed heartbeat, every file current", "none: lapsed", { lapsed: true }),
    r("lapsed covered, every file current", "pass", { lapsed: true, lapseCovered: true }),
    r("lapsed covered, current failure", "fail", { lapsed: true, lapseCovered: true }, FAIL),
    r("lapsed covered beside unmatched path", "none: unmatched", {
      lapsed: true,
      lapseCovered: true,
      unmatched: 1,
    }),
    r("no daemon before covered lapse", "none: no-daemon", {
      outcome: "no-daemon",
      lapsed: true,
      lapseCovered: true,
    }),
    r("queued file on hold", "none: on-hold", { outcome: "on-hold" }, PND),
    r("only slow files left for a pause", "none: paused", { outcome: "slow" }),
    r("pass not stored, every file current", "none: unsynced", {
      outcome: "timeout",
      passReached: false,
    }),
    r("pass past the results' revision", "none: unsynced", {
      outcome: "timeout",
      passReached: false,
    }),
    r("snapshot whose sync daemon did not answer", "none: unsynced", {
      outcome: "timeout",
      passReached: false,
    }),
    r(
      "revision not listed beside pending file",
      "none: unlisted",
      { outcome: "timeout" },
      UNLISTED,
    ),
    r(
      "wait unanswered sync, file pending",
      "none: pending",
      { outcome: "timeout", passReached: true },
      PND,
    ),
    r("every file current at deadline, focused run out", "none: pending", { outcome: "timeout" }),
    r("a stale file", "none: not-current", {}, STALE),
    r("a stale/unknown file beside a failure", "none: not-current", {}, UNK_F),
    r("not-run test file beside passing readers", "none: not-run", { notRun: 1, unmatched: 1 }),
    r("unmatched path beside passing files", "none: unmatched", { unmatched: 1 }),
    r("no path selects a file", "none: unmatched", { outcome: "unmatched", unmatched: 1 }),
    r("no path selects a file, one not-run", "none: not-run", {
      outcome: "unmatched",
      unmatched: 1,
      notRun: 1,
    }),
    r("no path selects a file, pending discovery", "none: unlisted", {
      outcome: "unmatched",
      unmatched: 1,
      pendingDiscovery: 1,
    }),
  ];

  it.each(rows)("%s -> %s", (_, expected, endOverride, countsOverride) => {
    const counts = countsOverride === undefined ? PASSING : { ...PASSING, ...countsOverride };
    const got = resultOf(counts, endOf(endOverride));
    const word = got.result === "none" ? `none: ${got.reason}` : got.result;
    expect(word).toBe(expected);
    expect(resultCode(got)).toBe(got.result === "pass" ? 0 : got.result === "fail" ? 1 : 3);
  });
});
