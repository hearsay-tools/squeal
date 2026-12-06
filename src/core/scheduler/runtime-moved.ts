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
    // Row 026-111: a path whose `createdByRun` flipped during the run.
    [before.created, after.created],
  ] as const) {
    for (const path of a) if (!b.includes(path)) moved.add(path);
    for (const path of b) if (!a.includes(path)) moved.add(path);
  }
  return [...moved].sort();
}

/**
 * Row 026-111: the `createdByRun` paths applied at the pick (`picked`) that
 * the run's end (`ended`) found missing or not a regular file
 * (`RuntimeFiles.runPolicy`), sorted. The run's results stand for none of
 * the keys: nothing is stored, and the file is `unknown`, naming them.
 */
export function unmadeRuntimePaths(picked: string, ended: string): RelativePath[] {
  const { created } = partsOf(picked);
  return partsOf(ended).unmade.filter((path) => created.includes(path));
}

/** Row 026-111: why a run's results stand for no key once it left runtime files unmade. */
export const UNMADE =
  "runtime files declared createdByRun were missing or not regular files when the run ended";

/** Row 026-111: why a file whose run left `paths` unmade (`unmadeRuntimePaths`) is `unknown`. */
export function unmadeReason(paths: readonly RelativePath[]): string {
  return `${UNMADE} (${listPaths(paths)})`;
}

/**
 * Whether a run's runtime policy moved between its pick and its end (row
 * 026-110): they differ in anything but the `createdByRun` paths unmade at
 * either (row 026-111), which the run itself may make.
 */
export function runtimePolicyMoved(picked: string, ended: string): boolean {
  return picked !== ended && withoutUnmade(picked) !== withoutUnmade(ended);
}

interface Parts {
  paths: string[];
  missing: string[];
  created: string[];
  unmade: string[];
}

function partsOf(identity: string): Parts {
  const none = { paths: [], missing: [], created: [], unmade: [] };
  if (identity === "") return none;
  try {
    const parsed: unknown = JSON.parse(identity);
    if (!Array.isArray(parsed)) return none;
    const [, paths, extra] = parsed as [unknown, unknown, unknown];
    const { missing, createdByRun, unmade } = (extra ?? {}) as Record<string, unknown>;
    return {
      paths: strings(paths),
      missing: strings(missing),
      created: strings(createdByRun),
      unmade: strings(unmade),
    };
  } catch {
    return none;
  }
}

/** `identity` without its `unmade` paths; as it is when it names none or does not parse. */
function withoutUnmade(identity: string): string {
  if (!identity.includes('"unmade"')) return identity;
  try {
    const parsed: unknown = JSON.parse(identity);
    if (!Array.isArray(parsed)) return identity;
    const [tag, paths, extra] = parsed as [unknown, unknown, Record<string, unknown> | undefined];
    const { unmade: _, ...rest } = extra ?? {};
    return JSON.stringify([tag, paths, rest]);
  } catch {
    return identity;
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
