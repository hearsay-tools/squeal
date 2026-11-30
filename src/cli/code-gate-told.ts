import type { TeardownWarnings } from "../core/code/gate/evidence.js";
import type { BaseEvent } from "../core/code/gate/session.js";
import { POLICY_FILE } from "../core/daemon/policy.js";
import { estimateText, preRunText, wholeProjectText } from "./code-gate-prerun.js";
import { overrunText } from "./code-gate-progress.js";

/*
 * Spec 020 (row 020-71): CLI wording for `gateAtBase`'s event stream.
 * One exhaustive switch over `BaseEvent` maps each event from the core
 * session to today's stderr text or teardown collector.
 */

/** Turns each `BaseEvent` from `gateAtBase` into stderr lines or teardown warnings. */
export function baseWords(
  stderr: (text: string) => void,
  teardowns: TeardownWarnings,
): (event: BaseEvent) => void {
  return (event) => {
    switch (event.kind) {
      case "policy-problem":
        stderr(`squeal code: ${POLICY_FILE} at ${event.commit.slice(0, 8)}: ${event.text}\n`);
        return;
      case "note":
        stderr(`squeal code: ${event.text}\n`);
        return;
      case "selected":
        stderr(preRunText(event.summary, event.changed));
        return;
      case "estimated":
        stderr(
          wholeProjectText(event.wholeProjects, event.budget.fit) +
            estimateText(event.estimates, event.leftSeconds, event.budget),
        );
        return;
      case "prepare-output":
        stderr(event.text);
        return;
      case "overran":
        stderr(overrunText(event.file));
        return;
      case "teardown":
        teardowns.hear(event.files);
        return;
      default: {
        const exhaustive: never = event;
        return exhaustive;
      }
    }
  };
}
