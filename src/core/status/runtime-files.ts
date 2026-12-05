import { loadPolicy } from "../daemon/policy.js";
import { isRecord } from "../fs/json.js";
import { testFileId } from "../keys/reverse-index.js";
import {
  type AppliedRuntimeFiles,
  runtimeFilesMetaKey,
  runtimePolicySignature,
} from "../keys/runtime-applied.js";
import type { TestFileRef } from "../types/keys.js";
import type { RuntimeFilesStatus } from "../types/policy.js";
import type { Store } from "../types/store.js";

export function runtimeFilesStatus(
  store: Store,
  worktreeId: string,
  root: string,
): RuntimeFilesStatus | undefined {
  const policy = loadPolicy(root).policy;
  let applied: AppliedRuntimeFiles | undefined;
  try {
    const raw = store.meta.get(runtimeFilesMetaKey(worktreeId));
    if (raw !== null) {
      const parsed: unknown = JSON.parse(raw);
      if (
        isRecord(parsed) &&
        typeof parsed.signature === "string" &&
        Array.isArray(parsed.readers) &&
        Array.isArray(parsed.notes)
      )
        applied = parsed as unknown as AppliedRuntimeFiles;
    }
  } catch {
    /* A missing applied snapshot cannot establish a verified exclusion. */
  }
  if (policy.runtimeFiles.length === 0 && !applied?.readers.length) return undefined;
  const rows = new Map(
    store.testFileKeys.list(worktreeId).map((row) => [testFileId(row.testFile), row.key]),
  );
  const readers = applied?.readers ?? [];
  return {
    pending:
      applied?.signature !== runtimePolicySignature(policy) ||
      readers.some(
        (reader) => !reader.verified || rows.get(testFileId(reader.testFile)) !== reader.key,
      ),
    readers,
    notes: applied?.notes ?? [],
  };
}

/**
 * Row 026-105: one line per runtime file path and reason, with the count of
 * test files and their projects; a single reader keeps its test file named.
 * `--json` prints `RuntimeFilesStatus` itself, so every reader stays there.
 */
export function runtimeFilesLines(status: RuntimeFilesStatus | undefined): string[] {
  if (status === undefined) return [];
  const prefix = status.pending ? "Last applied runtime file" : "Runtime file";
  const groups = new Map<string, Map<string, TestFileRef>>();
  const add = (head: string, testFile: TestFileRef) => {
    const files = groups.get(head) ?? new Map<string, TestFileRef>();
    files.set(testFileId(testFile), testFile);
    groups.set(head, files);
  };
  for (const reader of status.readers) {
    for (const path of reader.paths)
      add(`${prefix}: ${path} (observed bytes excluded by policy)`, reader.testFile);
    for (const conflict of reader.conflicts)
      add(`Runtime file conflict: ${conflict.path} (${conflict.reason})`, reader.testFile);
  }
  return [
    ...(status.pending ? ["Runtime files: pending policy; classification is unverified"] : []),
    ...[...groups].map(([head, files]) => `${head}${readersSuffix([...files.values()])}`),
    ...status.notes,
    "Cached test results do not prove a runtime server is alive.",
  ];
}

function readersSuffix(files: readonly TestFileRef[]): string {
  const [only] = files;
  if (files.length === 1 && only !== undefined) return ` [${only.project}:${only.path}]`;
  const projects = [...new Set(files.map((file) => file.project))].filter((p) => p !== "").sort();
  return ` for ${files.length} test files${projects.length > 0 ? ` [${projects.join(", ")}]` : ""}`;
}
