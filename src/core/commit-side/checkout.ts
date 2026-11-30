import type { KeysAt } from "../commit/at-keys.js";
import type { KeyAt, KeyedFile } from "../commit/at-keys-checkout.js";
import type { Changed } from "../commit/at-keys-walk.js";
import { testFileId } from "../keys/reverse-index.js";
import { recordedKind } from "../proof/evidence.js";
import type { RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { ResultRecord } from "../types/store-records.js";
import type { FileFacts, FileListing, SideFacts, SideRecord } from "./facts.js";

/*
 * Spec 023 (card 3, rows 023-97, 023-99): temporary checkout adapter for
 * `decide`. Gathers the side's and each test file's facts from `keysAtCommit`
 * (`checkoutFacts`) or a proof side's `sideKeys` checkout (`sideFacts`);
 * applies no ordering rules and builds no text.
 */

export interface CheckoutFactsInput {
  readonly commit: string;
  readonly at: KeysAt;
  readonly inCommit: (path: RelativePath) => boolean;
}

export interface CheckoutFacts {
  readonly side: SideFacts;
  readonly file: (ref: TestFileRef) => FileFacts;
}

/**
 * Gather the commit side's and each test file's facts from `keysAtCommit`'s
 * answer. Records from a temporary checkout are never the side's own tree's
 * (`byTree: false`).
 */
export function checkoutFacts(input: CheckoutFactsInput): CheckoutFacts {
  const { commit, at, inCommit } = input;
  const side: SideFacts = {
    source: "checkout",
    commit,
    ...(at.changed !== undefined && at.changed !== null ? { changed: at.changed } : {}),
    ...(at.failure !== null
      ? { checkoutFailed: { reason: at.failure.reason, detail: at.failure.detail } }
      : {}),
  };
  return {
    side,
    file: (ref) => fileFacts(at.files.get(testFileId(ref)), inCommit(ref.path)),
  };
}

function fileFacts(found: KeyAt | undefined, inCommit: boolean): FileFacts {
  if (found === undefined) {
    return { inCommit, listing: { kind: "unlisted" } };
  }
  if ("key" in found) {
    const listing: FileListing = { kind: "keyed", key: found.key };
    const records: readonly SideRecord[] = found.stored.map((record) => ({
      record,
      byTree: false,
    }));
    return { inCommit, listing, records };
  }
  return {
    inCommit,
    listing: {
      kind: "keyer",
      reason: found.notDetermined.reason,
      detail: found.notDetermined.detail,
    },
  };
}

/** Input to `sideFacts` for a proof side in a temporary checkout (`sideKeys`). */
export interface SideFactsInput {
  readonly commit: string;
  /** Keyed files passed to `beforeRemove` (used when `keys` is not given). */
  readonly keyed?: readonly KeyedFile[];
  /** Returned `KeyAt` map from `sideKeys`, keyed by `testFileId`; takes precedence when given. */
  readonly keys?: ReadonlyMap<string, KeyAt>;
  /** First path changed in the checkout (`beforeRemove`'s `change`); `null` when none. */
  readonly change?: Changed | null;
  /** True when the side runs under any condition (`hasConditions(input.conditions)`). */
  readonly conditioned: boolean;
  /** True when stored results may not be read (`forcedReason(input) !== null`). */
  readonly forced: boolean;
  /** Per-file missing source import from `missingImport`, keyed by `testFileId`. */
  readonly missingImport?: ReadonlyMap<string, RelativePath>;
  /** Per-file path git does not hold from `needsOf`, keyed by `testFileId`. */
  readonly needs?: ReadonlyMap<string, RelativePath>;
}

/**
 * Row 023-99: gather a proof side's and each test file's facts from its
 * temporary checkout (`beforeRemove` or returned `sideKeys`). Records from a
 * temporary checkout are never the side's own tree's (`byTree: false`).
 */
export function sideFacts(input: SideFactsInput): CheckoutFacts {
  const { commit, change, conditioned, forced } = input;
  const side: SideFacts = {
    source: "checkout",
    commit,
    ...(change !== undefined && change !== null ? { changed: change } : {}),
    onChanged: conditioned ? "not comparable (condition)" : "run unstored",
    stored: forced ? "none" : "reusable",
  };
  const byKeyed = new Map<string, KeyAt>();
  for (const item of input.keyed ?? []) {
    byKeyed.set(testFileId(item.ref), item.at);
  }
  return {
    side,
    file: (ref) => {
      const id = testFileId(ref);
      const found = input.keys?.get(id) ?? byKeyed.get(id);
      return sideFileFacts(id, found, input);
    },
  };
}

function sideFileFacts(id: string, found: KeyAt | undefined, input: SideFactsInput): FileFacts {
  if (found === undefined) {
    return { inCommit: true, listing: { kind: "unlisted" } };
  }
  if ("key" in found) {
    const listing: FileListing = { kind: "keyed", key: found.key };
    const records: readonly SideRecord[] = found.stored.map((record) => ({
      record,
      byTree: false,
    }));
    const missing = input.missingImport?.get(id);
    const needed = input.needs?.get(id);
    return {
      inCommit: true,
      listing,
      records,
      ...(recordsLackStage(found.stored) ? { lacksStage: true } : {}),
      ...(missing !== undefined ? { missingImport: { path: missing, code: input.commit } } : {}),
      ...(needed !== undefined ? { needs: needed } : {}),
    };
  }
  return {
    inCommit: true,
    listing: {
      kind: "keyer",
      reason: found.notDetermined.reason,
      detail: found.notDetermined.detail,
    },
  };
}

/** Review wave-14 B2: whether any failed stored record holds an error with no stage. */
function recordsLackStage(stored: readonly ResultRecord[]): boolean {
  return stored.some(
    (r) => r.outcome === "fail" && r.errors.some((error) => recordedKind(error) === "unstaged"),
  );
}
