import { fromBase } from "../core/status/next-step-text.js";
import type { NamedFile } from "../core/status/standing.js";
import { listPaths, plural } from "../core/text.js";
import type { NamedFileEntry } from "./named-file-lines.js";
import type { UnseenEdit, UnseenWhy } from "./status-stale.js";

/*
 * Row 011-444 (#336): a named wait that answers before Squeal recorded an
 * edit to a named file never lists the file's stored result as current. The
 * file reads in a block of its own, "edited since revision N, not tested
 * yet", with why and the next step; in `--json` its state is `unseen-edit`.
 */

const WHY: Readonly<Record<UnseenWhy, string>> = {
  starting: "Squeal is still starting",
  "not synced": "Squeal has not recorded the edit yet",
  "no daemon": "no daemon is running",
};

/** `edited since revision 7, not tested yet (Squeal is still starting)`. */
export function unseenReason(edit: UnseenEdit): string {
  return `edited since revision ${edit.since}, not tested yet (${WHY[edit.why]})`;
}

/** The block before the class lines: `Edited, not tested yet (1):`, then a line per path. */
export function unseenLines(unseen: readonly UnseenEdit[], base?: string): string[] {
  if (unseen.length === 0) return [];
  return [
    `Edited, not tested yet (${unseen.length}):`,
    ...unseen.map(
      (edit) => `  ${fromBase(base, edit.path)}: ${unseenReason(edit)}; run the same command again`,
    ),
  ];
}

/** The verdict line's reason at the deadline while a named path's edit is unseen. */
export function unseenVerdictText(unseen: readonly UnseenEdit[], base?: string): string {
  const first = unseen[0];
  if (first === undefined) return "";
  const paths = listPaths(unseen.map((edit) => fromBase(base, edit.path)));
  return (
    `${plural(unseen.length, "named file")} edited since revision ${first.since}, ` +
    `not tested yet (${WHY[first.why]}): ${paths}`
  );
}

/** `files` but the edited ones, which `unseenLines` names instead of their stored class. */
export function withoutUnseen(
  files: readonly NamedFile[],
  unseen: readonly UnseenEdit[] | undefined,
): readonly NamedFile[] {
  if (unseen === undefined || unseen.length === 0) return files;
  const edited = new Set<string>(unseen.map((edit) => edit.path));
  return files.filter((f) => !edited.has(f.testFile.path));
}

/**
 * `--json`'s entries with each edited file's state `unseen-edit`, its stored
 * verdict dropped, its `reason` and the revision it was edited `since`
 * (additive).
 */
export function markUnseen(
  entries: readonly NamedFileEntry[],
  unseen: readonly UnseenEdit[] | undefined,
): NamedFileEntry[] {
  if (unseen === undefined || unseen.length === 0) return [...entries];
  const byPath = new Map<string, UnseenEdit>(unseen.map((edit) => [edit.path, edit]));
  return entries.map((entry) => {
    const edit = byPath.get(entry.path);
    if (edit === undefined) return entry;
    const { verdict: _verdict, next: _next, command: _command, ...rest } = entry;
    return { ...rest, state: "unseen-edit", reason: unseenReason(edit), since: edit.since };
  });
}

/** The wait's additive `unseen` field: absent with none. */
export function unseenField(unseen: readonly UnseenEdit[]): {
  readonly unseen?: readonly UnseenEdit[];
} {
  return unseen.length === 0 ? {} : { unseen };
}
