import type { Changed } from "../commit/at-keys-walk.js";
import type { RelativePath } from "../types/common.js";
import type { CheckKey } from "../types/keys.js";
import type { ResultRecord } from "../types/store-records.js";
import type {
  FileFacts,
  FileListing,
  KeptWhy,
  NotDeterminedReason,
  SideFacts,
  SideRecord,
  SideSetup,
  UnlistedWhy,
  Unreached,
} from "./facts.js";

/*
 * Spec 023 (card 3, row 023-96): the commit side's closed state set and one
 * pure decision function. Adapters gather facts; `decide` applies the five
 * rules in one written order and builds no text.
 */

export type {
  ChangedPolicy,
  CheckoutFailure,
  CommitSideNextCheck,
  CommitSideOutage,
  FileAskError,
  FileFacts,
  FileListing,
  KeptWhy,
  NotDeterminedReason,
  OtherKeyStored,
  ProjectSetupFailure,
  SetupCovers,
  SideFacts,
  SideRecord,
  SideSetup,
  StoredPolicy,
  UnlistedWhy,
  Unreached,
} from "./facts.js";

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
  | { readonly kind: "other key"; readonly stored: CheckKey; readonly asked: CheckKey }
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
  | { readonly state: "absent"; readonly detail: string | null }
  | {
      readonly state: "not run";
      readonly why:
        | { readonly kind: "setup"; readonly text: string; readonly group?: string }
        | { readonly kind: "budget" };
    }
  | { readonly state: "not comparable"; readonly why: NotComparable }
  | { readonly state: "not determined"; readonly why: NotDetermined };

/** Apply the commit side's rules in their written order. Pure, synchronous, total, builds no text. */
export function decide(side: SideFacts, file: FileFacts): CommitSideState {
  // 1. Setup: a changed daemon tree covers every file (status-at-commit-rows.ts:127; proof-green.ts:265).
  if (side.setup?.phase === "changed") {
    return {
      state: "not comparable",
      why: { kind: "changed", changed: side.setup.changed, condition: false },
    };
  }
  // Under setupCovers "every file" (proof), unreached/failed/installing answer every file before refusal/listing/key.
  if (side.setupCovers === "every file") {
    const setup = unlistedSetupState(side.setup);
    if (setup !== null) return setup;
  }
  // Terminal ask / pre-ask budget (proof-green-run.ts:57-68,81-83) precedes refusal, row, key and records.
  const terminal = terminalAskState(file);
  if (terminal !== null) return terminal;
  // Daemon refusal (D4.9) precedes row and key lookup (status-at-commit-rows.ts:128-131; proof-green-run.ts:143-145).
  if (file.daemonRefused !== undefined) {
    return { state: "not comparable", why: { kind: "daemon refused", text: file.daemonRefused } };
  }

  // 2. Listing (rule 5) and 3. Key (rule 4)
  const listing: FileListing = file.listing ?? { kind: "unlisted" };
  if (listing.kind !== "keyed") return unkeyedOrUnlisted(side, file, listing);
  const { key } = listing;
  if (file.closureNotStored === true) {
    return { state: "not determined", why: { kind: "closure not stored" } };
  }

  // 4. Changed tree (rule 1, checkout)
  const changed = changedState(side);
  if (changed !== null) return changed;

  // 5. Closure (rule 2)
  const closure = closureState(file);
  if (closure !== null) return closure;

  // 6. Folder (rule 3) and 7. Records
  return folderAndRecords(side, file, key);
}

function terminalAskState(file: FileFacts): CommitSideState | null {
  if (file.terminalBudget === true) return { state: "not run", why: { kind: "budget" } };
  if (file.terminalAsk !== undefined) {
    return {
      state: "not determined",
      why: { kind: "ask", why: file.terminalAsk.why, text: file.terminalAsk.text },
    };
  }
  return null;
}

function unlistedSetupState(setup: SideSetup | undefined): CommitSideState | null {
  if (setup === undefined || setup.phase === "ready" || setup.phase === "changed") return null;
  switch (setup.phase) {
    case "unreached":
      return { state: "not determined", why: { kind: "unreached", why: setup.why } };
    case "failed":
      return { state: "not run", why: { kind: "setup", text: setup.text } };
    case "installing":
      return { state: "pending", key: "", phase: "setting up" };
  }
}

