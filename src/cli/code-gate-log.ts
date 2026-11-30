import type { GateRunReport } from "../core/code/gate/report.js";
import type { LogRetention } from "../core/code/gate/run-log.js";
import { RUNNER_NAMES } from "../core/code/gate/types.js";

/*
 * #197 (row 020-40): the stderr line naming the kept log folders of a gate
 * run; the log keeper itself lives in `src/core/code/gate/run-log.ts`.
 */

/**
 * The stderr line after the verdict that names each kept log, by runner in
 * the report's order, and how long they stay; `null` when none was kept.
 */
export function keptLogsLine(
  runs: readonly GateRunReport[],
  retention: LogRetention | null,
): string | null {
  const kept = runs.flatMap((run) =>
    run.log === undefined ? [] : [`${RUNNER_NAMES[run.runner]} ${run.log}`],
  );
  if (kept.length === 0) return null;
  const what = kept.length === 1 ? "log" : "logs";
  return `squeal code: ${what} of the failed or unfinished test files, ${stays(retention)}: ${kept.join("; ")}\n`;
}

function stays(retention: LogRetention | null): string {
  if (retention === null) return "kept until the store's prune";
  if (retention === "next-prune") {
    return "kept until the next prune, within about 1 h while a daemon of this repository runs (none serves this worktree)";
  }
  return `kept ${retention.days === 1 ? "1 day" : `${retention.days} days`} (store.retentionDays)`;
}
