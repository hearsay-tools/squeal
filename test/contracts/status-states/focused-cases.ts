import { type FocusedRun, writeFocused } from "../../../src/core/scheduler/focused-row.js";
import type { Built, Case } from "./cases.js";
import {
  check,
  FAST,
  fileCheck,
  keys,
  LIVE_DAEMON,
  NOW,
  type Scratch,
  SLOW_A,
  SLOW_B,
  seed,
} from "./fixture.js";

/*
 * Row 032-13: the `focused` case. A running focused run at its file's
 * current key applies; one at an old key, and one whose key has a stored
 * result, do not. One row's count of outcomes reads, another's does not.
 */

function run(path: string, overrides: Partial<FocusedRun> = {}): FocusedRun {
  return {
    testFile: { project: "", path },
    key: `key-${path}`,
    revision: 2,
    texts: ["works"],
    runId: `focused-${path}`,
    logDir: `/fixture/logs/${path}`,
    startedAt: NOW - 30_000,
    endedAt: null,
    end: null,
    reason: null,
    collected: null,
    matched: null,
    checks: [],
    more: 0,
    ...overrides,
  };
}

function focused(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  keys(store, repo.mainId, { [FAST]: "running", [SLOW_A]: null, [SLOW_B]: "queued" });
  store.results.putMany([
    {
      check: check(SLOW_B, "b works"),
      key: `key-${SLOW_B}`,
      outcome: "pass",
      durationMs: 3,
      location: null,
      fingerprint: null,
      summary: null,
      errors: [],
      provenance: {
        worktreeId: repo.mainId,
        revision: 2,
        commit: null,
        dirty: true,
        runId: "run-b",
        recordedAt: NOW - 5_000,
      },
    },
  ]);
  writeFocused(store, repo.mainId, [
    run(FAST),
    run(SLOW_A, {
      key: "old-key",
      endedAt: NOW - 20_000,
      end: "completed",
      collected: 12,
      matched: 4,
      checks: [
        {
          check: check(SLOW_A, "works with a"),
          outcome: "fail",
          durationMs: 40,
          summary: "expected 1 to be 2",
          location: { path: SLOW_A, line: 3, column: 7 },
          fingerprint: null,
        },
        {
          check: fileCheck(SLOW_A),
          outcome: "pass",
          durationMs: 0,
          summary: null,
          location: null,
          fingerprint: null,
        },
      ],
      more: 2,
      outcomes: { pass: 3, fail: 1, skip: 0 },
    }),
    run(SLOW_B, {
      startedAt: NOW - 10_000,
      endedAt: NOW - 12_000,
      end: "timed-out",
      reason: "the run timed out",
      collected: 0,
      matched: 0,
      outcomes: { pass: 1.5, fail: 0, skip: 0 },
    }),
  ]);
  return {
    repo,
    store,
    daemon: { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt },
  };
}

export const FOCUSED_CASES: readonly Case[] = [{ name: "focused", build: focused }];
