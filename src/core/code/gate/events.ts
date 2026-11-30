import type { RelativePath } from "../../types/common.js";
import type { TestFileRef } from "../../types/keys.js";
import type { RunEstimate } from "./estimate.js";
import type { KeeperDecisions } from "./keep-pass.js";
import type { BudgetTold } from "./plan.js";
import type { SelectionSummary } from "./prerun.js";
import type { Overrun } from "./progress.js";
import type { WholeProject } from "./setup-selection.js";
import type { ChangedSet, TestFileEvidence } from "./types.js";

/*
 * Spec 020 (row 020-73): the gate session's event union and the collector's
 * typed progress channel. Each entry point names the event kinds its listener
 * owns so the collector does no work for any kind outside `kinds`.
 */

export type KeepDecided = KeeperDecisions;

export type GateEvent =
  | { readonly kind: "policy-problem"; readonly commit: string; readonly text: string }
  | { readonly kind: "note"; readonly text: string }
  | { readonly kind: "selected"; readonly summary: SelectionSummary; readonly changed: ChangedSet }
  | {
      readonly kind: "estimated";
      readonly estimates: readonly RunEstimate[];
      readonly leftSeconds: number;
      readonly budget: BudgetTold;
      readonly wholeProjects: readonly WholeProject[];
    }
  | { readonly kind: "prepare-output"; readonly text: string }
  | { readonly kind: "overran"; readonly file: Overrun }
  | { readonly kind: "teardown"; readonly files: readonly RelativePath[] }
  | {
      readonly kind: "run-ended";
      readonly files: readonly {
        readonly ref: TestFileRef;
        readonly evidence: TestFileEvidence;
      }[];
    }
  | { readonly kind: "keep-decided"; readonly so: KeepDecided };

/** The kinds one run's listener owns, and the listener. The collector does no work for a kind outside `kinds`. */
export interface GateTell {
  readonly kinds: ReadonlySet<GateEvent["kind"]>;
  readonly to: (event: GateEvent) => void;
}

/** The callback for one kind, or undefined when this run's listener does not own it. */
export function hears<K extends GateEvent["kind"]>(
  tell: GateTell | undefined,
  kind: K,
): ((event: Extract<GateEvent, { kind: K }>) => void) | undefined {
  if (tell === undefined || !tell.kinds.has(kind)) return undefined;
  return (event) => tell.to(event);
}
