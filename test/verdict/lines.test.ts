import { describe, expect, it } from "vitest";
import { squealEvidence } from "../../evals/lib/index.mjs";
import type { CliIo } from "../../src/cli/main.js";
import { type NamedWaitPayload, printNamed } from "../../src/cli/named-print.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { type NamedWait, waitForNamed } from "../../src/cli/status-wait-paths.js";
import { namedSnapshot } from "../../src/cli/wait/snapshot.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import { daemon } from "../cli/status-wait-ask-fixture.js";
import { A, B, C, NOW } from "../cli/status-wait-fixture.js";
import { CASES } from "./cases.js";

/*
 * Row 011-475: pins the real formatters (`namedText`, `printNamed`) and the
 * evals parser (`squealEvidence`) for cases 1, 2, 4, 5, 8 (via `namedSnapshot`)
 * and 15 (via `waitForNamed`).
 */

const synced = (): SyncState => ({
  state: "synced",
  revision: 4 as RevisionNumber,
  incarnation: null,
});
const sync = (): DaemonSync => ({ current: synced, stop: () => {} });
const SNAPSHOT_OPTIONS = { now: () => NOW, settleMs: 0, sync };

function caseById(id: string) {
  const found = CASES.find((c) => c.id === id);
  if (found === undefined) throw new Error(`missing case ${id}`);
  return found;
}

async function readJson(wait: NamedWait, cwd: string) {
  let stdout = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: () => {},
    cwd,
    now: () => NOW,
    env: {},
  };
  const code = await printNamed(Promise.resolve(wait), { json: true }, io, () => NOW);
  const { selection } = JSON.parse(stdout) as { selection: NamedWaitPayload };
  return {
    code,
    selection: {
      code: selection.code,
      result: selection.result,
      ...(selection.reason === undefined ? {} : { reason: selection.reason }),
      verdict: selection.verdict,
      ...(selection.setups === undefined ? {} : { setups: selection.setups }),
      files: selection.testFiles.map((f) => ({
        path: f.path,
        state: f.state,
        ...(f.verdict === undefined ? {} : { verdict: f.verdict }),
      })),
    },
  };
}

interface FormatterPin {
  readonly id: string;
  readonly paths: readonly string[];
  readonly lastLine: string;
  readonly code: 0 | 1 | 3;
  readonly selection: {
    readonly code: 0 | 1 | 3;
    readonly result: string;
    readonly reason?: string;
    readonly verdict: Record<string, unknown>;
    readonly setups?: NamedWaitPayload["setups"];
    readonly files: readonly { path: string; state: string; verdict?: string }[];
  };
  readonly evidence?: {
    readonly selected: readonly string[];
    readonly failures: number;
    readonly failing: readonly string[];
  };
}

