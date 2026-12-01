import { afterEach, describe, expect, it } from "vitest";
import { squealEvidence } from "../../evals/lib/index.mjs";
import type { CliIo } from "../../src/cli/main.js";
import { type NamedWaitPayload, printNamed } from "../../src/cli/named-print.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { type NamedWait, waitForNamed } from "../../src/cli/status-wait-paths.js";
import { namedSnapshot } from "../../src/cli/wait/snapshot.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { daemon } from "../cli/status-wait-ask-fixture.js";
import { B, C, NOW } from "../cli/status-wait-fixture.js";
import { CASES } from "./cases.js";

/*
 * Row 011-479: pins the full `namedText` output, `printNamed --json`'s full
 * `selection` member and stderr lines, exit code, and `squealEvidence` output
 * for global setup failure cases (8, 9, 10) and a passing set (1).
 */

const synced = (): SyncState => ({
  state: "synced",
  revision: 4 as RevisionNumber,
  incarnation: null,
});
const sync = (): DaemonSync => ({ current: synced, stop: () => {} });
const SNAPSHOT_OPTIONS = { now: () => NOW, settleMs: 0, sync };

const stores: Store[] = [];
afterEach(() => {
  for (const store of stores.splice(0)) store.close();
});

function caseById(id: string) {
  const found = CASES.find((c) => c.id === id);
  if (found === undefined) throw new Error(`missing case ${id}`);
  return found;
}

async function capture(wait: NamedWait, cwd: string) {
  if (wait.outcome === "unavailable") throw new Error("unavailable");
  const text = namedText(wait, NOW);
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (chunk) => {
      stdout += chunk;
    },
    stderr: (chunk) => {
      stderr += chunk;
    },
    cwd,
    now: () => NOW,
    env: {},
  };
  const code = await printNamed(Promise.resolve(wait), { json: true }, io, () => NOW);
  const { selection } = JSON.parse(stdout) as { selection: NamedWaitPayload };
  const ev = squealEvidence(text, "pull");
  const evidence = {
    failures: ev?.failures,
    failing: ev?.failing,
    selected: ev?.selected,
    verdict: ev?.verdict,
  };
  return { text, code, selection, stderr, evidence };
}

