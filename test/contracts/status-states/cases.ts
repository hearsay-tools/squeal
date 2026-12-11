import { writeCheckpointProgress } from "../../../src/core/scheduler/checkpoint-progress.js";
import type { LoadNow } from "../../../src/core/types/standing.js";
import type { DaemonLiveness } from "../../../src/core/types/status.js";
import type { Store } from "../../../src/core/types/store.js";
import { FAILURE_CASES } from "./failure-cases.js";
import {
  check,
  FAST,
  type FakeRepo,
  fileCheck,
  keys,
  LIVE_DAEMON,
  NOW,
  type Scratch,
  SLOW_A,
  SLOW_B,
  seed,
  state,
} from "./fixture.js";
import { FOCUSED_CASES } from "./focused-cases.js";
import { HOLD_CASES } from "./hold-cases.js";
import { NUMBER_CASES } from "./number-cases.js";
import { OUTSTANDING_CASES } from "./outstanding-cases.js";
import { RUN_CASES } from "./outstanding-run-cases.js";
import { RETRY_CASES } from "./retry-cases.js";
import { SLOT_CASES } from "./slot-cases.js";
import { TEXT_CASES } from "./text-cases.js";

/*
 * Row 032-13: the cases of `states.jsonl`. Each builds a store with the real
 * repositories and names the inputs `snapshot()` would read beside it.
 */

export interface Built {
  readonly repo: FakeRepo;
  readonly store: Store;
  readonly daemon: DaemonLiveness;
  readonly now?: number;
  readonly load?: LoadNow;
  readonly pidNamespace?: string | null;
  /** The harness processes `harnessGone` finds gone, by pid. */
  readonly gone?: readonly number[];
  /** Closes what the case holds open beside the store, as permits, once the sections are read. */
  readonly release?: () => void;
  /** Other worktrees, each pinned to `/fixture/<name>` and `fixedId` in the golden. */
  readonly others?: readonly {
    readonly name: string;
    readonly root: string;
    readonly id: string;
    readonly fixedId: string;
  }[];
}

export interface Case {
  readonly name: string;
  readonly build: (scratch: Scratch) => Built;
}

/** The view `statusView` gives a live daemon whose heartbeat is a second old. */
export const ALIVE: DaemonLiveness = { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt };
/** A daemon that never ran. */
export const DOWN: DaemonLiveness = { state: "down", since: null };

export const CASES: readonly Case[] = [
  {
    name: "empty-worktree",
    build: (scratch) => {
      const repo = scratch.repo();
      return { repo, store: scratch.store(repo), daemon: DOWN };
    },
  },
  {
    name: "seed-all-pass",
    build: (scratch) => {
      const { repo, store } = seed(scratch);
      store.knownStates.upsertMany([
        state(repo.mainId, check(SLOW_A, "a works"), { observedAt: 1 }),
        state(repo.mainId, check(SLOW_B, "b works"), { observedAt: 2 }),
        state(repo.mainId, check(FAST, "fast works"), { observedAt: 2 }),
        state(repo.mainId, fileCheck(FAST), { observedAt: 2 }),
      ]);
      return { repo, store, daemon: ALIVE };
    },
  },
  {
    name: "seed-no-policy-down",
    build: (scratch) => {
      const { repo, store } = seed(scratch, null, { alive: false, revisions: 3 });
      store.knownStates.upsertMany([
        state(repo.mainId, check(FAST, "passes")),
        state(repo.mainId, check(FAST, "stale"), { validity: "stale", outcome: "pass" }),
        state(repo.mainId, check(FAST, "unknown"), { validity: "unknown", outcome: "unknown" }),
        state(repo.mainId, check(SLOW_A, "skipped"), { outcome: "skip" }),
      ]);
      return { repo, store, daemon: { state: "down", since: NOW - 5_000 } };
    },
  },
  {
    name: "pending-phases",
    build: (scratch) => {
      const { repo, store } = seed(scratch);
      keys(store, repo.mainId, {
        [SLOW_A]: "queued",
        [SLOW_B]: "running",
        [FAST]: null,
        "src/b.test.ts": "queued",
      });
      store.knownStates.upsertMany([
        state(repo.mainId, check(FAST, "queued"), { validity: "pending", pendingPhase: "queued" }),
        state(repo.mainId, check(FAST, "running"), {
          validity: "pending",
          pendingPhase: "running",
        }),
        state(repo.mainId, check(SLOW_A, "no phase"), { validity: "pending" }),
        state(repo.mainId, fileCheck(SLOW_B), { validity: "pending" }),
      ]);
      return { repo, store, daemon: ALIVE };
    },
  },
  {
    name: "checkpoint-in-progress",
    build: (scratch) => {
      const { repo, store } = seed(scratch, null);
      store.checkpoints.start({
        id: "checkpoint-1",
        worktreeId: repo.mainId,
        revision: 2,
        kind: "run-all",
        testFiles: [{ project: "", path: FAST }],
        startedAt: NOW - 30_000,
      });
      writeCheckpointProgress(store, repo.mainId, {
        id: "checkpoint-1",
        kind: "run-all",
        revision: 2,
        startedAt: NOW - 30_000,
        done: 1,
        total: 3,
      });
      return { repo, store, daemon: ALIVE };
    },
  },
  ...FAILURE_CASES,
  ...RETRY_CASES,
  ...HOLD_CASES,
  ...FOCUSED_CASES,
  ...SLOT_CASES,
  ...OUTSTANDING_CASES,
  ...RUN_CASES,
  ...TEXT_CASES,
  ...NUMBER_CASES,
];
