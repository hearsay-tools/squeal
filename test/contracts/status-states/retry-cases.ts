import { type RetryRecord, writeRetries } from "../../../src/core/retry/records.js";
import type { Built, Case } from "./cases.js";
import { FAST, keys, LIVE_DAEMON, NOW, type Scratch, SLOW_A, SLOW_B, seed } from "./fixture.js";

/*
 * Row 032-13: the `pendingRetries` case. Requests pending at the current
 * keys, one ended and one at an old key left out; the file whose run is open
 * says since when.
 */

function request(
  id: string,
  path: string,
  overrides: Partial<Omit<RetryRecord, "id" | "testFile">> = {},
): RetryRecord {
  return {
    id,
    testFile: { project: "", path },
    key: `key-${path}`,
    session: "session-1",
    reason: "load",
    askedAt: NOW - 30_000,
    askedIn: "1111111111111111",
    claim: null,
    end: null,
    ...overrides,
  };
}

function pendingRetries(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  keys(store, repo.mainId, { [FAST]: "running", [SLOW_A]: "queued", [SLOW_B]: null });
  store.runs.start({
    id: "run-open",
    worktreeId: repo.mainId,
    revision: 2,
    testFiles: [{ project: "", path: FAST }],
    checkpointId: null,
    logDir: "/fixture/logs/run-open",
    startedAt: NOW - 20_000,
  });
  writeRetries(store, [
    request("r1", FAST, {
      claim: { worktreeId: repo.mainId, at: NOW - 19_000 },
      gateClosedAt: NOW - 15_000,
    }),
    request("r2", FAST, {
      reason: "environment",
      session: "session-2",
      gateClosedAt: NOW - 25_000,
    }),
    request("r3", FAST, {
      session: "session-3",
      end: { outcome: "passed", at: NOW - 1_000, worktreeId: repo.mainId, runId: "run-0" },
    }),
    request("r4", SLOW_A, { noResult: true, askedAt: NOW - 10_000 }),
    request("r5", SLOW_B, { key: "old-key" }),
  ]);
  return {
    repo,
    store,
    daemon: { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt },
    load: { oneMinute: 3.25, cpus: 4 },
  };
}

export const RETRY_CASES: readonly Case[] = [{ name: "pending-retries", build: pendingRetries }];
