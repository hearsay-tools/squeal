import type { CheckId } from "../../../src/core/types/check.js";
import type { TransitionEntry, ViewEntry } from "../../../src/core/types/delivery.js";
import type { KnownOutcome, KnownState, Transition } from "../../../src/core/types/state.js";

// Per-check facts at the data boundary, not a cursor or a store query.
export type Row = KnownState & {
  history?: Transition[];
  baselineFingerprint?: string;
  born?: number;
  facts?: Pick<
    TransitionEntry,
    "beforeEdits" | "changesInClosure" | "loadAverage" | "testFileFrame" | "flaky" | "retry"
  >;
};
export interface Input {
  name: string;
  states: Row[];
  view?: ViewEntry[];
  peek?: boolean;
  changed?: string[];
  max?: number;
  command?: string;
  mark?: number;
  full?: boolean;
}
const test = (fullName: string, testPath = "x.ts"): CheckId => ({
  kind: "test",
  project: "",
  testPath,
  fullName,
});
function row(check: CheckId, outcome: KnownOutcome, patch: Partial<Row> = {}): Row {
  return {
    worktreeId: "wt",
    check,
    outcome,
    validity: "current",
    pendingPhase: null,
    observedAt: 7,
    commit: null,
    origin: { kind: "own" },
    durationMs: null,
    location: null,
    summary: outcome === "fail" ? "expected 'a'" : null,
    fingerprint: outcome === "fail" ? "A" : null,
    ...patch,
  };
}
const fail = (id: string, patch: Partial<Row> = {}) => row(test(id), "fail", patch);
const pass = (id: string) => row(test(id), "pass");
const told = (s: Row): ViewEntry => ({
  check: s.check,
  outcome: s.outcome,
  fingerprint: s.fingerprint,
  toldAt: 3,
});
const seq = <T>(n: number, f: (i: number) => T) => Array.from({ length: n }, (_, i) => f(i));
const setup: CheckId = { kind: "setup", project: "app", testPath: "" };
const file: CheckId = { kind: "file", project: "app", testPath: "a b.ts" };
const location = { path: "src/helper.ts", line: 2, column: 5 };
const inherited = { kind: "inherited", worktreeId: "peer", commit: "1234567890abcdef" } as const;
const imported = { kind: "imported", importId: "ci", commit: null } as const;
const flaky = {
  from: "fail",
  to: "pass",
  key: "k",
  fromWorktreeId: "wt",
  toWorktreeId: "wt",
  at: 2,
  noEarlierPass: true,
} as const;
const moved = "vitest adapter: the run may have executed bytes no check key names, since ";
const unknown = (id: string, summary: string | null) =>
  row(test(id, `${id}.ts`), "unknown", {
    summary,
    validity: "pending",
    pendingPhase: "queued",
    observedAt: null,
  });
