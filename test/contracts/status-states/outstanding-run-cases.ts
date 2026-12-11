import { type RetryRecord, writeRetries } from "../../../src/core/retry/records.js";
import { publishPoolWaits } from "../../../src/core/scheduler/pool-wait.js";
import { publishPromotions } from "../../../src/core/scheduler/promotions-row.js";
import { publishQuiet } from "../../../src/core/scheduler/quiet.js";
import { yieldsMetaKey } from "../../../src/core/scheduler/yields.js";
import { publishGroupActivity, publishSlowActivity } from "../../../src/core/slow/state.js";
import type { PoolWait } from "../../../src/core/types/standing.js";
import type { Built, Case } from "./cases.js";
import {
  FAST,
  keys,
  NOW,
  type Scratch,
  SLOW_A,
  SLOW_B,
  SLOW_POLICY,
  seed,
  state,
} from "./fixture.js";
import { idOf, LIVE, openRun } from "./outstanding-cases.js";

/*
 * Row 032-13: the `outstanding` cases of running and queued files: runs of
 * several files merging into one line by their earliest start, a run of its
 * own that overruns and waits for the pool, a batch's file, a slow file
 * running with its project's global setup, queued files behind a tier, with
 * a promotion, waiting for quiet or for the pool, and the retries this
 * worktree's daemon queued with what holds each.
 */

const RUN_YIELDS = {
  at: NOW - 1_000,
  tiers: { "run-ab": { kind: "turn" } },
  ended: { "run-ab": 1 },
  overruns: {
    "run-e": {
      startedAt: NOW - 10_000,
      at: NOW - 4_000,
      deadline: NOW + 590_000,
      files: [{ project: "", path: "src/e.test.ts", usualMs: 200 }],
      laneWaits: "it",
    },
  },
};

const POOL: PoolWait = { since: NOW - 5_000, busyCores: 12, cpus: 16, hostSlots: 8, grants: 3 };

function running(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  const paths = [FAST, "src/b.test.ts", "src/c.test.ts", "src/d.test.ts", "src/e.test.ts"];
  keys(store, repo.mainId, {
    ...Object.fromEntries(paths.map((p) => [p, "running"])),
    [SLOW_A]: "running",
    [SLOW_B]: "queued",
  });
  openRun(store, repo.mainId, "run-ab", [FAST, "src/b.test.ts"], NOW - 20_000);
  openRun(store, repo.mainId, "run-cd", ["src/c.test.ts", "src/d.test.ts"], NOW - 30_000);
  openRun(store, repo.mainId, "run-e", ["src/e.test.ts"], NOW - 10_000);
  openRun(store, repo.mainId, "run-slow", [SLOW_A], NOW - 15_000);
  store.knownStates.upsertMany([
    state(repo.mainId, { kind: "setup", project: "", testPath: "test/setup.ts" }),
  ]);
  store.meta.set(yieldsMetaKey(repo.mainId), JSON.stringify(RUN_YIELDS));
  publishPromotions(
    store,
    repo.mainId,
    [
      {
        files: [idOf("src/d.test.ts")],
        until: NOW + 60_000,
        batch: { files: [idOf("src/d.test.ts")], estimatedEnd: NOW + 30_000 },
      },
    ],
    NOW - 500,
  );
  publishPoolWaits(store, repo.mainId, new Map([["run:run-e", POOL]]), NOW - 2_000);
  return { repo, store, daemon: LIVE };
}

/** Behind a tier, its daemon's last yield in the lane; one promoted, its tier's yield and batch. */
function queuedBehind(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  keys(store, repo.mainId, {
    [FAST]: "running",
    "src/b.test.ts": "queued",
    "src/c.test.ts": "queued",
  });
  openRun(store, repo.mainId, "run-tier", [FAST], NOW - 20_000);
  store.meta.set(
    yieldsMetaKey(repo.mainId),
    JSON.stringify({
      at: NOW - 1_000,
      tiers: { "run-tier": { kind: "remainder", remainderMs: 12_400 } },
      last: {
        at: NOW - 40_000,
        runId: "run-old",
        to: "promoted",
        rule: "overrun",
        remainderMs: -2_000,
        lane: "vitest",
        files: [{ project: "", path: "src/b.test.ts" }],
        runStartedAt: NOW - 90_000,
        runEndedAt: NOW - 39_000,
      },
    }),
  );
  publishPromotions(
    store,
    repo.mainId,
    [
      {
        files: [idOf("src/x.test.ts")],
        until: NOW + 30_000,
        batch: { files: [idOf("src/x.test.ts")], estimatedEnd: null },
      },
      {
        files: [idOf("src/c.test.ts")],
        until: NOW + 60_000,
        batch: { files: [idOf("src/c.test.ts")], estimatedEnd: NOW + 45_000 },
      },
    ],
    NOW - 500,
  );
  return { repo, store, daemon: LIVE };
}

