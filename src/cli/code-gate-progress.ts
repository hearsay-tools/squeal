import type { Overrun } from "../core/code/gate/progress.js";
import { RUNNER_NAMES } from "../core/code/gate/types.js";

/*
 * Spec 020 row 020-43 (#196): the stderr line of a file that runs past its
 * estimate, written once while it still runs, so the file that holds the
 * budget has a name before the report.
 */

/**
 * One line: the runner, the file, how long it has run against its stored
 * seconds, and how much of the budget is used. With `--json` it goes to
 * stderr too, as every line but the report does (D14.4).
 */
export function overrunText(file: Overrun): string {
  const stored =
    file.storedSeconds === null
      ? "no stored duration"
      : `stored: ${Math.round(file.storedSeconds)} s`;
  const used = `${file.usedSeconds} s of the ${file.budgetSeconds} s budget used`;
  return `squeal code: ${RUNNER_NAMES[file.runner]} is still running ${file.path} after ${file.seconds} s (${stored}); ${used}\n`;
}
