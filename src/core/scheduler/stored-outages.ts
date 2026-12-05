import { testFileId } from "../keys/reverse-index.js";
import { storedNotRun } from "../not-run.js";
import type { WorktreeId } from "../types/common.js";
import type { NotRunReason } from "../types/not-run.js";
import type { Store } from "../types/store.js";
import type { FileState } from "./files.js";
import type { Ledger } from "./ledger.js";

/*
 * Row 026-108 S2 (#352; spec 026 D8.3, D14; 021 D13): a daemon learns a
 * file's not-run reason only from its own `markUnknown`. A daemon that
 * starts after its predecessor lost the remote finds the files that outage
 * left UNKNOWN in the store alone, so its recovery matched none of them,
 * and they stayed UNKNOWN until an edit (695 files in #352).
 *
 * These are those files, as status names their reason (`unknownReasons`):
 * the file's stored state is UNKNOWN and the store's unknown-run record of
 * that state's summary carries a not-run reason `match` accepts. Only a
 * file this ledger never marked, keyed, with no result at its key, and not
 * queued, running or blocked: nothing else would run it. An UNKNOWN file
 * for another reason, or one whose record names another summary (a later
 * state), is not taken.
 */
export function storedOutages(
  store: Store,
  worktreeId: WorktreeId,
  ledger: Ledger,
  match: (reason: NotRunReason) => boolean,
): FileState[] {
  const runs = new Map<string, { readonly reason: string }>();
  for (const run of store.failures.unknownRuns(worktreeId)) {
    const notRun = storedNotRun(run.notRun, run.reason);
    if (notRun !== undefined && match(notRun)) runs.set(testFileId(run.testFile), run);
  }
  if (runs.size === 0) return [];
  const candidates: FileState[] = [];
  for (const file of ledger.files.values()) {
    if (file.key === null || file.resultKey === file.key || file.unknownKey !== null) continue;
    if (file.blocked !== null || file.phase !== null || !runs.has(file.id)) continue;
    candidates.push(file);
  }
  if (candidates.length === 0) return [];
  const summaries = new Map<string, string>();
  for (const state of store.knownStates.list(
    worktreeId,
    candidates.map((f) => f.ref),
  )) {
    if (state.validity !== "unknown" || state.summary === null) continue;
    summaries.set(
      testFileId({ project: state.check.project, path: state.check.testPath }),
      state.summary,
    );
  }
  return candidates.filter((file) => summaries.get(file.id) === runs.get(file.id)?.reason);
}
