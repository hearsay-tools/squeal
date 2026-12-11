import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { DatabaseSync } from "node:sqlite";
import { takePermit } from "../../../src/core/slow/slot.js";
import { slotFiles } from "../../../src/core/slow/slot-files.js";
import { publishSlowActivity } from "../../../src/core/slow/state.js";
import { SLOW_GROUP } from "../../../src/core/types/scheduler.js";
import type { Built, Case } from "./cases.js";
import {
  keys,
  LIVE_DAEMON,
  NOW,
  type Scratch,
  SLOW_A,
  SLOW_B,
  SLOW_POLICY,
  seed,
} from "./fixture.js";
import { slowSlotDirFor } from "./slot-probe.js";

/*
 * Row 032-13: the `slowSlot` case. This worktree's slow tier waits for the
 * slot; of its four permits, two are held by another worktree's daemon,
 * whose slow tier runs, one by a pid no process has, recorded by this
 * worktree, and one is not a lock file at all. Pid 1 always runs, so
 * `pidRuns` finds it on every host; the other pid is above any `pid_max`.
 */

const NO_SUCH_PID = 2_147_480_002;

/** `f` with `Date.now()` at `at`: `takePermit` stamps its holder's `since` with it. */
function at<T>(time: number, f: () => T): T {
  const real = Date.now;
  Date.now = () => time;
  try {
    return f();
  } finally {
    Date.now = real;
  }
}

function slowSlot(scratch: Scratch): Built {
  const { repo, store } = seed(scratch, {
    ...SLOW_POLICY,
    slow: { ...SLOW_POLICY.slow, maxParallel: 4 },
  });
  keys(store, repo.mainId, { [SLOW_A]: "queued", [SLOW_B]: "queued" });
  publishSlowActivity(store, repo.mainId, { kind: "waiting", for: "slot" });
  const feature = repo.addWorktree("feature");
  writeFileSync(join(feature.root, "squeal.config.json"), JSON.stringify(SLOW_POLICY));
  store.worktrees.upsert({
    id: feature.id,
    root: feature.root,
    commonDir: repo.commonDir,
    isMain: false,
    registeredAt: 2,
    daemon: LIVE_DAEMON,
  });
  keys(store, feature.id, { [SLOW_A]: "running", [SLOW_B]: "queued" });
  publishSlowActivity(store, feature.id, {
    kind: "running",
    path: SLOW_A,
    paths: [SLOW_A, SLOW_B],
    since: NOW - 50_000,
    lastDurationMs: 90_000,
  });
  const dir = slowSlotDirFor(repo.commonDir);
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  const files = slotFiles(SLOW_GROUP);
  const take = (i: number, pid: number, worktreeId: string, since: number) =>
    at(since, () => takePermit(join(dir, files.permit(i)), { pid, worktreeId }));
  const held: (DatabaseSync | null)[] = [
    take(0, 1, feature.id, NOW - 60_000),
    take(1, 1, feature.id, NOW - 120_000),
    take(2, NO_SUCH_PID, repo.mainId, NOW - 30_000),
  ];
  writeFileSync(join(dir, files.permit(3)), "not a lock file");
  return {
    repo,
    store,
    daemon: { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt },
    others: [{ name: "feature", root: feature.root, id: feature.id, fixedId: "2222222222222222" }],
    release: () => {
      for (const db of held) db?.close();
    },
  };
}

export const SLOT_CASES: readonly Case[] = [{ name: "slow-slot", build: slowSlot }];
