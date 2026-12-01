import type { SyncState } from "../../src/cli/status-sync.js";
import type { AskedEnd } from "../../src/cli/status-wait-ask.js";
import type { SelectionRead } from "../../src/cli/verdict.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import type { FakeRepo } from "../status/helpers.js";

/** A seeded worktree and store, as `repoWith` builds them. */
export interface Seeded {
  readonly repo: FakeRepo;
  readonly store: Store;
}

/** One test file's pinned answer in the table (`standing` is its `kind` only). */
export interface ExpectedFile {
  readonly path: string;
  readonly state: string;
  readonly verdict?: string;
  readonly standing?: string;
}

/** The whole pinned answer of a case: all literals written after running today's code. */
export interface Expected {
  readonly files: readonly ExpectedFile[];
  /** `JSON.stringify` of the `FileVerdict`, so key order is pinned. */
  readonly counts: string;
  /** `JSON.stringify` of `readClasses`'s value on the same store. */
  readonly pollCounts: string;
  /** `"pass"`, `"fail"` or `"none: <reason>"`. */
  readonly result: string;
  readonly code: 0 | 1 | 3;
  readonly verdictCode: 0 | 1 | 3;
}

/** One row of the verdict table: store seed, selection, wait facts, and literal expected answer. */
export interface VerdictCase {
  readonly id: string;
  readonly name: string;
  readonly seed: () => Seeded;
  /** Selected files, or `null` for the whole worktree (`readVerdict(store, id)`). */
  readonly selected: readonly TestFileRef[] | null;
  /** Files counted in the verdict; defaults to `selected`. */
  readonly held?: readonly TestFileRef[] | null;
  /** Whether every named path is a listed test file (`fixedSelection`); defaults to `true`. */
  readonly fixed?: boolean;
  readonly outcome?: SelectionRead["outcome"];
  readonly sync?: SyncState;
  readonly snapshot?: boolean;
  readonly lapsed?: boolean;
  readonly lapseCovered?: boolean;
  readonly focusFailed?: boolean;
  readonly unmatched?: number;
  readonly notRun?: number;
  readonly pendingDiscovery?: number;
  readonly untaken?: readonly AskedEnd[];
  readonly expected: Expected;
}
