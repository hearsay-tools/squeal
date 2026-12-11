import { recordRunLoad } from "../../../src/core/retry/load.js";
import { type RetryRecord, writeRetries } from "../../../src/core/retry/records.js";
import { recordRunRemote } from "../../../src/core/retry/remote.js";
import { recordFailureKeys } from "../../../src/core/slow/state.js";
import { checkIdentity } from "../../../src/core/state/derive.js";
import { FLAKY_META_KEY } from "../../../src/core/state/flaky.js";
import { recordFailureProducers } from "../../../src/core/state/producers.js";
import type { CheckError, CheckId } from "../../../src/core/types/check.js";
import type { SourceLocation } from "../../../src/core/types/common.js";
import type { ResultRecord } from "../../../src/core/types/store-records.js";
import type { Built, Case } from "./cases.js";
import { check, FAST, LIVE_DAEMON, NOW, type Scratch, SLOW_A, seed, state } from "./fixture.js";

/*
 * Row 032-13: the `knownFailures` cases. The results, producers and failure
 * keys are written by the state sink's own writers (`putMany`,
 * `recordFailureProducers`, `recordFailureKeys`), the run facts by theirs.
 */

const HELPER: SourceLocation = { path: "src/helper.ts", line: 10, column: 5 };
const IN_SLOW: SourceLocation = { path: SLOW_A, line: 4, column: 9 };

function error(name: string, message: string, location: SourceLocation, stack: string | null) {
  return { name, message, stack, location, diff: null } satisfies CheckError;
}

function failed(
  of: CheckId,
  key: string,
  errors: readonly CheckError[],
  fingerprint: string | null,
  provenance: ResultRecord["provenance"],
): ResultRecord {
  return {
    check: of,
    key,
    outcome: "fail",
    durationMs: 12,
    location: errors[0]?.location ?? null,
    fingerprint,
    summary: errors[0]?.message ?? null,
    errors,
    provenance,
  };
}

function retry(
  testFile: string,
  key: string,
  askedIn: string,
  end: RetryRecord["end"],
): RetryRecord {
  return {
    id: `retry-${testFile}-${end === null ? "pending" : end.outcome}`,
    testFile: { project: "", path: testFile },
    key,
    session: "session-1",
    reason: "load",
    askedAt: NOW - 50_000,
    askedIn,
    claim: null,
    end,
  };
}

function failures(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  const feature = repo.addWorktree("feature");
  store.worktrees.upsert({
    id: feature.id,
    root: feature.root,
    commonDir: repo.commonDir,
    isMain: false,
    registeredAt: 2,
    daemon: LIVE_DAEMON,
  });
  const own = check(FAST, "breaks in a helper");
  const inherited = check(SLOW_A, "breaks elsewhere");
  const unknown = check(FAST, "no producer");
  const setup = { kind: "setup", project: "", testPath: "" } as const;
  const ownKey = `key-${FAST}`;
  const slowKey = `key-${SLOW_A}`;
  const ownFingerprint = "Error: boom @ src/helper.ts:10:5";
  const ownResult = failed(
    own,
    ownKey,
    [
      error(
        "Error",
        "boom",
        HELPER,
        `Error: boom\n    at helper (src/helper.ts:10:5)\n    at async ${FAST}:7:3\n    at run (node_modules/vitest/x.js:1:1)`,
      ),
    ],
    ownFingerprint,
    {
      worktreeId: repo.mainId,
      revision: 2,
      commit: null,
      dirty: true,
      runId: "run-1",
      recordedAt: NOW - 120_000,
    },
  );
  // Stored without a fingerprint: the producer test describes the failure again (`fingerprintOf`).
  const inheritedResult = failed(
    inherited,
    slowKey,
    [
      error(
        "AssertionError",
        "expected 1 to be 2",
        IN_SLOW,
        `AssertionError: expected 1 to be 2\n    at ${SLOW_A}:4:9`,
      ),
    ],
    null,
    {
      worktreeId: feature.id,
      revision: 4,
      commit: null,
      dirty: true,
      runId: "run-2",
      recordedAt: NOW - 600_000,
    },
  );
  store.results.putMany([ownResult, inheritedResult]);
  recordFailureProducers(store, repo.mainId, [ownResult, inheritedResult]);
  recordFailureKeys(
    store,
    repo.mainId,
    new Map([
      [checkIdentity(own), ownKey],
      [checkIdentity(inherited), slowKey],
      [checkIdentity(unknown), ownKey],
    ]),
  );
  recordRunLoad(store, "run-1", 0.75);
  recordRunRemote(store, "run-2", { project: "", path: SLOW_A }, "box-1");
  writeRetries(store, [
    retry(FAST, ownKey, repo.mainId, {
      outcome: "failed",
      at: NOW - 40_000,
      worktreeId: repo.mainId,
      runId: "run-1",
    }),
    retry(SLOW_A, slowKey, repo.mainId, null),
  ]);
  // The inherited failure's check flipped at its key before: a pass is on record there.
  store.meta.set(
    FLAKY_META_KEY,
    JSON.stringify({
      [checkIdentity(inherited)]: {
        key: slowKey,
        from: "pass",
        to: "fail",
        fromWorktreeId: feature.id,
        toWorktreeId: feature.id,
        at: NOW - 600_000,
      },
    }),
  );
  store.knownStates.upsertMany([
    state(repo.mainId, own, {
      outcome: "fail",
      observedAt: 2,
      location: HELPER,
      summary: "boom",
      fingerprint: ownFingerprint,
    }),
    state(repo.mainId, inherited, {
      outcome: "fail",
      validity: "stale",
      observedAt: 4,
      origin: { kind: "inherited", worktreeId: feature.id, commit: null },
      location: IN_SLOW,
      summary: "expected 1 to be 2",
      fingerprint: `AssertionError: expected 1 to be 2 @ ${SLOW_A}:4:9`,
    }),
    state(repo.mainId, unknown, { outcome: "fail", validity: "pending", observedAt: null }),
    state(repo.mainId, setup, { outcome: "fail", summary: "setup failed: no config" }),
  ]);
  return {
    repo,
    store,
    daemon: { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt },
    others: [{ name: "feature", root: feature.root, id: feature.id, fixedId: "2222222222222222" }],
  };
}

export const FAILURE_CASES: readonly Case[] = [{ name: "failures-with-frames", build: failures }];
