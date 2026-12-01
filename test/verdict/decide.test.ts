import { describe, expect, it } from "vitest";
import {
  type FileClass,
  type StatesTally,
  worktreeStatesOf,
} from "../../src/core/state/file-class.js";
import type { CheckId } from "../../src/core/types/check.js";
import type { KnownState } from "../../src/core/types/state.js";
import type { StatusHeader } from "../../src/core/types/status.js";
import type { Store } from "../../src/core/types/store.js";
import type { TestFileKeyRecord } from "../../src/core/types/store-records.js";
import type { FullReading, ReadEnd, Verdict } from "../../src/core/types/verdict.js";
import {
  answersOf,
  classFrom,
  codeOf,
  countsOf,
  fileAnswer,
  gapOf,
  verdictOf,
} from "../../src/core/verdict/decide.js";
import { readingOf } from "../../src/core/verdict/reads.js";
import {
  A,
  A_NO_KEY,
  A_Q,
  A_R,
  file,
  keyRow,
  knownState,
  pass,
  REV,
  reading,
  ref,
  tally,
  WT,
} from "./decide-fixture.js";

/*
 * Row 011-476 (split under 011-477, review 0.1.711 N1): pure table tests for
 * file answers and counts in `src/core/verdict/decide.ts`.
 * Imports no store and no fixture that opens one.
 */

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

describe("classFrom (row 011-478)", () => {
  const rows: [string, TestFileKeyRecord | undefined, readonly KnownState[], FileClass][] = [
    ["current test without setup", A, [knownState("test", "current")], "current"],
    ["stale test without setup", A, [knownState("test", "stale")], "stale"],
    ["pending test without setup", A, [knownState("test", "pending")], "pending"],
    ["empty own is unknown", A, [], "unknown"],
    ["queued row with current test is pending", A_Q, [knownState("test", "current")], "pending"],
    ["undefined row is unknown", undefined, [knownState("test", "current")], "unknown"],
    [
      "pending setup beside current test stays current",
      A,
      [knownState("test", "current"), knownState("setup", "pending", "fail")],
      "current",
    ],
    [
      "stale setup beside current test stays current",
      A,
      [knownState("test", "current"), knownState("setup", "stale", "fail")],
      "current",
    ],
    [
      "pending setup beside stale test stays stale",
      A,
      [knownState("test", "stale"), knownState("setup", "pending", "fail")],
      "stale",
    ],
    ["only a current setup at path is unknown", A, [knownState("setup", "current")], "unknown"],
  ];

  it.each(rows)("%s", (_, row, own, expected) => {
    expect(classFrom(row, own)).toBe(expected);
  });
});