/** No tier in the lane: a wait for quiet before its catch-up; a promoted file does not wait. */
function queuedQuiet(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  keys(store, repo.mainId, { [FAST]: "queued", "src/b.test.ts": "queued" });
  publishQuiet(
    store,
    repo.mainId,
    new Map([["vitest", NOW + 5_000]]),
    NOW - 1_000,
    new Map([["vitest", NOW + 8_000]]),
  );
  publishPromotions(
    store,
    repo.mainId,
    [{ files: [idOf("src/b.test.ts")], until: NOW + 60_000 }],
    NOW - 500,
  );
  return { repo, store, daemon: LIVE };
}

/** No tier in the lane: the pool refused its tier; a wait for quiet that ended says nothing. */
function queuedPool(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  keys(store, repo.mainId, { [FAST]: "queued" });
  publishQuiet(store, repo.mainId, new Map([["vitest", NOW - 1]]), NOW - 1_000);
  publishPoolWaits(store, repo.mainId, new Map([["vitest", POOL]]), NOW - 2_000);
  return { repo, store, daemon: LIVE };
}

function request(path: string, claimedBy: string | null): RetryRecord {
  return {
    id: `retry-${path}`,
    testFile: { project: "", path },
    key: `key-${path}`,
    session: "session-1",
    reason: "load",
    askedAt: NOW - 30_000,
    askedIn: "1111111111111111",
    claim: claimedBy === null ? null : { worktreeId: claimedBy, at: NOW - 29_000 },
    end: null,
  };
}

/**
 * Retries this worktree's daemon queued and has not started: one whose file
 * a run holds, a fast one behind its project's tier, a slow one behind fast
 * work; another worktree's daemon queued the fourth.
 */
function retryWaits(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  keys(store, repo.mainId, {
    [FAST]: "queued",
    "src/b.test.ts": "queued",
    [SLOW_A]: "queued",
    [SLOW_B]: "queued",
  });
  openRun(store, repo.mainId, "run-fast", [FAST], NOW - 20_000);
  publishSlowActivity(store, repo.mainId, { kind: "waiting", for: "fast" });
  writeRetries(store, [
    request(FAST, repo.mainId),
    request("src/b.test.ts", repo.mainId),
    request(SLOW_A, repo.mainId),
    request(SLOW_B, "2222222222222222"),
  ]);
  return { repo, store, daemon: LIVE };
}

/**
 * With a configured group: its file's retry waits for its group's lane, which
 * runs another of its files (that one queued is left out, as a slow file is);
 * a slow file's for the slow tier's published wait; a fast one with no run
 * open, for nothing known.
 */
function groupRetry(scratch: Scratch): Built {
  const { repo, store } = seed(scratch, {
    ...SLOW_POLICY,
    checks: [{ name: "browser", runner: "vitest", tests: ["test/browser/**"], at: "manual" }],
  });
  const [x, y] = ["test/browser/x.test.ts", "test/browser/y.test.ts"];
  keys(store, repo.mainId, {
    [x]: "queued",
    [y]: "running",
    [SLOW_A]: "queued",
    "src/u.test.ts": "queued",
  });
  publishGroupActivity(store, repo.mainId, "browser", {
    kind: "running",
    path: y,
    since: NOW - 7_000,
    lastDurationMs: null,
  });
  publishSlowActivity(store, repo.mainId, { kind: "waiting", for: "load" });
  writeRetries(store, [
    request(x, repo.mainId),
    request(SLOW_A, repo.mainId),
    request("src/u.test.ts", repo.mainId),
  ]);
  return { repo, store, daemon: LIVE };
}

export const RUN_CASES: readonly Case[] = [
  { name: "outstanding-running", build: running },
  { name: "outstanding-queued-behind", build: queuedBehind },
  { name: "outstanding-queued-quiet", build: queuedQuiet },
  { name: "outstanding-queued-pool", build: queuedPool },
  { name: "outstanding-retry-waits", build: retryWaits },
  { name: "outstanding-group-retry", build: groupRetry },
];
