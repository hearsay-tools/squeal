import type {
  BatchPlace,
  FileOverrun,
  LastYield,
  SlowSlotHolders,
  StatusHold,
} from "../../../src/core/types/standing.js";
import { T } from "./daemon-cases.js";

/*
 * Row 032-19: the values several kinds of `work.jsonl` share, around Warsaw's
 * 2026-10-25 fall-back change: `T` is 02:30 CEST, `T2` 02:30 CET an hour later.
 */

export const T2 = T + 3_600_000;

/** `record[key]`, which must be there: a case names only fixtures that exist. */
export function at<V>(record: Readonly<Record<string, V>>, key: string): V {
  const value = record[key];
  if (value === undefined) throw new Error(`no fixture ${key}`);
  return value;
}

const file = (n: number) => `test/t${n}.test.ts`;

export const SLOTS: Record<string, SlowSlotHolders> = {
  none: { permits: 1, holders: [] },
  "one live, own": {
    permits: 1,
    holders: [
      {
        kind: "live",
        permits: 1,
        pid: 4242,
        worktreeId: "w-1",
        root: "/wt/a",
        self: true,
        since: T,
        heldMs: 61_000,
      },
    ],
  },
  "one live elsewhere, running two of five": {
    permits: 1,
    holders: [
      {
        kind: "live",
        permits: 1,
        pid: 7,
        worktreeId: "w-2",
        root: "/wt/b",
        since: T,
        heldMs: 3_600_000,
        running: ["a.test.ts", "b.test.ts"],
        pending: 5,
      },
    ],
  },
  "one live of another repository, pending only": {
    permits: 1,
    holders: [
      {
        kind: "live",
        permits: 1,
        pid: 8,
        worktreeId: "w-9",
        root: null,
        since: T,
        heldMs: 500,
        pending: 1,
      },
    ],
  },
  "one stale": {
    permits: 1,
    holders: [
      {
        kind: "stale",
        permits: 1,
        pid: 9,
        worktreeId: "w-3",
        root: "/wt/c",
        since: T,
        heldMs: 7_260_000,
      },
    ],
  },
  "one missing": { permits: 1, holders: [{ kind: "missing", permits: 1 }] },
  "one unreadable": { permits: 1, holders: [{ kind: "unreadable", permits: 1 }] },
  "several permits, mixed": {
    permits: 4,
    holders: [
      {
        kind: "live",
        permits: 2,
        pid: 1,
        worktreeId: "w-1",
        root: "/wt/a",
        since: T,
        heldMs: 1_000,
        running: ["a.test.ts", "b.test.ts", "c.test.ts"],
        pending: 2,
      },
      { kind: "missing", permits: 1 },
      { kind: "unreadable", permits: 1 },
    ],
  },
  "two holders of one permit, running one, pending NaN": {
    permits: 1,
    holders: [
      {
        kind: "live",
        permits: 1,
        pid: 1,
        worktreeId: "w-1",
        root: "/wt/a",
        since: T,
        heldMs: 1_000,
        running: ["a.test.ts"],
        pending: Number.NaN,
      },
      {
        kind: "stale",
        permits: 1,
        pid: 2,
        worktreeId: "w-2",
        root: null,
        self: true,
        since: T,
        heldMs: 0,
      },
    ],
  },
  "held since before the fall-back change": {
    permits: 2,
    holders: [
      {
        kind: "live",
        permits: 1,
        pid: 3,
        worktreeId: "w-1",
        root: "/wt/a",
        since: T,
        heldMs: T2 + 60_000 - T,
        running: [],
      },
    ],
  },
};

const merge = (paths: string[], pathCount: number): StatusHold => ({
  cause: "merge",
  since: T,
  revision: 9,
  paths,
  pathCount,
});