describe("verdictOf whole verdict table (row 011-476)", () => {
  const zero = { tests: 0, testFiles: 0 };
  const two = { current: 2, pending: 0, stale: 0, unknown: 0 };
  const bothPass = [
    { testFile: ref("a.test.ts"), state: "current" as const, verdict: "pass" as const },
    { testFile: ref("b.test.ts"), state: "current" as const, verdict: "pass" as const },
  ];

  const setupDefault: CheckId = { kind: "setup", project: "", testPath: "test/global-setup.ts" };
  const cases: [string, FullReading, ReadEnd | undefined, Verdict][] = [
    [
      "all current and passing (default end)",
      reading(),
      undefined,
      {
        files: bothPass,
        counts: { revision: REV, testFiles: 2, byClass: two, unlisted: false, failures: zero },
        gap: null,
        setups: [],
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
        setups: [],
        result: { result: "fail" },
        code: 1,
      },
    ],
    [
      "failed global setup fails passing files and adds setups key",
      reading({ failedSetupChecks: [setupDefault] }),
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
        setups: [setupDefault],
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
        setups: [],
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
        setups: [],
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

describe("answersOf and verdictOf with untaken asked runs (row 011-477)", () => {
  const idOf = (path: string) => `\0${path}`;
  const passB = { testFile: ref("b.test.ts"), state: "current" as const, verdict: "pass" as const };
  const askedA = { testFile: ref("a.test.ts"), state: "pending" as const, asked: true as const };
  const onePending = {
    revision: REV,
    testFiles: 2,
    byClass: { current: 1, pending: 1, stale: 0, unknown: 0 },
    unlisted: false,
    failures: { tests: 0, testFiles: 0 },
  };
  const rows: [string, FullReading, ReadonlySet<string>, ReturnType<typeof answersOf>][] = [
    [
      "untaken stale file is pending and asked, counted once",
      reading({
        files: [file("a.test.ts", A, tally({ stale: 1 }, { pass: 1 })), pass("b.test.ts")],
      }),
      new Set([idOf("a.test.ts")]),
      { files: [askedA, passB], counts: onePending, gap: "pending", setups: [] },
    ],
    [
      "untaken unknown file is pending and asked, counted once",
      reading({ files: [file("a.test.ts", A_NO_KEY, undefined), pass("b.test.ts")] }),
      new Set([idOf("a.test.ts")]),
      { files: [askedA, passB], counts: onePending, gap: "pending", setups: [] },
    ],
    [
      "untaken leftOut file is pending, asked, and counted",
      reading({
        files: [file("a.test.ts", A, tally({ stale: 1 }, { pass: 1 }), true), pass("b.test.ts")],
      }),
      new Set([idOf("a.test.ts")]),
      { files: [askedA, passB], counts: onePending, gap: "pending", setups: [] },
    ],
    [
      "untaken id not in reading is ignored",
      reading(),
      new Set([idOf("missing.test.ts")]),
      {
        files: [{ testFile: ref("a.test.ts"), state: "current", verdict: "pass" }, passB],
        counts: { ...onePending, byClass: { current: 2, pending: 0, stale: 0, unknown: 0 } },
        gap: null,
        setups: [],
      },
    ],
  ];

  it.each(rows)("%s", (_, input, untaken, expected) => {
    const got = answersOf(input, untaken);
    expect(got).toEqual(expected);
    const full = verdictOf(input, undefined, untaken);
    expect(full.files).toEqual(expected.files);
    expect(full.counts).toEqual(expected.counts);
    expect(full.gap).toBe(expected.gap);
    expect(full.setups).toEqual(expected.setups);
  });
});

describe("failedSetupChecks and Answers.setups (row 011-479)", () => {
  const setup = (testPath: string, project = ""): CheckId => ({
    kind: "setup",
    project,
    testPath,
  });
  const setupState = (check: CheckId, outcome: KnownState["outcome"] = "fail"): KnownState => ({
    ...knownState("setup", "current", outcome),
    check,
  });
  const header = {
    revision: REV,
    counts: { current: 1, pending: 0, stale: 0, unknown: 0 },
    testFilesWithoutChecks: { pending: 0, unknown: 0 },
  } as StatusHeader;
  const unusedStore = {} as Store;
  const keys = [A];
  const s1 = setup("test/second-setup.ts");
  const s2 = setup("test/first-setup.ts");
  const sOther = setup("other/global-setup.ts", "other");
  const sPass = setup("test/ok-setup.ts");

  const rows: [
    string,
    readonly KnownState[],
    readonly ReturnType<typeof ref>[] | null,
    CheckId[],
  ][] = [
    [
      "none: no failed setup",
      [knownState("test", "current"), setupState(sPass, "pass")],
      [ref("a.test.ts")],
      [],
    ],
    [
      "none: failed setup of another project",
      [knownState("test", "current"), setupState(sOther)],
      [ref("a.test.ts")],
      [],
    ],
    [
      "one: failed setup of selected file's project",
      [knownState("test", "current"), setupState(s1)],
      [ref("a.test.ts")],
      [s1],
    ],
    [
      "two in notable's order, skipping other project and passing setup",
      [
        knownState("test", "current"),
        setupState(s1),
        setupState(sOther),
        setupState(sPass, "pass"),
        setupState(s2),
      ],
      [ref("a.test.ts")],
      [s1, s2],
    ],
    [
      "whole-worktree set includes failed setups of any project in notable's order",
      [knownState("test", "current"), setupState(sOther), setupState(s1)],
      null,
      [sOther, s1],
    ],
  ];

  it.each(rows)("%s", (_, statesList, files, expected) => {
    const r = readingOf(
      unusedStore,
      WT,
      { states: worktreeStatesOf(statesList), keys, header },
      files,
      files !== null,
    );
    expect(r.failedSetupChecks).toEqual(expected);
    expect(r.failedSetups).toBe(expected.length);
    const answers = answersOf(r);
    expect(answers.setups).toEqual(expected);
    expect(answers.counts.failures.setups).toBe(expected.length > 0 ? expected.length : undefined);
  });
});