const SNAPSHOT_PINS: readonly FormatterPin[] = [
  {
    id: "1",
    paths: [B, C],
    lastLine:
      "Named test files at revision 4: no known failures; 2 test files, each with a current result. Worktree: known failures 0; all 2 test files current",
    code: 0,
    selection: {
      code: 0,
      result: "pass",
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 2, pending: 0, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0 },
      },
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
    },
    evidence: { selected: [B, C], failures: 0, failing: [] },
  },
  {
    id: "2",
    paths: [B, C],
    lastLine:
      "Named test files at revision 4: 1 known failure: 1 test; 2 test files, each with a current result. Worktree: known failures 1 (1 test); all 2 test files current",
    code: 1,
    selection: {
      code: 1,
      result: "fail",
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 2, pending: 0, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 1, testFiles: 0 },
      },
      files: [
        { path: B, state: "current", verdict: "fail" },
        { path: C, state: "current", verdict: "pass" },
      ],
    },
    evidence: { selected: [B, C], failures: 1, failing: [B] },
  },
  {
    id: "4",
    paths: [A, B],
    lastLine:
      "Named test files have no verdict: 2 test files still pending at revision 4: 1 queued, nothing recorded holds it, 1 running in the vitest lane. Worktree: known failures 0; not current: 2 of 3 test files (1 running, 1 queued), 3 tests (1 running, 2 queued). A later pass is not reported. A failure arrives with a later tool call. For the verdict, wait: `squeal status --wait 60000 src/a.test.ts src/b.test.ts`",
    code: 3,
    selection: {
      code: 3,
      result: "none",
      reason: "pending",
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 0, pending: 2, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0 },
      },
      files: [
        { path: A, state: "pending" },
        { path: B, state: "pending" },
      ],
    },
  },
  {
    id: "5",
    paths: [A, B],
    lastLine:
      "Named test files have no verdict: 2 test files without a current result at revision 4 (2 stale): 1 stale, nothing queued it: `squeal retry src/a.test.ts`, 1 stale, nothing queued it: `squeal retry src/b.test.ts`. Worktree: known failures 0; not current: 2 of 2 test files (2 stale), 2 tests (2 stale)",
    code: 3,
    selection: {
      code: 3,
      result: "none",
      reason: "not-current",
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 0, pending: 0, stale: 2, unknown: 0 },
        unlisted: false,
        // CORNER: readVerdict includes stale failing checks in verdict.failures while Worktree: known failures excludes them.
        failures: { tests: 1, testFiles: 0 },
      },
      files: [
        { path: A, state: "stale", verdict: "pass" },
        { path: B, state: "stale", verdict: "fail" },
      ],
    },
  },
  {
    id: "8",
    paths: [B, C],
    lastLine:
      "Named test files at revision 4: 1 known failure: 1 global setup; 2 test files, each with a current result. Worktree: known failures 1 (1 global setup); all 2 test files current",
    code: 1,
    selection: {
      code: 1,
      result: "fail",
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 2, pending: 0, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0, setups: 1 },
      },
      // 011-479: the failed setup's block
      setups: [
        { project: "", path: "test/global-setup.ts", summary: "Error: db down", observedAt: 4 },
      ],
      files: [
        { path: B, state: "current", verdict: "pass" },
        { path: C, state: "current", verdict: "pass" },
      ],
    },
    // 011-479: the failed setup's block
    evidence: { selected: [B, C], failures: 1, failing: ["test/global-setup.ts"] },
  },
];

describe("verdict formatter and evals parser pins (row 011-475)", () => {
  it.each(SNAPSHOT_PINS)("case $id through namedSnapshot", async (pin) => {
    const { repo } = caseById(pin.id).seed();
    const wait = await namedSnapshot(repo.main, pin.paths, SNAPSHOT_OPTIONS);
    if (wait.outcome === "unavailable") throw new Error("unavailable");

    const text = namedText(wait, NOW);
    const lastLine = text.trimEnd().split("\n").at(-1);
    const json = await readJson(wait, repo.main);

    expect(lastLine).toBe(pin.lastLine);
    expect(json.code).toBe(pin.code);
    expect(json.selection).toEqual(pin.selection);
    if (pin.evidence !== undefined) {
      const ev = squealEvidence(text, "pull");
      expect(ev?.selected).toEqual(pin.evidence.selected);
      expect(ev?.failures).toBe(pin.evidence.failures);
      expect(ev?.failing).toEqual(pin.evidence.failing);
    }
  });

  it("case 15 through waitForNamed (untaken asked run at deadline)", async () => {
    const { repo } = caseById("15").seed();
    const d = daemon([], 300);
    const rawWait = await waitForNamed(repo.main, [A, B], d.options);
    if (rawWait.outcome === "unavailable") throw new Error("unavailable");
    expect(rawWait.outcome).toBe("timeout");
    // Pin the elapsed seconds slot so the literal line does not drift with host timing.
    const wait = { ...rawWait, waitedMs: 300 };

    const text = namedText(wait, NOW);
    const lastLine = text.trimEnd().split("\n").at(-1);
    const json = await readJson(wait, repo.main);

    expect(lastLine).toBe(
      "Named test files have no verdict: the deadline passed after 0.3 s: 1 test file still pending at revision 4: 1 run asked by this wait; the daemon has not queued it yet. Worktree: known failures 0; not current: 1 of 2 test files (1 stale), 2 tests (2 stale). A later pass is not reported. A failure arrives with a later tool call. For the verdict, wait again: `squeal status --wait 300 src/a.test.ts src/b.test.ts`",
    );
    expect(json.code).toBe(3);
    expect(json.selection).toEqual({
      code: 3,
      result: "none",
      reason: "pending",
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 1, pending: 1, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0 },
      },
      files: [
        { path: A, state: "pending" },
        { path: B, state: "current", verdict: "pass" },
      ],
    });
  });
});
