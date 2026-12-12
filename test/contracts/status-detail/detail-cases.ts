import { runtimeFilesLines } from "../../../src/core/status/runtime-files.js";
import { detailLines, hiddenParts } from "../../../src/core/status/status-detail.js";
import { unknownFilesLines, unknownFileText } from "../../../src/core/status/unknown-files.js";
import type { Kinds, TextCase } from "../status-text/case.js";
import { ALIVE, DOWN, IMPORT, NOT_CURRENT_NONE, NOW, snap } from "./snapshot.js";

/*
 * Row 032-21: the `--full` detail block (`detailLines`) and the `More:`
 * line's parts (`hiddenParts`), with the unknown and runtime files' lines,
 * each from the real function. The daemon texts the block calls are row
 * 032-19's (`test/contracts/status-work/`); these cases cover the block's
 * choice among them.
 */

// biome-ignore lint/suspicious/noExplicitAny: the cases are plain JSON in the snapshot's shapes.
type Any = any;

export const DETAIL_KINDS: Kinds = {
  unknownFilesLines: (i) => unknownFilesLines(i.s as Any),
  unknownFileText: (i) => unknownFileText(i.f as Any),
  runtimeFilesLines: (i) => runtimeFilesLines(i.status as Any),
  detailLines: (i) =>
    detailLines(i.s as Any, i.now as number, i.command as string, i.allNotes as boolean),
  hiddenParts: (i) => hiddenParts(i.s as Any, i.command as string),
};

const rows = (
  kind: string,
  list: readonly (readonly [string, Record<string, unknown>])[],
): TextCase[] => list.map(([name, input]) => ({ kind, name, input }));

const ref = (path: string, project = "") => ({ project, path });

const unknownFile = (parts: Record<string, unknown>) => ({
  testFile: ref("test/a.test.ts"),
  ran: false,
  reason: "never run at this key, and nothing queued it",
  samples: [],
  ...parts,
});

const reader = (path: string, project: string, paths: string[], conflicts: unknown[] = []) => ({
  testFile: ref(path, project),
  key: null,
  paths,
  conflicts,
  verified: true,
});

const H = 3_600_000;

const note = (at: number, text: string, parts: Record<string, unknown> = {}) => ({
  at,
  revision: 5,
  text,
  ...parts,
});

const stopped = (at: number, what: string, commands: string[]) =>
  note(at, `stopped ${commands.length} ${what}`, { stopped: { what, commands } });

/** Notes of every kind the folding treats apart. */
const NOTES = [
  note(NOW - 9 * H, "daemon started", { revision: null }),
  note(NOW - 8 * H, "idle exit", { exitOf: "d1" }),
  stopped(NOW - 7 * H, "left by tests", ["node a.js", "B tool", "node a.js"]),
  note(NOW - 6 * H, "idle exit", { exitOf: "d2" }),
  stopped(NOW - 5 * H, "left by tests", ["a tool", "node a.js", "b tool"]),
  stopped(NOW - 4 * H, "orphans", ["sleep 9"]),
  note(NOW - 3 * H, "once exit", { exitOf: "d3" }),
  note(NOW - 2 * H, "idle exit", { exitOf: "d4" }),
  note(NOW - 10 * H, "earlier, listed later", { revision: 0 }),
];