const mixed: Input = {
  name: "rank and effects",
  states: [
    pass("recovered"),
    fail("baseline", { baselineFingerprint: "A" }),
    unknown("u", null),
    fail("changed", { fingerprint: "B" }),
    row(file, "fail"),
    pass("silent"),
    row(setup, "fail"),
    row(test("skipped"), "skip"),
  ],
  view: [
    told(fail("retired")),
    told(pass("lost")),
    told(fail("changed")),
    told(fail("recovered")),
    told(row(file, "pass")),
    told(row(test("u", "u.ts"), "pass")),
  ],
};
function step(
  kind: Transition["kind"],
  from: KnownOutcome,
  to: KnownOutcome,
  toFingerprint: string | null,
): Transition {
  return {
    worktreeId: "wt",
    check: test("h"),
    kind,
    from,
    to,
    fromFingerprint: null,
    toFingerprint,
    revision: 1,
    at: 1,
  };
}
const history = [
  step("to-unknown", "pass", "unknown", null),
  step("first-seen-fail", "unknown", "fail", "A"),
  step("fail-changed", "fail", "fail", "B"),
];
const paths = ["src/a", "src/b", "src/c", "src/d"];
export const cases: Input[] = [
  mixed,
  { name: "seed without notice", states: [pass("x"), row(file, "skip"), unknown("lost", null)] },
  {
    name: "unchanged, skipped or already recovered",
    states: [pass("x"), row(file, "skip"), fail("same")],
    view: [told(pass("x")), told(row(file, "fail")), told(fail("same"))],
  },
  {
    name: "own edit preserves JS units",
    changed: ["a\ud800.ts"],
    states: [
      unknown("x", `${moved}a\ud800.ts changed on disk after this run loaded it (task 001-146)`),
    ],
    view: [told(row(test("x", "x.ts"), "pass"))],
  },
  {
    name: "repeat flake",
    states: [
      fail("xx", { facts: { flaky } }),
      fail("xy", {
        facts: {
          flaky: {
            key: "k",
            from: "pass",
            to: "fail",
            fromWorktreeId: "wt",
            toWorktreeId: "wt",
            at: 2,
          },
        },
      }),
    ],
  },
  {
    name: "collapse with many still failing",
    states: [
      ...seq(9, (i) => pass(`y${i}`)),
      ...seq(11, (i) => row(test(`z${i}`, `z${i}.ts`), "fail")),
    ],
    view: [
      ...seq(9, (i) => told(fail(`y${i}`))),
      ...seq(11, (i) => told(row(test(`z${i}`, `z${i}.ts`), "fail"))),
    ],
  },
  { ...mixed, name: "peek", peek: true },
  { ...mixed, name: "cap", max: 480, command: "'/a b/squeal'" },
  {
    name: "late pass marked",
    mark: 3,
    states: [fail("old", { born: 1 }), fail("new", { born: 4 })],
  },
  {
    name: "missed regression through unknown",
    states: [fail("h", { history, fingerprint: "B" })],
    view: [told(row(test("h"), "unknown"))],
  },
  { name: "unmatched trail", states: [fail("h", { history })] },
  {
    name: "old fingerprint",
    states: [fail("old", { fingerprint: "port <port> @ x" })],
    view: [told(fail("old", { fingerprint: "port 3000 @ x" }))],
  },
  {
    name: "baseline only",
    states: [
      row(setup, "fail", { baselineFingerprint: "A", origin: imported }),
      fail("pass before", {
        baselineFingerprint: "A",
        facts: { beforeEdits: { outcome: "pass" } },
      }),
    ],
  },
  {
    name: "origins and uncertainty",
    full: true,
    command: "/dev/squeal",
    states: [
      fail("a\ud800", {
        validity: "pending",
        origin: inherited,
        location,
        facts: {
          testFileFrame: { path: "x.ts", line: 1 },
          beforeEdits: { outcome: "none", commit: "abcdef123456789" },
          changesInClosure: paths,
        },
      }),
      fail("b", {
        origin: imported,
        validity: "stale",
        facts: {
          beforeEdits: { outcome: "fail", worktreeId: "gone", worktreeRoot: null, commit: null },
          changesInClosure: paths,
        },
      }),
      fail("c", {
        origin: { ...inherited, worktreeId: "gone", commit: null },
        facts: { changesInClosure: [] },
      }),
      fail("d", {
        origin: { ...imported, importId: "other" },
        facts: { beforeEdits: { outcome: "none", commit: null } },
      }),
      fail("empty", { summary: null }),
      fail("also empty", { summary: null }),
    ],
  },
  {
    name: "recovery evidence",
    states: [
      row(test("x"), "pass", {
        validity: "pending",
        origin: inherited,
        facts: { flaky, retry: { reason: "load", outcome: "passed" } },
      }),
      row(test("y"), "pass", { validity: "stale", origin: imported, facts: { flaky } }),
    ],
    view: [told(fail("x")), told(fail("y"))],
  },
  {
    name: "group across files",
    states: seq(14, (i) =>
      row(test(`id${i}`, `a/sub/f${i}.ts`), "fail", {
        origin: inherited,
        location,
        summary: `timed out in 30ms ${"😀".repeat(110)} 'x'\nrest`,
        facts: {
          loadAverage: i + 0.125,
          changesInClosure: paths,
          testFileFrame: { path: `a/sub/f${i}.ts`, line: 5 },
        },
      }),
    ),
  },
  {
    name: "shared summary distinct frames",
    states: seq(6, (i) =>
      row(test(`id${i}`, i % 2 ? "f's.ts" : "f2.ts"), "fail", {
        location,
        facts: { changesInClosure: i % 2 ? paths : [] },
      }),
    ),
  },
  {
    name: "lone units and cap",
    states: [fail(`${"x".repeat(289)}😀tail more`, { summary: `${"x".repeat(296)}😀tail more` })],
  },
  {
    name: "collapsed",
    states: seq(12, (i) => pass(`f${i}`)),
    view: seq(19, (i) => told(fail(`f${i}`))),
  },
  {
    name: "group unknowns",
    states: seq(8, (i) => unknown(`${i}`, "crash")),
    view: seq(8, (i) => told(row(test(`${i}`, `${i}.ts`), i % 2 ? "pass" : "fail"))),
  },
  ...[
    "a.ts changed on disk after this run loaded it (task 001-146)",
    "6 files changed on disk after this run loaded them (task 001-146): a.ts and 5 more; every path: a.ts, b.ts",
  ].map((s, i) => ({
    name: `own ${i}`,
    changed: ["a.ts", "b.ts"],
    states: [unknown("u", `web: ${moved}${s}`), unknown("v", `${moved}${s}\ncrash`)],
    view: ["u", "v"].map((n) => told(row(test(n, `${n}.ts`), "pass"))),
  })),
];
