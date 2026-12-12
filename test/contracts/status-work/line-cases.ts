import { noResultsText } from "../../../src/core/delivery/header.js";
import { delaysLines } from "../../../src/core/status/feed-late.js";
import { focusedLines } from "../../../src/core/status/focused.js";
import { holdLines } from "../../../src/core/status/holds.js";
import { phaseLines } from "../../../src/core/status/phase-files.js";
import { slowSlotLines } from "../../../src/core/status/slot-holders.js";
import { atText } from "../../../src/core/status/test-frame.js";
import type { SourceLocation, TestFileFrame } from "../../../src/core/types/common.js";
import type { StatusHold } from "../../../src/core/types/standing.js";
import type { StatusSnapshot } from "../../../src/core/types/status.js";
import type { Kinds, TextCase } from "../status-text/case.js";
import { T } from "./daemon-cases.js";
import { HOLDS, SLOTS, T2 } from "./fixtures.js";

/*
 * Row 032-19: the work lines `formatStatus` prints in its order: the holds,
 * the delay sentence, `noResultsText`, the focused runs (with `atText`), the
 * slow slot and the running and queued files.
 */

type In = Record<string, unknown>;
const snapshot = (i: In) => i.snapshot as StatusSnapshot;

export const LINE_KINDS: Kinds = {
  holdLines: (i) => holdLines(i.holds as StatusHold[] | undefined, i.command as string),
  delaysLines: (i) => delaysLines(snapshot(i), i.command as string),
  noResultsText: (i) => noResultsText(i.command as string),
  atText: (i) => atText(i.location as SourceLocation, i.frame as TestFileFrame | undefined),
  focusedLines: (i) => focusedLines(snapshot(i), i.full as boolean),
  slowSlotLines: (i) => slowSlotLines(snapshot(i)),
  phaseLines: (i) => phaseLines(snapshot(i)),
};

const WARSAW = "Europe/Warsaw";
const c = (kind: string, name: string, input: In, tz?: string): TextCase =>
  tz === undefined ? { kind, name, input } : { kind, name, input, tz };

const alive = { state: "alive", lastHeartbeatAt: T };
const base = { revision: 7, daemon: alive };
const ref = (path: string, project = "") => ({ project, path });

const testCheck = (path: string, fullName: string) => ({
  kind: "test",
  project: "",
  testPath: path,
  fullName,
});

const fail = (fullName: string, over: In = {}) => ({
  check: testCheck("test/a.test.ts", fullName),
  name: `test/a.test.ts > ${fullName}`,
  outcome: "fail",
  durationMs: 3,
  summary: "expected 1 to be 2",
  location: { path: "test/a.test.ts", line: 4, column: 9 },
  ...over,
});

const focused = (over: In = {}): In => ({
  testFile: ref("test/a.test.ts"),
  key: "k-1",
  revision: 4,
  texts: ["login", 'says "hi"'],
  runId: "r-1",
  logDir: "/logs/r-1",
  startedAt: T,
  endedAt: T + 7_800,
  durationMs: 7_800,
  end: "completed",
  reason: null,
  collected: 78,
  matched: 2,
  checks: [fail("login works"), fail("login fails")],
  more: 0,
  applies: true,
  phase: "running",
  ...over,
});

const FOCUSED: Record<string, In[]> = {
  "none applies": [focused({ applies: false })],
  "running, its own run queued": [
    focused({ endedAt: null, durationMs: null, end: null, phase: "queued" }),
  ],
  "completed, no match, nothing collected": [focused({ matched: 0, collected: null, checks: [] })],
  "completed, no match, one collected": [focused({ matched: 0, collected: 1, checks: [] })],
  "completed, two of two FAIL": [focused({})],
  "completed, counted outcomes, five fail of nine": [
    focused({
      outcomes: { pass: 3, fail: 5, skip: 1 },
      checks: [fail("a"), fail("b"), fail("c"), fail("d"), { ...fail("e"), outcome: "pass" }],
      more: 4,
    }),
  ],
  "completed, kept checks and more not kept": [
    focused({ checks: [fail("a"), { ...fail("b"), outcome: "skip" }], more: 3, matched: 5 }),
  ],
  "completed, one check, none failing": [
    focused({ checks: [{ ...fail("a"), outcome: "pass" }], matched: 1 }),
  ],
  "crashed with a reason": [focused({ end: "crashed", reason: "the worker exited (code 1)" })],
  "timed out, no checks": [focused({ end: "timed-out", reason: null, checks: [], matched: null })],
  "discarded, counted": [focused({ end: "discarded", outcomes: { pass: 0, fail: 0, skip: 1 } })],
  "ended with no end recorded": [focused({ end: null, reason: "r" })],
  "a payload before the phase, named running": [
    focused({ phase: undefined, testFile: ref("test/b.test.ts", "web") }),
  ],
  "a payload before the phase, not named": [focused({ phase: undefined })],
  "not queued": [focused({ phase: null })],
  "five apply, newest first, two not shown": [1, 2, 3, 4, 5].map((n) =>
    focused({ testFile: ref(`test/f${n}.test.ts`), revision: n }),
  ),
};

const FULL_CHECKS: In[] = [
  fail("with all"),
  fail("no summary", { summary: null }),
  fail("an empty summary", { summary: "", location: null }),
  {
    check: { kind: "file", project: "web", testPath: "test/a.test.ts" },
    name: "[web] test/a.test.ts (file-level)",
    outcome: "fail",
    durationMs: 0,
    summary: "SyntaxError",
    location: null,
  },
  { ...fail("skipped"), outcome: "skip", summary: null, location: null },
  {
    ...fail("passed"),
    outcome: "pass",
    summary: "x",
    location: { path: "\ud800.ts", line: 1, column: 0 },
  },
];

