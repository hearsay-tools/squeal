import { listPaths } from "../text.js";
import type { RelativePath } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { SchedulerContext } from "./context.js";
import { NOTHING_CHANGED } from "./context.js";
import type { FileState } from "./files.js";
import { type Ledger, MAX_DISCARDS } from "./ledger.js";
import { priorityOf } from "./queue.js";

/*
 * Row 026-110 (`026/research/browser-group-zero-results.md`, fix F1): a
 * completed file whose runtime-file identity moved during its run (a
 * runtime file the run's own environment start-up created, or one that
 * went; row 026-106 keys a missing one apart) stores nothing: the result
 * belongs to neither identity. Before, it then had no result, no queue
 * entry and no state, and a wait for it ended with no verdict.
 */

/** A completed file whose runtime identity moved, with the runtime files that appeared or went. */
export interface RuntimeMoved {
  readonly file: FileState;
  readonly paths: readonly RelativePath[];
}

/**
 * The runtime files that differ between two runtime identities
 * (`runtimeIdentity`, `keys/runtime-files.ts`): applied in one and not the
 * other, or missing in one and not the other, sorted. An identity that does
 * not parse names nothing.
 */
export function movedRuntimePaths(picked: string, ended: string): RelativePath[] {
  const before = partsOf(picked);
  const after = partsOf(ended);
  const moved = new Set<RelativePath>();
  for (const [a, b] of [
    [before.paths, after.paths],
    [before.missing, after.missing],
  ] as const) {
    for (const path of a) if (!b.includes(path)) moved.add(path);
    for (const path of b) if (!a.includes(path)) moved.add(path);
  }
  return [...moved].sort();
}

function partsOf(identity: string): { paths: string[]; missing: string[] } {
  if (identity === "") return { paths: [], missing: [] };
  try {
    const parsed: unknown = JSON.parse(identity);
    if (!Array.isArray(parsed)) return { paths: [], missing: [] };
    const [, paths, extra] = parsed as [unknown, unknown, unknown];
    const missing = (extra as { missing?: unknown } | undefined)?.missing;
    return { paths: strings(paths), missing: strings(missing) };
  } catch {
    return { paths: [], missing: [] };
  }
}

function strings(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((v): v is string => typeof v === "string") : [];
}

/**
 * Moves each file of `moved` to the key its runtime files give now
 * (`rejudgeTentative`: a verified reader whose missing runtime files
 * changed is assembled again), for `settle` to look up and queue. A file
 * an edit or a policy reload already re-keyed moves nothing more here.
 */
export function rekeyRuntimeMoved(
  context: SchedulerContext,
  moved: readonly RuntimeMoved[],
): TestFileRef[] {
  const paths = [...new Set(moved.flatMap((m) => m.paths))];
  if (paths.length === 0) return [];
  return context.keys.rejudgeTentative(paths).map((change) => change.testFile);
}

/**
 * After `settle` moved them, each file of `moved` runs again at its key,
 * unless a result there (another worktree's) made it current. Counted with
 * `Ledger.discard`'s, as `rerunGrown` and `rerunFirstSeen` count, since the
 * run itself, not an edit, moved the identity: at `MAX_DISCARDS` in a row
 * the file is `unknown`, naming the runtime files, so a runtime file that
 * flips every run cannot re-run forever.
 */
export function rerunRuntimeMoved(
  ledger: Ledger,
  moved: readonly RuntimeMoved[],
  runId: string | null,
): void {
  for (const { file, paths } of moved) {
    if (file.key === null || file.resultKey === file.key) continue;
    file.discards += 1;
    if (file.discards >= MAX_DISCARDS) {
      ledger.markUnknown(
        [{ file, key: file.key, samples: paths }],
        `${MAX_DISCARDS} runs in a row saw runtime files appear or go during the run (${listPaths(paths)})`,
        { ran: true, runId },
      );
    } else if (file.blocked === null && !ledger.queue.has(file.ref)) {
      ledger.enqueue(file, priorityOf(file, NOTHING_CHANGED));
    }
  }
}