function unkeyedOrUnlisted(
  side: SideFacts,
  file: FileFacts,
  listing: Exclude<FileListing, { readonly kind: "keyed" }>,
): CommitSideState {
  if (listing.kind === "unkeyed") {
    return { state: "not determined", why: { kind: "unkeyed", at: listing.at } };
  }
  if (listing.kind === "keyer") {
    if (listing.reason === "absent") return { state: "absent", detail: listing.detail };
    if (listing.reason === "changed") {
      return { state: "not comparable", why: { kind: "keyer changed", detail: listing.detail } };
    }
    return {
      state: "not determined",
      why: { kind: "keyer", reason: listing.reason, detail: listing.detail },
    };
  }
  // Unlisted daemon files read unreached, failed, and installing setup before absent (status-at-commit-rows.ts:181-188).
  const setup = unlistedSetupState(side.setup);
  if (setup !== null) return setup;
  if (file.inCommit === false) return { state: "absent", detail: null };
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

function changedState(side: SideFacts): CommitSideState | null {
  if (side.changed === undefined) return null;
  const onChanged = side.onChanged ?? "not comparable";
  if (onChanged === "run unstored") return null;
  return {
    state: "not comparable",
    why: {
      kind: "changed",
      changed: side.changed,
      condition: onChanged === "not comparable (condition)",
    },
  };
}

function closureState(file: FileFacts): CommitSideState | null {
  if (file.missingImport !== undefined) {
    return {
      state: "not comparable",
      why: { kind: "imports", path: file.missingImport.path, code: file.missingImport.code },
    };
  }
  if (file.needs !== undefined) {
    return { state: "not comparable", why: { kind: "needs", path: file.needs } };
  }
  return null;
}

function folderAndRecords(side: SideFacts, file: FileFacts, key: CheckKey): CommitSideState {
  const all = file.records ?? [];
  const mine = all.filter((r) => r.byTree);
  if (file.ownOnly !== undefined && mine.length === 0 && all.length > 0) {
    return { state: "not comparable", why: { kind: "own only", text: file.ownOnly } };
  }
  const effective = file.ownOnly === undefined ? all : mine;
  const result = readableResult(side, file, key, effective);
  if (result !== null) return result;
  return afterRecords(side, file, key);
}

function readableResult(
  side: SideFacts,
  file: FileFacts,
  key: CheckKey,
  effective: readonly SideRecord[],
): CommitSideState | null {
  if (effective.length === 0 || side.changed !== undefined) return null;
  const stored = side.stored ?? "any";
  if (stored === "none" || (stored === "reusable" && file.lacksStage === true)) return null;
  const newest = effective.reduce((a, b) =>
    b.record.provenance.recordedAt > a.record.provenance.recordedAt ? b : a,
  );
  return {
    state: "result",
    key,
    records: effective.map((r) => r.record),
    byTree: newest.byTree,
    ranHere: file.queued === true && effective.some((r) => r.byTree),
  };
}

function afterRecords(side: SideFacts, file: FileFacts, key: CheckKey): CommitSideState {
  if (file.pending !== undefined) return { state: "pending", key, phase: file.pending };
  if (file.otherKey !== undefined) {
    return {
      state: "not determined",
      why: { kind: "other key", stored: file.otherKey.stored, asked: file.otherKey.asked },
    };
  }
  if (file.projectSetup !== undefined) {
    return {
      state: "not run",
      why: { kind: "setup", text: file.projectSetup.text, group: file.projectSetup.group },
    };
  }
  if (file.kept !== undefined) {
    return { state: "not determined", why: { kind: "kept", why: file.kept } };
  }
  if (file.rowPending !== undefined) return { state: "pending", key, phase: file.rowPending };
  if (side.selection === true && file.queued !== true) {
    return { state: "not selected", key, closure: file.closure ?? "unchecked" };
  }
  if (side.source === "checkout") {
    return { state: "to run", key, store: side.changed === undefined && side.stored !== "none" };
  }
  return { state: "no result", key };
}
