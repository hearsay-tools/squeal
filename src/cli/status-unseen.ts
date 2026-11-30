import { testFileId } from "../core/keys/reverse-index.js";
import { fromBase } from "../core/status/next-step-text.js";
import type { NamedFile } from "../core/status/standing.js";
import { listPaths, plural } from "../core/text.js";
import type { TestFileRef } from "../core/types/keys.js";
import type { NamedFileEntry } from "./named-file-lines.js";
import type { NamedSelection } from "./named-selection.js";
import type { UnseenEdit, UnseenWhy } from "./status-stale.js";

/*
 * Row 011-444 (#336): a named wait that answers before Squeal recorded an
 * edit to a named file never lists the file's stored result as current. The
 * file reads in a block of its own, "edited since revision N, not tested
 * yet", with why and the next step; in `--json` its state is `unseen-edit`.
 * Review 0.1.678 B1: a named source path's edit leaves its readers' stored
 * results not current too, in text and JSON; with no reader associated, every
 * selected file may read it, so none reads as current.
 */

/** How many readers a line names before "and N more". */
const READERS_SHOWN = 10;

const WHY: Readonly<Record<UnseenWhy, string>> = {
  starting: "Squeal is still starting",
  "not synced": "Squeal has not recorded the edit yet",
  "no daemon": "no daemon is running",
};

/** `edited since revision 7, not tested yet (Squeal is still starting)`. */
export function unseenReason(edit: UnseenEdit): string {
  return `edited since revision ${edit.since}, not tested yet (${WHY[edit.why]})`;
}

/**
 * Each edit with the selected files its stored results no longer cover:
 * a selected test file edited, itself; a source path, the files `select`
 * associates with it (the wait's own association: the daemon's readers, else
 * the stored closures); none associated, every selected file, `uncertain`.
 */
export function unseenReaders(
  edits: readonly UnseenEdit[],
  selected: readonly TestFileRef[],
  select: (path: UnseenEdit["path"]) => NamedSelection,
): UnseenEdit[] {
  return edits.map((edit) => {
    const own = selected.filter((f) => f.path === edit.path);
    if (own.length > 0) return { ...edit, readers: own };
    const ids = new Set(selected.map(testFileId));
    const readers = select(edit.path).files.filter((f) => ids.has(testFileId(f)));
    if (readers.length > 0) return { ...edit, readers };
    return { ...edit, readers: selected, uncertain: true };
  });
}

/** The edits that leave `file`'s stored result not current. */
function editsOf(file: TestFileRef, unseen: readonly UnseenEdit[]): UnseenEdit[] {
  const id = testFileId(file);
  return unseen.filter(
    (edit) =>
      edit.path === file.path || (edit.readers ?? []).some((reader) => testFileId(reader) === id),
  );
}

/** The block before the class lines: `Edited, not tested yet (1):`, a line per path, then its readers. */
export function unseenLines(unseen: readonly UnseenEdit[], base?: string): string[] {
  if (unseen.length === 0) return [];
  return [
    `Edited, not tested yet (${unseen.length}):`,
    ...unseen.flatMap((edit) => [
      `  ${fromBase(base, edit.path)}: ${unseenReason(edit)}; run the same command again`,
      ...readerLines(edit, base),
    ]),
  ];
}

/** `    read by 1 test file, whose result from before the edit is not current: src/b.test.ts`. */
function readerLines(edit: UnseenEdit, base?: string): string[] {
  const others = (edit.readers ?? []).filter((f) => f.path !== edit.path);
  if (others.length === 0) return [];
  const shown = others.slice(0, READERS_SHOWN).map((f) => fromBase(base, f.path));
  const more = others.length > READERS_SHOWN ? ` and ${others.length - READERS_SHOWN} more` : "";
  const n = others.length;
  const what =
    edit.uncertain === true
      ? `no recorded test file reads it, so ${n === 1 ? "the selected test file" : `the ${n} selected test files`} may: ${n === 1 ? "its result" : "their results"} from before the edit ${n === 1 ? "is" : "are"} not current`
      : `read by ${plural(n, "test file")}, whose ${n === 1 ? "result" : "results"} from before the edit ${n === 1 ? "is" : "are"} not current`;
  return [`    ${what}: ${shown.join(", ")}${more}`];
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

/** `files` but those an edit leaves not current, which `unseenLines` names instead of their stored class. */
export function withoutUnseen(
  files: readonly NamedFile[],
  unseen: readonly UnseenEdit[] | undefined,
): readonly NamedFile[] {
  if (unseen === undefined || unseen.length === 0) return files;
  return files.filter((f) => editsOf(f.testFile, unseen).length === 0);
}

/**
 * `--json`'s entries with each file an edit leaves not current as
 * `unseen-edit`: its stored verdict and next step dropped, its `reason`, the
 * revision `since`, and the named paths `edited` (additive): its own, or the
 * source paths it reads, so a reader is never read as an edit to its bytes.
 */
export function markUnseen(
  entries: readonly NamedFileEntry[],
  unseen: readonly UnseenEdit[] | undefined,
): NamedFileEntry[] {
  if (unseen === undefined || unseen.length === 0) return [...entries];
  return entries.map((entry) => {
    const edits = editsOf(entry, unseen);
    const first = edits.find((edit) => edit.path === entry.path) ?? edits[0];
    if (first === undefined) return entry;
    const { verdict: _verdict, next: _next, command: _command, ...rest } = entry;
    return {
      ...rest,
      state: "unseen-edit",
      reason: entryReason(entry, first),
      since: first.since,
      edited: edits.map((edit) => edit.path),
    };
  });
}

/** `edited since …` for the file itself; `reads src/s.ts, edited since …` for a reader. */
function entryReason(file: TestFileRef, edit: UnseenEdit): string {
  if (edit.path === file.path) return unseenReason(edit);
  return `${edit.uncertain === true ? "may read" : "reads"} ${edit.path}, ${unseenReason(edit)}`;
}

/** One edit as the selection payload's `unseen` names it (review 0.1.678 B1, additive). */
export interface UnseenPayload {
  readonly path: string;
  readonly since: number;
  readonly why: UnseenWhy;
  readonly reason: string;
  /** The selected test files its edit leaves not current; with `uncertain`, every selected file. */
  readonly readers: readonly string[];
  /** No recorded test file reads the path, so each selected file may. */
  readonly uncertain?: true;
}

/** The selection payload's `unseen`: each named path edited since Squeal recorded it; absent with none. */
export function unseenPayload(unseen: readonly UnseenEdit[] | undefined): {
  readonly unseen?: readonly UnseenPayload[];
} {
  if (unseen === undefined || unseen.length === 0) return {};
  return {
    unseen: unseen.map((edit) => ({
      path: edit.path,
      since: edit.since,
      why: edit.why,
      reason: unseenReason(edit),
      readers: (edit.readers ?? []).map((f) => f.path),
      ...(edit.uncertain === true ? { uncertain: true as const } : {}),
    })),
  };
}

/** The wait's additive `unseen` field: absent with none. */
export function unseenField(unseen: readonly UnseenEdit[]): {
  readonly unseen?: readonly UnseenEdit[];
} {
  return unseen.length === 0 ? {} : { unseen };
}
