import type { AskedEnd } from "../../src/cli/status-wait-ask.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import type { SetupCheckId } from "../../src/core/types/check.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { A, B, C, NOW, ref, repoWith } from "../cli/status-wait-fixture.js";
import type { Seeded } from "./types.js";

/** A global setup check at `testPath` in `project` (default `""`). */
export function setupCheck(testPath: string, project = ""): SetupCheckId {
  return { kind: "setup", project, testPath };
}

/** One revision change entry for an unlisted revision. */
export interface PendingChange {
  readonly path: string;
  readonly oldHash: string | null;
  readonly newHash: string | null;
}

/** An unrelated content edit: it changes no closure the listing would re-resolve. */
export const UNRELATED_CHANGE: PendingChange = {
  path: "src/other.ts",
  oldHash: "a",
  newHash: "b",
};

/** B and C current at revision 4, A queued; revision 5 (`changes`) is stored and not listed. */
export function unlistedRepo(changes: readonly PendingChange[] = [UNRELATED_CHANGE]): Seeded {
  const { repo, store } = repoWith([A], [B, C]);
  store.revisions.append({
    worktreeId: repo.mainId,
    createdAt: NOW - 10_000,
    head: null,
    dirty: false,
    trigger: "watch",
    changes: [...changes],
  });
  recordRefinedApplied(store, repo.mainId, 4 as RevisionNumber);
  return { repo, store };
}

/** An asked run whose request the daemon has not taken yet. */
export function untakenRun(
  testFile: TestFileRef,
  key: CheckKey,
  state: "stale" | "unknown" = "stale",
): AskedEnd {
  return {
    testFile,
    key,
    state,
    answer: "queued",
    record: "req-1",
    pending: true,
    untaken: true,
  };
}

export { ref };
