import { fullSuiteText } from "../../../src/core/state/header.js";
import { revisionText } from "../../../src/core/state/revision-commit.js";
import {
  countedText,
  earlierFailuresLines,
  failureCountText,
  knownFailureCounts,
  notCurrentText,
  partsSuffix,
  splitByValidity,
} from "../../../src/core/status/checks.js";
import { commitHiddenParts, commitLines } from "../../../src/core/status/commit-lines.js";
import { containerLines } from "../../../src/core/status/container-status.js";
import {
  shortCommit,
  statusRevisionText,
  worktreeLine,
} from "../../../src/core/status/identity.js";
import { remoteLines, unlistedText } from "../../../src/core/status/remote-status.js";
import type { CheckId } from "../../../src/core/types/check.js";
import type { Validity } from "../../../src/core/types/state.js";
import type * as T from "../../../src/core/types/status.js";
import type { Kinds, TextCase } from "../status-text/case.js";
import { ALIVE, COUNTS, DOWN, NOW, snap } from "./snapshot.js";

/*
 * Row 032-21: the count lines (`checks.ts`), the revision and worktree
 * lines (`identity.ts`), the full-suite checkpoint (`state/header.ts`), the
 * remote, unlisted and container lines, and the commit line, each from the
 * real function.
 */

// biome-ignore lint/suspicious/noExplicitAny: the cases are plain JSON in the snapshot's shapes.
type Any = any;

export const LINE_KINDS: Kinds = {
  countedText: (i) => countedText(i.count as number, i.label as string, i.fileLevel as number),
  partsSuffix: (i) =>
    partsSuffix(i.count as number, i.fileLevel as number | undefined, i.word as string | undefined),
  failureCountText: (i) => failureCountText(i.checks as CheckId[]),
  splitByValidity: (i) => {
    const split = splitByValidity(i.failures as { validity: Validity; id: string }[]);
    return {
      current: split.current.map((f) => f.id),
      pending: split.pending.map((f) => f.id),
      stale: split.stale.map((f) => f.id),
    };
  },
  knownFailureCounts: (i) => knownFailureCounts(i.failures as { validity: Validity }[]),
  earlierFailuresLines: (i) => earlierFailuresLines(i.counts as T.KnownFailureCounts),
  notCurrentText: (i) => notCurrentText(i.header as Any),
  fullSuiteText: (i) => fullSuiteText(i.header as Any, i.command as string),
  revisionText: (i) => revisionText(i.revision as number, i.commit as Any),
  statusRevisionText: (i) => statusRevisionText(i.s as Any),
  worktreeLine: (i) => worktreeLine(i.s as Any),
  shortCommit: (i) => shortCommit(i.commit as string | null),
  remoteLines: (i) => remoteLines(i.s as Any),
  unlistedText: (i) => unlistedText(i.s as Any, i.fallback as string),
  containerLines: (i) => containerLines(i.s as Any),
  commitLines: (i) => commitLines(i.line as Any, i.full as boolean),
  commitHiddenParts: (i) => commitHiddenParts(i.line as Any),
};

const rows = (
  kind: string,
  list: readonly (readonly [string, Record<string, unknown>])[],
): TextCase[] => list.map(([name, input]) => ({ kind, name, input }));

const test = (path: string, name: string, project = "") => ({
  kind: "test",
  project,
  testPath: path,
  fullName: name,
});
const file = (path: string, project = "") => ({ kind: "file", project, testPath: path });
const setup = (path: string, project = "") => ({ kind: "setup", project, testPath: path });

const header = (parts: Record<string, unknown>) => ({
  revision: 9,
  counts: COUNTS,
  testFileCounts: { current: 4, pending: 0, stale: 0, unknown: 0 },
  daemon: ALIVE,
  ...parts,
});

const nd = (parts: Record<string, unknown>) => ({
  project: "",
  path: "test/a.test.ts",
  through: ["src/a.ts"],
  ...parts,
});

