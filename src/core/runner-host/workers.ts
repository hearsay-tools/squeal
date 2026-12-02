import { setTimeout as sleep } from "node:timers/promises";
import { CHILD_VARIABLE } from "../daemon/escaped.js";
import {
  IDLE_IO_ARGS,
  ioClassRestoreArgs,
  readIoClass,
  runPriority,
  setIoClass,
} from "../daemon/low-priority.js";
import { HOST } from "../daemon/outlived.js";
import {
  childrenOf,
  exited,
  GRACE_MS,
  lifeOf,
  type ProcessEntry,
  TICKS_PER_SECOND,
  uptimeTicks,
} from "../daemon/terminate.js";
import type { RunOptions, RunReport } from "../types/runner.js";

/*
 * Spec 021 D8 (row 021-11) and spec 025 Wave 13 (row 025-46): what the host
 * does around each run. CPU niceness is inherited from the host process itself
 * (`spawnRunnerHost`), with no 100 ms `/proc` walk. On Linux, a `"low"` run
 * sets the host's I/O scheduling class to `ionice -c 3` before `run()` starts
 * so every Vitest fork and spawned test process inherits idle I/O from its
 * first instruction, and restores the prior class once no `"low"` run is in
 * flight. Once the run resolves, the host waits up to the grace for its marked
 * children to be gone, so the daemon's sweep after the reply finds only what a
 * test left behind (001 D12).
 */

/** Runs `run` with its workers handled. */
export type RunAround = (options: RunOptions, run: () => Promise<RunReport>) => Promise<RunReport>;

/** A run's mark, `<token>:<lane>`, as `EscapedChildren.envFor` makes it. */
function markOf(options: RunOptions): { token: string; lane: string } | null {
  const value = options.childEnv?.[CHILD_VARIABLE];
  if (value === undefined) return null;
  const colon = value.indexOf(":");
  return colon < 0 ? null : { token: value.slice(0, colon), lane: value.slice(colon + 1) };
}

/**
 * The host's `RunAround` on Linux, `self` its own process; elsewhere each run
 * as it is, as the daemon does. `hostIo` enables host-level `ionice -c 3`
 * for Vitest hosts (one host per low Vitest lane, no fork outlives a run);
 * process runners (`node-test`, `pytest`, `jest`) share one host across
 * normal and low lanes and wrap each low child in `ionice -c 3 --` at spawn.
 */
export function hostWorkers(self: number = process.pid, hostIo = true): RunAround {
  let lowInFlight = 0;
  let restoreArgs: readonly string[] | null = null;
  let pendingIdle: Promise<void> | null = null;
  return async (options, run) => {
    if (process.platform !== "linux") return run();
    const mark = markOf(options);
    const since = mark === null ? 0 : Math.max(0, uptimeTicks() - TICKS_PER_SECOND);
    // One host per low Vitest lane, no fork outlives a run: host-level ionice -c 3
    // reaches every Vitest fork without affecting any normal lane.
    const low = hostIo && runPriority(options.priority, options.lane ?? mark?.lane ?? "") === "low";
    if (low) {
      if (lowInFlight++ === 0) {
        pendingIdle = (async () => {
          const prior = ioClassRestoreArgs(await readIoClass(self));
          if (prior !== null && (await setIoClass(self, IDLE_IO_ARGS))) {
            restoreArgs = prior;
          }
        })();
      }
      await pendingIdle;
    }
    try {
      return await run();
    } finally {
      if (low && --lowInFlight === 0) {
        pendingIdle = null;
        if (restoreArgs !== null) {
          const args = restoreArgs;
          restoreArgs = null;
          await setIoClass(self, args);
        }
      }
      if (mark !== null) await workersGone(self, `${mark.token}:${mark.lane}`, since);
    }
  };
}

/**
 * Waits up to the grace for the children of `self` started since `since`
 * that carry `mark`, or are exiting, to be gone, every thread of theirs.
 */
async function workersGone(self: number, mark: string, since: number): Promise<void> {
  const candidates = childrenOf(self).flatMap((pid) => {
    const life = lifeOf(pid);
    return life !== null && life.start >= since ? [life] : [];
  });
  const marks = await Promise.all(candidates.map(({ pid }) => HOST.variable(pid, CHILD_VARIABLE)));
  let left: ProcessEntry[] = candidates.filter((life, i) => life.dying || marks[i] === mark);
  const deadline = Date.now() + GRACE_MS;
  left = left.filter((entry) => !exited(entry));
  while (left.length > 0 && Date.now() < deadline) {
    await sleep(25);
    left = left.filter((entry) => !exited(entry));
  }
}
