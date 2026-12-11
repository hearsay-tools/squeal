import { testFileId } from "../keys/reverse-index.js";
import type { RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { SchedulerContext } from "./context.js";

/**
 * Row 025-65 (review 025-w20 B1): ends the touch of each path the start
 * found touched (`WorktreeKeys.startTouched`) that no file of `refs` still
 * owes a walk for. A file owes one when its stored list names the path and
 * no walk in this process returned a list for it (`WorktreeKeys.walked`): a
 * failed walk, a file not walked, a list the lookup took from the store.
 * Each answered path leaves `startTouched` and the stat cache's hold, and
 * its entry, as it stands in memory, is stored with its real stat. The rest
 * stay held: no stored record naming one proves a closure in this process,
 * and the next start finds each touched again (its stored row's
 * `unknownStat`). A touch no list names is answered here at once.
 */
export function answerTouched(context: SchedulerContext, refs: readonly TestFileRef[]): void {
  const { keys, store, worktreeId } = context;
  const touched = keys.startTouched;
  if (touched.size === 0) return;
  const owed = new Set<RelativePath>();
  for (const ref of refs) {
    if (keys.walked.has(testFileId(ref))) continue;
    for (const path of store.testFiles.get(ref)?.closure.paths ?? []) {
      if (touched.has(path)) owed.add(path);
    }
  }
  const answered = [...touched].filter((path) => !owed.has(path));
  const records = answered.flatMap((path) => keys.cache.get(path) ?? []);
  // The write first: a rolled-back one leaves the paths held, as the store still has them.
  if (records.length > 0) store.transaction(() => store.fileHashes.upsertMany(worktreeId, records));
  for (const path of answered) {
    keys.cache.held.delete(path);
    touched.delete(path);
  }
}