export const HOLDS: Record<string, StatusHold> = {
  "merge, one path": merge(["helper.ts"], 1),
  "merge, three paths": merge(["a", "b", "c"], 3),
  "merge, five of seven paths": merge(["a", "b", "c", "d", "e"], 7),
  "merge, a count below the paths": merge(["a", "b"], 1),
  "command with a pid": {
    cause: "command",
    since: T,
    command: "npm run gate",
    pid: 4242,
    until: T2,
  },
  "command without a pid": {
    cause: "command",
    since: T,
    command: "make 'x'",
    pid: null,
    until: T2,
  },
  "command expired, placed locally": {
    cause: "command",
    since: T,
    command: "npm test",
    pid: 1,
    until: T2,
    expired: true,
    gone: true,
    placement: "local",
  },
  "command gone, on a remote machine": {
    cause: "command",
    since: T,
    command: "npm test",
    pid: 1,
    until: T2,
    gone: true,
    placement: "remote",
  },
  "command on remote m-1": {
    cause: "command",
    since: T,
    command: "npm test",
    pid: null,
    until: T2,
    placement: "remote",
    remoteMachineId: "m-1",
  },
};

const lastYield = (over: Partial<LastYield>): LastYield => ({
  at: T,
  runId: "r-1",
  to: "promoted",
  rule: "remainder",
  remainderMs: 199_400,
  lane: "vitest",
  files: [{ project: "", path: file(1) }],
  runStartedAt: T - 1_400,
  runEndedAt: T + 100,
  ...over,
});

export const LAST_YIELDS: Record<string, LastYield> = {
  "one file, ended": lastYield({}),
  "four files, still stopping, to an edit": lastYield({
    files: [1, 2, 3, 4].map((n) => ({ project: "", path: file(n) })),
    runEndedAt: null,
    to: "edit",
  }),
  "overrun rule, to the runner part": lastYield({
    rule: "overrun",
    to: "runner",
    runStartedAt: T2,
  }),
  "a remainder rounding to -0": lastYield({ remainderMs: -400, runEndedAt: T - 5_000 }),
};

const overrun = (over: Partial<FileOverrun>): FileOverrun => ({
  path: "test/slow one.test.ts",
  ranMs: 242_000,
  usualMs: 400,
  since: T,
  deadline: T2,
  ...over,
});

export const OVERRUNS: Record<string, FileOverrun> = {
  "600x a 0.4 s usual": overrun({}),
  "no usual time": overrun({ usualMs: null, deadline: null }),
  "a usual of 0": overrun({ usualMs: 0, laneWaits: "either" }),
  "a negative usual": overrun({ usualMs: -5, laneWaits: "it" }),
  "a usual of 50 ms": overrun({ usualMs: 50 }),
  "a usual of 0.3 ms": overrun({ usualMs: 0.3 }),
  "a usual of 99.5 ms": overrun({ usualMs: 99.5 }),
  "a usual of 9999 ms": overrun({ usualMs: 9_999 }),
  "a usual of 10 s": overrun({ usualMs: 10_000, ranMs: 1_234_567 }),
  "12,000x": overrun({ usualMs: 10, ranMs: 123_456 }),
  "1,000x exactly": overrun({ usualMs: 1, ranMs: 1_000 }),
  "999.5x": overrun({ usualMs: 2, ranMs: 1_999 }),
  "a ratio of 1.2e22": overrun({ usualMs: 1e-20, ranMs: 120 }),
  "a ratio of 1e308": overrun({ usualMs: 1e-300, ranMs: 1e8 }),
  "a ratio rounding to Infinity": overrun({ usualMs: 1, ranMs: 1.79e308 }),
  "a ratio of Infinity": overrun({ usualMs: 1e-320, ranMs: 1e300 }),
  "a ratio below one": overrun({ usualMs: 1_000, ranMs: 400 }),
  "a ran time of -0": overrun({ ranMs: -0 }),
  "a negative ran time": overrun({ ranMs: -3_000 }),
  "NaN ran time": overrun({ ranMs: Number.NaN }),
  "NaN usual": overrun({ usualMs: Number.NaN }),
};

export const BATCHES: Record<string, BatchPlace> = {
  "the only batch, not started": { position: 1, of: 1, files: 55, estimatedEnd: null },
  "the only batch, running": { position: 1, of: 1, files: 1, estimatedEnd: T2 },
  "batch 1 of 3, not started": { position: 1, of: 3, files: 55, estimatedEnd: null },
  "batch 2 of 3": { position: 2, of: 3, files: 4, estimatedEnd: null },
  "batch 2 of 3, running": { position: 2, of: 3, files: 1, estimatedEnd: T },
};
