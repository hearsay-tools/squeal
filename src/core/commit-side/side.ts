import type { NotDeterminedReason } from "../commit/at-keys-checkout.js";
import type { Changed } from "../commit/at-keys-walk.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { CheckKey } from "../types/keys.js";
import type { ResultRecord } from "../types/store-records.js";

/*
 * Spec 023 (card 3, row 023-96): the commit side's closed state set,
 * gathered facts, and one pure decision function. Adapters gather facts;
 * `decide` applies the five rules in one written order and builds no text.
 */

export type { NotDeterminedReason };

/** Next check of a refused remote disk (mirrors `NextCheck` in `src/cli/remote-outage-text.ts`). */
export interface CommitSideNextCheck {
  readonly at: string;
  readonly force: boolean;
}

/** A remote's recorded outage under `whenLost: "not-run"` (mirrors `RemoteOutage`). */
export interface CommitSideOutage {
  readonly remote: string;
  readonly state: "unreachable" | "refused" | "not connected";
  readonly reason: string | null;
  readonly since: string | null;
  readonly nextCheck?: CommitSideNextCheck | null;
}

/** Why the commit daemon was not reached or its read failed. */
export type Unreached =
  | { readonly kind: "none" }
  | { readonly kind: "problem"; readonly text: string; readonly late?: boolean }
  | { readonly kind: "read failed"; readonly detail: string }
  | { readonly kind: "tree read failed"; readonly detail: string }
  | { readonly kind: "budget" };

/** Why a commit daemon whose listing never completed lists no test file (as data). */
export type UnlistedWhy =
  | { readonly kind: "open failed"; readonly detail: string }
  | { readonly kind: "dormant"; readonly pools: string | null }
  | {
      readonly kind: "outage";
      readonly outage: CommitSideOutage;
      readonly root?: AbsolutePath;
    };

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

/** A checkout failure gathered from `keysAtCommit` (`at.failure`). */
export interface CheckoutFailure {
  readonly reason: string;
  readonly detail: string;
}

/** What happens to a keyed file when the checkout tree changed (decision 3, rule 1). */
export type ChangedPolicy = "not comparable" | "not comparable (condition)" | "run unstored";

/** Which stored results may be read without re-running (decision 3). */
export type StoredPolicy = "any" | "reusable" | "none";

/** Facts that hold for the whole commit side. */
export interface SideFacts {
  readonly source: "checkout" | "daemon";
  readonly commit: string;
  /** Daemon side: the daemon's setup state (`asked.setup` / `readyTree`). */
  readonly setup?: SideSetup;
  /** Checkout side: the first path changed by git, install, or run (`at.changed` / `change`). */
  readonly changed?: Changed;
  /** Checkout side: why the checkout failed (`at.failure`). */
  readonly checkoutFailed?: CheckoutFailure;
  /** Daemon side: why a daemon whose listing never completed lists nothing (`unlistedWhy` as data). */
  readonly unlisted?: UnlistedWhy;
  /** Daemon side: whether the call knows the change's selection (`chose` in `status-at-commit-rows.ts:94`). */
  readonly selection?: boolean;
  /** Decision 3: policy for a keyed file in a changed checkout; defaults to `"not comparable"`. */
  readonly onChanged?: ChangedPolicy;
  /** Decision 3: which stored results are readable; defaults to `"any"`. */
  readonly stored?: StoredPolicy;
}

/** How one test file is listed on the commit side. */
export type FileListing =
  | { readonly kind: "keyed"; readonly key: CheckKey }
  | { readonly kind: "unkeyed"; readonly at: "open" | "read" }
  | { readonly kind: "keyer"; readonly reason: NotDeterminedReason; readonly detail: string }
  | { readonly kind: "unlisted"; readonly wasListed?: boolean };

/** Facts gathered for one test file on a commit side. */
export interface FileFacts {
  /** Whether the commit's tree holds the file (`tree.has(ref.path)` / `committed.has(ref.path)`). */
  readonly inCommit?: boolean;
  /** How the file is listed on the side. Defaults to `{ kind: "unlisted" }` when omitted. */
  readonly listing?: FileListing;
  /** Daemon side (`proof-green-rows.ts:43`): the file's closure is not stored for its key. */
  readonly closureNotStored?: boolean;
}

/** Apply the commit side's rules in their written order. Pure, synchronous, total, builds no text. */
export function decide(side: SideFacts, file: FileFacts): CommitSideState {
  // 1. Setup (daemon side)
  if (side.setup !== undefined) {
    switch (side.setup.phase) {
      case "unreached":
        return { state: "not determined", why: { kind: "unreached", why: side.setup.why } };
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

  // 2. Listing (rule 5)
  const listing: FileListing = file.listing ?? { kind: "unlisted" };
  if (listing.kind === "unlisted") {
    if (file.inCommit === false) return { state: "absent" };
    if (side.checkoutFailed !== undefined) {
      return {
        state: "not determined",
        why: {
          kind: "checkout failed",
          reason: side.checkoutFailed.reason,
          detail: side.checkoutFailed.detail,
        },
      };
    }
    if (side.unlisted !== undefined) {
      return { state: "not determined", why: { kind: "listing incomplete", why: side.unlisted } };
    }
    if (listing.wasListed === true) {
      return { state: "not determined", why: { kind: "no longer listed" } };
    }
    return { state: "not determined", why: { kind: "no runner lists it", source: side.source } };
  }
  if (listing.kind === "keyer") {
    if (listing.reason === "absent") return { state: "absent" };
    if (listing.reason === "changed") {
      return { state: "not comparable", why: { kind: "keyer changed", detail: listing.detail } };
    }
    return {
      state: "not determined",
      why: { kind: "keyer", reason: listing.reason, detail: listing.detail },
    };
  }

  // 3. Key (rule 4)
  if (listing.kind === "unkeyed") {
    return { state: "not determined", why: { kind: "unkeyed", at: listing.at } };
  }
  if (file.closureNotStored === true) {
    return { state: "not determined", why: { kind: "closure not stored" } };
  }

  return { state: "no result", key: listing.key };
}
