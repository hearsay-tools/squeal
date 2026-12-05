import type { KeyChange } from "../keys/key-index.js";
import { testFileId } from "../keys/reverse-index.js";
import { isBusy } from "../store/connection.js";
import type { ProjectName } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import { NOTHING_CHANGED, type SchedulerContext } from "./context.js";
import { classify } from "./files.js";
import type { Ledger } from "./ledger.js";
import { readRefined } from "./refined.js";

/*
 * Row 018-80 (`research/import-shared-closure-proof.md`, limit 2): a
 * worktree whose runner keying is deferred (a dormant remote, spec 026
 * D14.2, or a policy with no test group at `edit` or `pause`, D1) keyed its
 * files at its start from the stored lists. A CI import then adds the
 * export's observed entries the store lacked (spec 018 D3, step 4) and
 * re-keys CI's results over this worktree's lists with them (D11). The
 * regrow that would key the files with the entries is runner work, owed to
 * the next explicit request (`importRequest` with `waits` false), so each
 * file the entries complete read "content differs" until a restart: a fresh
 * Squawk clone adopted 174 of 2,259 exported files at its first start. The
 * import now keys those files from the lists the worktree already keys by
 * plus the new entries, as a start does (`dormantLookup`), and looks them up:
 * no runner call, nothing queued, no wake.
 */

/** What the import's re-key here did: the files whose key moved, and the current ones among them. */
export interface ImportKeyed {
  readonly moved: number;
  readonly current: number;
}

/**
 * Under the scheduler's lock: keys again the files of `projects` whose
 * observed set the import grew (`WorktreeKeys.regrowDeferred`) and the
 * start-up paths it added, hashes the paths they name for the first time,
 * and settles them with no miss queued. A tentative key the lookup found no
 * result at is dropped, as the start drops it. A key whose result is
 * another worktree's unconfirmed failure is held, not queued, and wakes
 * nothing (spec 026 D14.5 as amended: an import is no wake); the next wake
 * confirms it. The commit is written in slices, as the start's; a busy
 * store leaves the rest to the next commit (row 011-126).
 */
export async function keyImportHere(
  context: SchedulerContext,
  ledger: Ledger,
  projects: readonly ProjectName[],
): Promise<ImportKeyed> {
  const { keys } = context;
  const touched = new Map<string, TestFileRef>();
  const touch = (changes: readonly KeyChange[]) => {
    for (const { testFile } of changes) touched.set(testFileId(testFile), testFile);
  };
  touch(await keys.regrowStartup());
  const regrown = keys.regrowDeferred(projects);
  touch(regrown.changes);
  touch(await keys.trackUntracked());
  // Review 0.1.755 B1: a tentative key ends here even when no key moved, so no pin stays `null`.
  for (const ref of regrown.tentative) touched.set(testFileId(ref), ref);
  if (touched.size === 0) return { moved: 0, current: 0 };
  const held = new Set<string>();
  ledger.settle(touched.values(), NOTHING_CHANGED, { queueMisses: false, heldFails: held });
  const isCurrent = (ref: TestFileRef) => {
    const file = ledger.file(ref);
    return file !== undefined && classify(file) === "current";
  };
  const back = keys.settleTentative(isCurrent);
  ledger.settle(back, NOTHING_CHANGED, { queueMisses: false, heldFails: held });
  // In slices, as the start's (row 025-10), at the refined revision the store records: an
  // import moves no revision. None recorded: one transaction.
  const refined = readRefined(context.store, context.worktreeId);
  try {
    await ledger.commitInSlices(refined === null ? {} : { refined });
  } catch (error) {
    if (!isBusy(error)) throw error;
  }
  return { moved: touched.size, current: [...touched.values()].filter(isCurrent).length };
}