export function lineCases(): TextCase[] {
  return [
    ...rows("countedText", [
      ["zero", { count: 0, label: "passed", fileLevel: 0 }],
      ["no file level", { count: 14, label: "passed" }],
      ["tests and files", { count: 14, label: "passed", fileLevel: 4 }],
      ["one test", { count: 1, label: "running", fileLevel: 0 }],
      ["all files", { count: 3, label: "queued", fileLevel: 3 }],
      ["NaN", { count: Number.NaN, label: "stale", fileLevel: 1 }],
      ["-0", { count: -0, label: "unknown", fileLevel: 0 }],
    ]),
    ...rows("partsSuffix", [
      ["zero", { count: 0, fileLevel: 2 }],
      ["no file level", { count: 5 }],
      ["a word", { count: 5, fileLevel: 2, word: "that did not load" }],
      ["more files than checks", { count: 1, fileLevel: 3 }],
    ]),
    ...rows("failureCountText", [
      ["none", { checks: [] }],
      ["one test", { checks: [test("a.test.ts", "a > b")] }],
      ["each kind", { checks: [test("a.test.ts", "x"), file("b.test.ts"), setup("s.ts", "web")] }],
      ["setups only", { checks: [setup("s.ts"), setup("")] }],
    ]),
    ...rows("splitByValidity", [
      [
        "each validity",
        {
          failures: [
            { validity: "stale", id: "a" },
            { validity: "current", id: "b" },
            { validity: "unknown", id: "c" },
            { validity: "pending", id: "d" },
            { validity: "current", id: "e" },
          ],
        },
      ],
    ]),
    ...rows("knownFailureCounts", [
      ["none", { failures: [] }],
      [
        "each validity",
        {
          failures: ["current", "pending", "stale", "unknown", "current"].map((validity) => ({
            validity,
          })),
        },
      ],
    ]),
    ...rows("earlierFailuresLines", [
      ["none", { counts: { current: 3, pending: 0, stale: 0 } }],
      ["pending", { counts: { current: 0, pending: 2, stale: 0 } }],
      ["stale", { counts: { current: 0, pending: 0, stale: 5 } }],
      ["NaN", { counts: { current: 0, pending: Number.NaN, stale: 0 } }],
    ]),
    ...rows("notCurrentText", [
      ["no file counts", { header: { revision: 9, counts: COUNTS } }],
      ["not listed", { header: header({ testFilesListed: false }) }],
      [
        "not listed, dormant",
        { header: header({ testFilesListed: false, remoteState: "dormant" }) },
      ],
      [
        "not listed, waiting for a lease",
        {
          header: header({
            testFilesListed: false,
            remoteState: "dormant",
            remoteLeaseWait: "local 2/2",
          }),
        },
      ],
      ["all current", { header: header({}) }],
      [
        "no files",
        { header: header({ testFileCounts: { current: 0, pending: 0, stale: 0, unknown: 0 } }) },
      ],
      [
        "one file current",
        { header: header({ testFileCounts: { current: 1, pending: 0, stale: 0, unknown: 0 } }) },
      ],
      ["daemon down", { header: header({ daemon: DOWN }) }],
      ["no daemon", { header: { revision: 9, counts: COUNTS, testFileCounts: COUNTS } }],
      ["feed late", { header: header({ daemon: { ...ALIVE, late: { since: NOW - 30_000 } } }) }],
      ["awaiting install", { header: header({ awaitingInstall: true }) }],
      ["runner part pending", { header: header({ runnerPartPending: true }) }],
      ["dormant and listed", { header: header({ remoteState: "dormant" }) }],
      [
        "dormant, lease wait, listed",
        { header: header({ remoteState: "dormant", remoteLeaseWait: "lan-1 unreachable" }) },
      ],
      [
        "files and tests not current, no phases",
        {
          header: header({
            counts: { current: 20, pending: 30, stale: 60, unknown: 2 },
            fileLevelCounts: { current: 2, pending: 3, stale: 6, unknown: 1 },
            testFileCounts: { current: 2, pending: 2, stale: 6, unknown: 0 },
          }),
        },
      ],
      [
        "by phase, on request",
        {
          header: header({
            counts: { current: 20, pending: 30, stale: 0, unknown: 0 },
            fileLevelCounts: { current: 2, pending: 3, stale: 0, unknown: 0 },
            testFileCounts: { current: 2, pending: 103, stale: 6, unknown: 1 },
            testFilesByPhase: { running: 2, queued: 3, onRequest: 98 },
            testsByPhase: { running: 7, queued: 20 },
            runnerPartPending: true,
            remoteState: "dormant",
          }),
        },
      ],
      [
        "files not current, tests all current",
        { header: header({ testFileCounts: { current: 2, pending: 0, stale: 0, unknown: 3 } }) },
      ],
    ]),
    ...rows("fullSuiteText", [
      [
        "at the revision",
        {
          header: { revision: 7, fullSuite: { atCurrentRevision: true, lastCompletedRevision: 7 } },
          command: "squeal",
        },
      ],
      [
        "never",
        {
          header: {
            revision: 7,
            fullSuite: { atCurrentRevision: false, lastCompletedRevision: null },
          },
          command: "squeal",
        },
      ],
      [
        "since a revision",
        {
          header: {
            revision: 7,
            fullSuite: { atCurrentRevision: false, lastCompletedRevision: 3 },
          },
          command: "npx squeal",
        },
      ],
      [
        "a lane after it",
        {
          header: {
            revision: 7,
            fullSuite: {
              atCurrentRevision: false,
              lastCompletedRevision: 3,
              lane: { lane: "fast", revision: 5 },
            },
          },
          command: "squeal",
        },
      ],
      [
        "a slow lane, never full",
        {
          header: {
            revision: 7,
            fullSuite: {
              atCurrentRevision: false,
              lastCompletedRevision: null,
              lane: { lane: "slow", revision: 6 },
            },
          },
          command: "squeal",
        },
      ],
    ]),
    ...rows("revisionText", [
      ["no commit", { revision: 79 }],
      ["no head", { revision: 79, commit: { head: null, sinceHead: 0, dirty: true } }],
      ["clean", { revision: 79, commit: { head: "1bc146f0aa77", sinceHead: 3, dirty: false } }],
      ["dirty, short head", { revision: 0, commit: { head: "1bc", sinceHead: 0, dirty: true } }],
    ]),
    ...rows("statusRevisionText", [
      ["no commit", { s: snap({}) }],
      ["a commit", { s: snap({ commit: { head: "1bc146f0aa77", sinceHead: 2, dirty: false } }) }],
      [
        "dirty",
        { s: snap({ dirty: true, commit: { head: "1bc146f0aa77", sinceHead: 2, dirty: false } }) },
      ],
      [
        "dirty not known",
        { s: snap({ dirty: null, commit: { head: "1bc146f0aa77", sinceHead: 2, dirty: true } }) },
      ],
      ["moved, no commit", { s: snap({ dirty: null, head: "ffee00112233", headMovedSince: 7 }) }],
      ["moved, no head", { s: snap({ dirty: null, head: null, headMovedSince: 7 }) }],
      [
        "no head, a commit",
        {
          s: snap({ head: null, dirty: null, commit: { head: null, sinceHead: 1, dirty: false } }),
        },
      ],
    ]),
    ...rows("worktreeLine", [
      ["clean", { s: snap({}) }],
      ["dirty, observed missing", { s: snap({ dirty: true, dirtyObservedAt: undefined }) }],
      ["dirty, observed null", { s: snap({ dirty: true, dirtyObservedAt: null }) }],
      ["no commit", { s: snap({ head: null, dirty: null }) }],
      ["moved, alive", { s: snap({ dirty: null, headMovedSince: 6 }) }],
      ["moved, down", { s: snap({ dirty: null, headMovedSince: 6, daemon: DOWN }) }],
      [
        "moved, heartbeat late",
        {
          s: snap({
            dirty: null,
            headMovedSince: 6,
            daemon: { ...DOWN, heartbeatLate: { ageMs: 14_000 } },
          }),
        },
      ],
      ["not known, alive", { s: snap({ dirty: null }) }],
      ["not known, down", { s: snap({ dirty: null, daemon: DOWN }) }],
      [
        "not known, heartbeat late",
        { s: snap({ dirty: null, daemon: { ...DOWN, heartbeatLate: { ageMs: 1 } } }) },
      ],
      ["a lone surrogate in the root", { s: snap({ worktreeRoot: "/work/\ud800" }) }],
    ]),
    ...rows("shortCommit", [
      ["none", { commit: null }],
      ["long", { commit: "1bc146f0aa77" }],
      ["short", { commit: "1bc" }],
      ["a pair cut", { commit: "abcdef😀" }],
    ]),
    ...rows("remoteLines", [
      ["none", { s: {} }],
      ["a line", { s: { remote: "lan-1 ready: 2 runs" } }],
      [
        "idle released",
        { s: { remote: "remote machine released after 5 min idle; the next run claims one" } },
      ],
    ]),
    ...rows("unlistedText", [
      ["starting", { s: {}, fallback: "Squeal is still starting." }],
      [
        "listing failed",
        { s: { listingFailed: "remote refused", remoteState: "dormant" }, fallback: "x" },
      ],
      ["dormant, no remote", { s: { remoteState: "dormant" }, fallback: "x" }],
      [
        "dormant",
        {
          s: { remoteState: "dormant", remote: "lan-1 dormant: starts on first code edit" },
          fallback: "x",
        },
      ],
      [
        "lease wait",
        {
          s: {
            remoteState: "dormant",
            remote: "stack dormant: waiting for lease: local 2/2, lan-1 unreachable",
          },
          fallback: "x",
        },
      ],
      [
        "lease wait, empty pools",
        {
          s: { remoteState: "dormant", remote: "stack dormant: waiting for lease: " },
          fallback: "x",
        },
      ],
      [
        "lease wait over two lines",
        {
          s: { remoteState: "dormant", remote: "stack dormant: waiting for lease: a\nb" },
          fallback: "x",
        },
      ],
      [
        "lease wait after a tab",
        {
          s: { remoteState: "dormant", remote: "stack\tdormant: waiting for lease: a" },
          fallback: "x",
        },
      ],
      [
        "lease wait, no first word",
        { s: { remoteState: "dormant", remote: " dormant: waiting for lease: a" }, fallback: "x" },
      ],
      [
        "lease wait after a no-break space",
        {
          s: { remoteState: "dormant", remote: "st ack dormant: waiting for lease: a" },
          fallback: "x",
        },
      ],
      [
        "lease wait, lone surrogates",
        {
          s: { remoteState: "dormant", remote: "\udc00 dormant: waiting for lease: \ud800" },
          fallback: "x",
        },
      ],
      [
        "not dormant, a lease line",
        { s: { remote: "stack dormant: waiting for lease: a" }, fallback: "fallback" },
      ],
    ]),
    ...rows("containerLines", [
      ["none", { s: {} }],
      ["a line", { s: { containers: "container backend (ready, build-content)" } }],
    ]),
    ...rows("commitLines", [
      ["none", { full: true }],
      [
        "the line",
        { line: { commit: "abc", text: "Commit abc: 3 test files passed" }, full: true },
      ],
      [
        "not full",
        {
          line: { commit: "abc", text: "Commit abc", notDetermined: { count: 2, files: [nd({})] } },
          full: false,
        },
      ],
      [
        "full, none kept",
        {
          line: { commit: "abc", text: "Commit abc", notDetermined: { count: 0, files: [] } },
          full: true,
        },
      ],
      [
        "full, each file",
        {
          line: {
            commit: "abc",
            text: "Commit abc",
            notDetermined: {
              count: 9,
              files: [
                nd({}),
                nd({ project: "web", through: ["src/a.ts", "src/b.ts", "src/c.ts"] }),
                nd({ deleted: true }),
                nd({ through: [] }),
                nd({ through: ["src/a.ts"], more: 2 }),
                nd({ through: ["src/a.ts", "src/b.ts"], unanswered: ["src/b.ts"] }),
                nd({
                  through: ["src/a.ts", "src/b.ts"],
                  unanswered: ["src/a.ts", "src/b.ts"],
                  more: 1,
                }),
                nd({ through: ["src/a.ts"], unanswered: ["src/z.ts"], more: 0 }),
                nd({ through: ["src/a.ts"], unanswered: [], more: 1 }),
              ],
            },
          },
          full: true,
        },
      ],
      [
        "full, one more",
        {
          line: { commit: "abc", text: "Commit abc", notDetermined: { count: 2, files: [nd({})] } },
          full: true,
        },
      ],
    ]),
    ...rows("commitHiddenParts", [
      ["none", {}],
      ["no files", { line: { commit: "abc", text: "Commit abc" } }],
      ["zero", { line: { commit: "abc", text: "t", notDetermined: { count: 0, files: [] } } }],
      ["one", { line: { commit: "abc", text: "t", notDetermined: { count: 1, files: [] } } }],
      [
        "several",
        { line: { commit: "abc", text: "t", notDetermined: { count: 30, files: [nd({})] } } },
      ],
    ]),
  ];
}
