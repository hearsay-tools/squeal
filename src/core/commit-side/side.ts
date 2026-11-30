import type { KeyAt } from "../commit/at-keys-checkout.js";
import type { Changed } from "../commit/at-keys-walk.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { CheckKey } from "../types/keys.js";
import type { ResultRecord } from "../types/store-records.js";

/*
 * Spec 023 (card 3, row 023-96): the commit side's closed state set,
 * gathered facts, and one pure decision function. Adapters gather facts;
 * `decide` applies the five rules in one written order and builds no text.
 */

/** Why the keyer could not determine a file's key. */
export type NotDeterminedReason = Extract<
  KeyAt,
  { readonly notDetermined: unknown }
>["notDetermined"]["reason"];

/** Why the commit daemon was not reached or its read failed. */
export type Unreached =
  | { readonly kind: "none" }
  | { readonly kind: "problem"; readonly text: string }
  | { readonly kind: "read failed"; readonly detail: string }
  | { readonly kind: "tree read failed"; readonly detail: string }
  | { readonly kind: "budget" };

/** Why a commit daemon whose listing never completed lists no test file (as data). */
export type UnlistedWhy =
  | { readonly kind: "open failed"; readonly detail: string }
  | { readonly kind: "dormant"; readonly pools: readonly string[] | null }
  | { readonly kind: "outage"; readonly detail: string; readonly root?: AbsolutePath };

/** Why the commit daemon kept no result after a run or wait. */
export type KeptWhy =
  | { readonly kind: "summary"; readonly summary: string }
  | { readonly kind: "no result"; readonly key: CheckKey };

/** Why a commit side's result would not be the commit's (GLOSSARY: Not comparable). */
export type NotComparable =
  | { readonly kind: "changed"; readonly changed: Changed; readonly condition: boolean }
  | { readonly kind: "keyer changed"; readonly detail: string }
  | { readonly kind: "imports"; readonly path: RelativePath; readonly code: string }
  | { readonly kind: "needs"; readonly path: RelativePath }
  | { readonly kind: "daemon refused"; readonly text: string }
  | { readonly kind: "own only"; readonly text: string };

/** Why it is not known whether the commit has a result. */
export type NotDetermined =
  | { readonly kind: "unreached"; readonly why: Unreached }
  | {
      readonly kind: "ask";
      readonly why: "refused" | "failed" | "not kept";
      readonly text: string | null;
    }
  | { readonly kind: "keyer"; readonly reason: NotDeterminedReason; readonly detail: string }
  | { readonly kind: "checkout failed"; readonly reason: string; readonly detail: string }
  | { readonly kind: "listing incomplete"; readonly why: UnlistedWhy }
  | { readonly kind: "no runner lists it"; readonly source: "checkout" | "daemon" }
  | { readonly kind: "no longer listed" }
  | { readonly kind: "unkeyed"; readonly at: "open" | "read" }
  | { readonly kind: "closure not stored" }
  | { readonly kind: "kept"; readonly why: KeptWhy };

/** The closed state set of one test file on a commit side. */
export type CommitSideState =
  | {
      readonly state: "result";
      readonly key: CheckKey;
      readonly records: readonly ResultRecord[];
      /** The side's own tree wrote the newest record at the key. */
      readonly byTree: boolean;
      /** This call's ask queued it and the tree wrote a record at the key. */
      readonly ranHere: boolean;
    }
  | { readonly state: "to run"; readonly key: CheckKey; readonly store: boolean }
  | {
      readonly state: "pending";
      readonly key: CheckKey | "";
      readonly phase: "queued" | "running" | "setting up";
    }
  | {
      readonly state: "not selected";
      readonly key: CheckKey;
      readonly closure: "complete" | "incomplete" | "unchecked";
    }
  | { readonly state: "no result"; readonly key: CheckKey }
  | { readonly state: "absent" }
  | {
      readonly state: "not run";
      readonly why:
        | { readonly kind: "setup"; readonly text: string; readonly group?: string }
        | { readonly kind: "budget" };
    }
  | { readonly state: "not comparable"; readonly why: NotComparable }
  | { readonly state: "not determined"; readonly why: NotDetermined };

/** The commit daemon's setup state, as gathered for a daemon side. */
export type SideSetup =
  | { readonly phase: "ready" }
  | { readonly phase: "installing" }
  | { readonly phase: "failed"; readonly text: string }
  | { readonly phase: "changed"; readonly changed: Changed }
  | { readonly phase: "unreached"; readonly why: Unreached };

/** Facts that hold for the whole commit side. */
export interface SideFacts {
  readonly source: "checkout" | "daemon";
  readonly commit: string;
  readonly setup?: SideSetup;
}

/** Facts gathered for one test file on a commit side. */
export interface FileFacts {
  readonly inCommit?: boolean;
}

/** Apply the commit side's rules in their written order. Pure, synchronous, total, builds no text. */
export function decide(side: SideFacts, _file: FileFacts): CommitSideState {
  // 1. Setup (daemon side)
  if (side.setup !== undefined) {
    switch (side.setup.phase) {
      case "unreached":
        return side.setup.why.kind === "budget"
          ? { state: "not run", why: { kind: "budget" } }
          : { state: "not determined", why: { kind: "unreached", why: side.setup.why } };
      case "failed":
        return { state: "not run", why: { kind: "setup", text: side.setup.text } };
      case "installing":
        return { state: "pending", key: "", phase: "setting up" };
      case "changed":
        return {
          state: "not comparable",
          why: { kind: "changed", changed: side.setup.changed, condition: false },
        };
      case "ready":
        break;
    }
  }
  return { state: "absent" };
}