const phases = (over: In): In => ({
  running: { files: [], omitted: 0 },
  queued: { files: [], omitted: 0 },
  ...over,
});

const files = (n: number, from = 0) =>
  Array.from({ length: n }, (_, i) => ref(`test/q${from + i}.test.ts`, i % 3 === 2 ? "web" : ""));

const fly = (path: string, phase: unknown, over: In = {}) =>
  focused({ testFile: ref(path), endedAt: null, end: null, phase, texts: [path], ...over });

const PHASES: Record<string, In> = {
  "no files": { pendingTestFiles: phases({}) },
  "two running": { pendingTestFiles: phases({ running: { files: files(2), omitted: 0 } }) },
  "one queued": { pendingTestFiles: phases({ queued: { files: files(1), omitted: 0 } }) },
  "twelve running, three omitted; seven queued, a hundred omitted": {
    pendingTestFiles: phases({
      running: { files: files(12), omitted: 3 },
      queued: { files: files(7, 20), omitted: 100 },
      onRequest: { files: files(1, 40), omitted: 0 },
    }),
  },
  "only omitted": { pendingTestFiles: phases({ queued: { files: [], omitted: 4 } }) },
  "focused runs in flight move between the lines": {
    pendingTestFiles: phases({
      running: { files: files(1), omitted: 0 },
      queued: { files: files(3, 20), omitted: 1 },
    }),
    focused: [
      fly("test/q20.test.ts", "queued"),
      fly("test/q99.test.ts", "queued"),
      fly("test/q98.test.ts", "queued"),
      fly("test/q21.test.ts", undefined),
      fly("test/q97.test.ts", undefined),
      fly("test/q0.test.ts", "running"),
      fly("test/q96.test.ts", null),
      fly("test/q22.test.ts", "queued", { applies: false }),
      fly("test/q22.test.ts", "queued", { endedAt: T2 }),
      fly("test/q0.test.ts", "running", { texts: ["the later mark"] }),
    ],
  },
};

export function lineCases(): TextCase[] {
  const sq = "squeal";
  return [
    c("holdLines", "none read", { command: sq }),
    c("holdLines", "none", { holds: [], command: sq }),
    ...Object.entries(HOLDS).map(([name, hold]) =>
      c("holdLines", name, { holds: [hold], command: "npx squeal" }, WARSAW),
    ),
    c("holdLines", "every hold", { holds: Object.values(HOLDS), command: sq }, WARSAW),
    c("holdLines", "in UTC", { holds: [HOLDS["command with a pid"]], command: sq }, "UTC"),
    ...(
      [
        ["no delay", {}],
        ["a listing pending, no runner known", { runnerPartPending: true }],
        ["a listing pending, one runner", { runnerPartPending: true, listingRunners: ["Vitest"] }],
        ["a listing not pending", { runnerPartPending: false, listingRunners: ["Vitest"] }],
        ["a late feed", { daemon: { ...alive, late: { since: T } } }],
        [
          "both, two runners",
          {
            daemon: { ...alive, late: { since: T2 } },
            runnerPartPending: true,
            listingRunners: ["Vitest", "pytest"],
          },
        ],
        [
          "both, no runner known",
          { daemon: { ...alive, late: { since: T } }, runnerPartPending: true },
        ],
        [
          "a down daemon is never late",
          {
            daemon: { state: "down", since: T },
            runnerPartPending: true,
            listingRunners: ["a", "b", "c"],
          },
        ],
      ] as const
    ).map(([name, over]) =>
      c("delaysLines", name, { snapshot: { ...base, ...over }, command: sq }),
    ),
    c("noResultsText", "squeal", { command: sq }),
    c("noResultsText", "a longer command", { command: "npx squeal" }),
    c("atText", "no frame", { location: { path: "src/a.ts", line: 12, column: 5 } }),
    c("atText", "a frame with a column", {
      location: { path: "src/a.ts", line: 12, column: 5 },
      frame: { path: "test/a.test.ts", line: 40, column: 3 },
    }),
    c("atText", "a frame without a column", {
      location: { path: "src/\ud800.py", line: 1, column: 0 },
      frame: { path: "tests/test_a.py", line: 7 },
    }),
    c("focusedLines", "none read", { snapshot: base, full: false }),
    ...Object.entries(FOCUSED).flatMap(([name, entries]) =>
      [false, true].map((full) =>
        c(
          "focusedLines",
          `${name}${full ? ", full" : ""}`,
          {
            snapshot: {
              ...base,
              focused: entries,
              pendingTestFiles: phases({
                running: { files: [ref("test/b.test.ts", "web")], omitted: 0 },
              }),
            },
            full,
          },
          WARSAW,
        ),
      ),
    ),
    c("focusedLines", "every kind of check line, full", {
      snapshot: { ...base, focused: [focused({ checks: FULL_CHECKS, more: 2 })] },
      full: true,
    }),
    c("slowSlotLines", "none read", { snapshot: base }),
    ...Object.entries(SLOTS).map(([name, slot]) =>
      c("slowSlotLines", name, { snapshot: { ...base, slowSlot: slot } }),
    ),
    c("phaseLines", "none read", { snapshot: base }),
    ...Object.entries(PHASES).map(([name, over]) =>
      c("phaseLines", name, { snapshot: { ...base, ...over } }),
    ),
  ];
}
