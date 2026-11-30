import type { KeysAt } from "../commit/at-keys.js";
import type { KeyAt } from "../commit/at-keys-checkout.js";
import { testFileId } from "../keys/reverse-index.js";
import type { RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { FileFacts, FileListing, SideFacts, SideRecord } from "./facts.js";

/*
 * Spec 023 (card 3, row 023-97): temporary checkout adapter for `decide`.
 * Gathers the side's and each test file's facts from `keysAtCommit`'s answer;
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