describe("named wait and snapshot pins for global setup failures (row 011-479)", () => {
  it("case 8 through namedSnapshot (failed global setup of the selected files' project)", async () => {
    const { repo, store } = caseById("8").seed();
    stores.push(store);
    const raw = await namedSnapshot(repo.main, [B, C], SNAPSHOT_OPTIONS);
    if (raw.outcome === "unavailable") throw new Error("unavailable");
    const got = await capture({ ...raw, waitedMs: 0 }, repo.main);

    expect(got.text).toBe(
      "Revision: 4\n" +
        "Selected: src/b.test.ts, src/c.test.ts\n" +
        // 011-479: the failed setup's block
        "  FAIL  test/global-setup.ts (global setup)\n" +
        "        Error: db down\n" +
        "        observed at revision 4, current\n" +
        "Named test files at revision 4: 1 known failure: 1 global setup; 2 test files, each with a current result. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    expect(got.code).toBe(1);
    expect(got.selection).toEqual({
      outcome: "snapshot",
      waitedMs: 0,
      code: 1,
      result: "fail",
      testFiles: [
        { project: "", path: B, state: "current", verdict: "pass" },
        { project: "", path: C, state: "current", verdict: "pass" },
      ],
      unmatched: [],
      paths: [
        { path: B, kind: "test-file", selects: 1 },
        { path: C, kind: "test-file", selects: 1 },
      ],
      complete: true,
      leftForPause: [],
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
    });
    expect(Object.keys(got.selection).indexOf("setups")).toBe(
      Object.keys(got.selection).indexOf("verdict") + 1,
    );
    expect(got.stderr).toBe(
      "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Named test files at revision 4: 1 known failure: 1 global setup; 2 test files, each with a current result. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    // 011-479: the failed setup's block
    expect(got.evidence).toEqual({
      failures: 1,
      failing: ["test/global-setup.ts"],
      selected: [B, C],
      verdict: "fail",
    });
  });

  it("case 8 through waitForNamed (failed global setup of the selected files' project)", async () => {
    const { repo, store } = caseById("8").seed();
    stores.push(store);
    const raw = await waitForNamed(repo.main, [B, C], daemon([], 300).options);
    if (raw.outcome === "unavailable") throw new Error("unavailable");
    const got = await capture({ ...raw, waitedMs: 100 }, repo.main);

    expect(got.text).toBe(
      "Revision: 4\n" +
        "Selected: src/b.test.ts, src/c.test.ts\n" +
        // 011-479: the failed setup's block
        "  FAIL  test/global-setup.ts (global setup)\n" +
        "        Error: db down\n" +
        "        observed at revision 4, current\n" +
        "Named test files at revision 4: 1 known failure: 1 global setup; 2 test files, each with a current result, after 0.1 s. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    expect(got.code).toBe(1);
    expect(got.selection).toEqual({
      outcome: "settled",
      waitedMs: 100,
      code: 1,
      result: "fail",
      testFiles: [
        { project: "", path: B, state: "current", verdict: "pass" },
        { project: "", path: C, state: "current", verdict: "pass" },
      ],
      unmatched: [],
      paths: [
        { path: B, kind: "test-file", selects: 1 },
        { path: C, kind: "test-file", selects: 1 },
      ],
      complete: true,
      leftForPause: [],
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
    });
    expect(got.stderr).toBe(
      "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Named test files at revision 4: 1 known failure: 1 global setup; 2 test files, each with a current result, after 0.1 s. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    // 011-479: the failed setup's block
    expect(got.evidence).toEqual({
      failures: 1,
      failing: ["test/global-setup.ts"],
      selected: [B, C],
      verdict: "fail",
    });
  });

  it("case 9 through namedSnapshot (failed global setup of another project)", async () => {
    const { repo, store } = caseById("9").seed();
    stores.push(store);
    const raw = await namedSnapshot(repo.main, [B, C], SNAPSHOT_OPTIONS);
    if (raw.outcome === "unavailable") throw new Error("unavailable");
    const got = await capture({ ...raw, waitedMs: 0 }, repo.main);

    expect(got.text).toBe(
      "Revision: 4\n" +
        "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Named test files at revision 4: no known failures; 2 test files, each with a current result. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    expect(got.code).toBe(0);
    expect(got.selection).toEqual({
      outcome: "snapshot",
      waitedMs: 0,
      code: 0,
      result: "pass",
      testFiles: [
        { project: "", path: B, state: "current", verdict: "pass" },
        { project: "", path: C, state: "current", verdict: "pass" },
      ],
      unmatched: [],
      paths: [
        { path: B, kind: "test-file", selects: 1 },
        { path: C, kind: "test-file", selects: 1 },
      ],
      complete: true,
      leftForPause: [],
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 2, pending: 0, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0 },
      },
    });
    expect(got.stderr).toBe(
      "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Named test files at revision 4: no known failures; 2 test files, each with a current result. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    expect(got.evidence).toEqual({ failures: 1, failing: [], selected: [B, C], verdict: "fail" });
  });

  it("case 10 through namedSnapshot (whole worktree directory '.')", async () => {
    const { repo, store } = caseById("10").seed();
    stores.push(store);
    const raw = await namedSnapshot(repo.main, ["."], SNAPSHOT_OPTIONS);
    if (raw.outcome === "unavailable") throw new Error("unavailable");
    const got = await capture({ ...raw, waitedMs: 0 }, repo.main);

    expect(got.text).toBe(
      "Revision: 4\n" +
        "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Directory: .; it selects the 2 listed test files under it\n" +
        "Named test files at revision 4: no known failures; 2 test files, each with a current result. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    expect(got.code).toBe(0);
    expect(got.selection).toEqual({
      outcome: "snapshot",
      waitedMs: 0,
      code: 0,
      result: "pass",
      testFiles: [
        { project: "", path: B, state: "current", verdict: "pass" },
        { project: "", path: C, state: "current", verdict: "pass" },
      ],
      unmatched: [],
      paths: [{ path: ".", kind: "directory", selects: 2 }],
      complete: true,
      leftForPause: [],
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 2, pending: 0, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0 },
      },
    });
    expect(got.stderr).toBe(
      "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Directory: .; it selects the 2 listed test files under it\n" +
        "Named test files at revision 4: no known failures; 2 test files, each with a current result. Worktree: known failures 1 (1 global setup); all 2 test files current\n",
    );
    expect(got.evidence).toEqual({ failures: 1, failing: [], selected: [B, C], verdict: "fail" });
  });

  it("case 1 through namedSnapshot (passing set with no setup failure)", async () => {
    const { repo, store } = caseById("1").seed();
    stores.push(store);
    const raw = await namedSnapshot(repo.main, [B, C], SNAPSHOT_OPTIONS);
    if (raw.outcome === "unavailable") throw new Error("unavailable");
    const got = await capture({ ...raw, waitedMs: 0 }, repo.main);

    expect(got.text).toBe(
      "Revision: 4\n" +
        "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Named test files at revision 4: no known failures; 2 test files, each with a current result. Worktree: known failures 0; all 2 test files current\n",
    );
    expect(got.code).toBe(0);
    expect(got.selection).toEqual({
      outcome: "snapshot",
      waitedMs: 0,
      code: 0,
      result: "pass",
      testFiles: [
        { project: "", path: B, state: "current", verdict: "pass" },
        { project: "", path: C, state: "current", verdict: "pass" },
      ],
      unmatched: [],
      paths: [
        { path: B, kind: "test-file", selects: 1 },
        { path: C, kind: "test-file", selects: 1 },
      ],
      complete: true,
      leftForPause: [],
      verdict: {
        revision: 4,
        testFiles: 2,
        byClass: { current: 2, pending: 0, stale: 0, unknown: 0 },
        unlisted: false,
        failures: { tests: 0, testFiles: 0 },
      },
    });
    expect(got.stderr).toBe(
      "Selected: src/b.test.ts, src/c.test.ts\n" +
        "Named test files at revision 4: no known failures; 2 test files, each with a current result. Worktree: known failures 0; all 2 test files current\n",
    );
    expect(got.evidence).toEqual({ failures: 0, failing: [], selected: [B, C], verdict: "pass" });
  });
});
