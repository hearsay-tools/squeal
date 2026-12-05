import { testFileId } from "../keys/reverse-index.js";
import { runtimeFilesMetaKey } from "../keys/runtime-applied.js";
import type { WorktreeId } from "../types/common.js";
import type { AppliedRuntimeReader } from "../types/policy.js";
import type { ImportMissingInput } from "../types/status.js";
import type { Store } from "../types/store.js";

/** Spec 026 D28.3's reasons a runtime file keeps a tentative key from a file (`regularFileReason`). */
const UNKEYING = new Set(["missing", "not a regular file"]);

/**
 * Row 018-81: per `testFileId`, the runtime-file conflicts this worktree's
 * applied record (`writeRuntimeApplications`) names with a reason that keeps
 * the file from a key; empty when the record is absent or unreadable.
 */
export function missingInputs(
  store: Store,
  worktreeId: WorktreeId,
): Map<string, readonly ImportMissingInput[]> {
  const out = new Map<string, readonly ImportMissingInput[]>();
  const raw = store.meta.get(runtimeFilesMetaKey(worktreeId));
  if (raw === null) return out;
  let readers: unknown;
  try {
    readers = (JSON.parse(raw) as { readers?: unknown }).readers;
  } catch {
    return out;
  }
  if (!Array.isArray(readers)) return out;
  for (const reader of readers as Partial<AppliedRuntimeReader>[]) {
    if (reader.testFile === undefined || !Array.isArray(reader.conflicts)) continue;
    const found = reader.conflicts
      .filter((c) => UNKEYING.has(c.reason))
      .map((c) => ({ path: c.path, reason: c.reason }));
    if (found.length > 0) out.set(testFileId(reader.testFile), found);
  }
  return out;
}