export function detailCases(): TextCase[] {
  return [
    ...rows("unknownFilesLines", [
      ["none", { s: {} }],
      ["all listed", { s: { unknownTestFiles: { total: 1, files: [unknownFile({})] } } }],
      [
        "more",
        {
          s: {
            unknownTestFiles: {
              total: 3,
              files: [unknownFile({}), unknownFile({ testFile: ref("b.test.ts", "web") })],
            },
          },
        },
      ],
      ["two more", { s: { unknownTestFiles: { total: 2, files: [] } } }],
    ]),
    ...rows("unknownFileText", [
      ["no result", { f: unknownFile({}) }],
      [
        "ran, with samples",
        {
          f: unknownFile({
            ran: true,
            reason: "3 runs read new paths",
            samples: ["x.json", "y.json"],
          }),
        },
      ],
      ["no reason", { f: unknownFile({ reason: null, cause: "never-run" }) }],
      ["a reason past 300 units", { f: unknownFile({ reason: `${"x".repeat(298)}😀tail` }) }],
      ["a project", { f: unknownFile({ testFile: ref("a.test.ts", "web") }) }],
    ]),
    ...rows("runtimeFilesLines", [
      ["none", {}],
      ["applied, no readers", { status: { pending: false, readers: [], notes: [] } }],
      [
        "pending, readers and conflicts",
        {
          status: {
            pending: true,
            readers: [
              reader(
                "a.test.ts",
                "web",
                ["db.sqlite", "cache.json"],
                [{ path: "x.lock", reason: "created by a run" }],
              ),
              reader("b.test.ts", "", ["db.sqlite"]),
              reader("c.test.ts", "api", ["db.sqlite"]),
              reader("a.test.ts", "web", ["db.sqlite"]),
              reader("d.test.ts", "Web", ["db.sqlite"]),
            ],
            notes: ["runtimeFiles names db.sqlite"],
          },
        },
      ],
      [
        "ids that collide only by their NUL",
        {
          status: {
            pending: false,
            readers: [
              reader("b", "a\u0000", ["p"]),
              reader("\u0000b", "a", ["p"]),
              reader("c", "", ["p"]),
              reader("d", "", ["p"]),
            ],
            notes: [],
          },
        },
      ],
    ]),
    ...rows("detailLines", [
      ["the base", { s: snap({}), now: NOW, command: "squeal", allNotes: false }],
      [
        "inherited, imports, unknown and runtime files",
        {
          s: snap({
            dirty: null,
            inherited: {
              count: 12,
              sources: [
                {
                  worktreeId: "wt-2",
                  worktreeRoot: "/work/other",
                  commit: "aabbccddeeff",
                  count: 10,
                  fileLevelCount: 2,
                },
                { worktreeId: "wt-3", worktreeRoot: null, commit: null, count: 2 },
              ],
            },
            inheritedFileLevelCount: 2,
            imports: [{ ...IMPORT, notCurrent: { ...NOT_CURRENT_NONE, content: 2 } }],
            importedCount: 40,
            breakdown: {
              currentByOutcome: { pass: 10, fail: 0, skip: 0, unknown: 0 },
              pendingByPhase: { running: 0, queued: 0 },
              testFiles: 4,
              testFilesWithoutChecks: 3,
            },
            testFilesWithoutChecks: { pending: 2, unknown: 1 },
            unknownTestFiles: { total: 1, files: [unknownFile({})] },
            runtimeFiles: {
              pending: false,
              readers: [reader("a.test.ts", "", ["db.sqlite"])],
              notes: [],
            },
            notes: ["status note"],
          }),
          now: NOW,
          command: "npx squeal",
          allNotes: false,
        },
      ],
      [
        "imported, none inherited",
        { s: snap({ importedCount: 3 }), now: NOW, command: "squeal", allNotes: false },
      ],
      [
        "notes folded",
        { s: snap({ daemonNotes: NOTES }), now: NOW, command: "squeal", allNotes: false },
      ],
      [
        "notes all",
        { s: snap({ daemonNotes: NOTES }), now: NOW, command: "squeal", allNotes: true },
      ],
      [
        "alive, two hours",
        {
          s: snap({ daemon: { ...ALIVE, lastHeartbeatAt: NOW - 2 * H } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "alive, short handoff",
        {
          s: snap({
            daemon: {
              ...ALIVE,
              short: { of: "0.1.700", version: "0.1.700", claimed: "0.1.712", since: NOW - 60_000 },
            },
          }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "stopping, handing over",
        {
          s: snap({
            daemon: {
              ...ALIVE,
              stopping: { from: "0.1.700", to: "0.1.712", since: NOW - 75_000, overdue: false },
            },
          }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "down and stopping, overdue",
        {
          s: snap({
            daemon: { ...DOWN, stopping: { from: "0.1.700", since: NOW - 200_000, overdue: true } },
          }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "stopped until start",
        {
          s: snap({ daemon: { ...DOWN, stopped: true, untilStart: true } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "stopped until an edit",
        {
          s: snap({ daemon: { ...DOWN, stopped: true } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "stopped, a start current",
        {
          s: snap({ daemon: { ...DOWN, stopped: true, startingSince: NOW - 5_000 } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "heartbeat late",
        {
          s: snap({ daemon: { ...DOWN, heartbeatLate: { ageMs: 14_000 } } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "heartbeat late, no since",
        {
          s: snap({ daemon: { state: "down", since: null, heartbeatLate: { ageMs: 3 * H } } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "down, never ran",
        {
          s: snap({ daemon: { state: "down", since: null } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "down, starting",
        {
          s: snap({ daemon: { ...DOWN, startingSince: NOW - 2_000 } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "down, start stopped",
        {
          s: snap({ daemon: { ...DOWN, startingSince: NOW - 2_000, startStopped: true } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "died during runs",
        {
          s: snap({
            daemon: {
              ...DOWN,
              died: {
                runs: [
                  { id: "r1", revision: 6, testFiles: [ref("a.test.ts"), ref("b.test.ts", "web")] },
                  { id: "r2", revision: 7, testFiles: [] },
                ],
              },
            },
          }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "died between runs",
        {
          s: snap({ daemon: { ...DOWN, died: { runs: [] } } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "a note at an invalid time",
        {
          s: snap({ daemonNotes: [note(Number.NaN, "x")] }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "a folded note past the range",
        {
          s: snap({ daemonNotes: [stopped(9e15, "w", ["a"]), stopped(NOW, "w", ["a"])] }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "an exit group's first note past the range",
        {
          s: snap({
            daemonNotes: [note(9e15, "e", { exitOf: "a" }), note(NOW, "e", { exitOf: "b" })],
          }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "a down daemon past the range",
        {
          s: snap({ daemon: { state: "down", since: 9e15 } }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
      [
        "folded at -0 and +0",
        {
          s: snap({ daemonNotes: [stopped(0, "w", ["a"]), stopped(-0, "w", ["a"])] }),
          now: NOW,
          command: "squeal",
          allNotes: false,
        },
      ],
    ]),
    ...rows("hiddenParts", [
      ["the base", { s: snap({}), command: "squeal" }],
      [
        "every part",
        {
          s: snap({
            inherited: {
              count: 1,
              sources: [
                { worktreeId: "wt-2", worktreeRoot: null, commit: null, count: 1 },
                { worktreeId: "wt-2", worktreeRoot: null, commit: null, count: 0 },
              ],
            },
            unknownTestFiles: { total: 21, files: [] },
            commitLine: { commit: "abc", text: "t", notDetermined: { count: 2, files: [] } },
            daemonNotes: NOTES,
          }),
          command: "squeal",
        },
      ],
      [
        "several worktrees, one note",
        {
          s: snap({
            inherited: {
              count: 5,
              sources: [
                { worktreeId: "wt-2", worktreeRoot: null, commit: null, count: 2 },
                { worktreeId: "wt-3", worktreeRoot: null, commit: null, count: 3 },
              ],
            },
            notes: ["one"],
          }),
          command: "squeal",
        },
      ],
      [
        "a note at an invalid time",
        { s: snap({ daemonNotes: [note(Number.NaN, "x")] }), command: "squeal" },
      ],
    ]),
  ];
}
