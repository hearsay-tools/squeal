import { testFileId } from "../../core/keys/reverse-index.js";
import { classOf } from "../../core/state/file-class.js";
import type { NamedFile } from "../../core/status/standing.js";
import { plural, testFileText } from "../../core/text.js";
import type { RelativePath, WorktreeId } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { Store } from "../../core/types/store.js";
import type { TestFileKeyRecord } from "../../core/types/store-records.js";
import type { Reading } from "../../core/types/verdict.js";
import type { StoredWalks } from "../stored-walks.js";

/*
 * Rows 011-445 and 011-446 (gh-338): what a named wait promoted, and why the
 * files it selected and did not promote were not moved up. `promotedWaitFiles`
 * (`named.ts`) decides; this file reads the direct importers it asks for and
 * words the files it left out at the wait's end.
 */

/** What a named wait promotes (`promotedWaitFiles`). */
export interface PromotedWaitFiles {
  readonly files: readonly TestFileRef[];
  /** The source paths select more than `SOURCE_PROMOTE_CAP`: the daemon ends catch-up's waits instead. */
  readonly wakeCatchUp: boolean;
  /** Row 011-445: how many test files the named paths select for promotion, own files included. */
  readonly selected: number;
  /** Row 011-445: the cap `selected` was held to, `SOURCE_PROMOTE_CAP`. */
  readonly limit: number;
  /** Row 011-446: past the cap, how many of `files` are direct importers of a named source path. */
  readonly direct: number;
}

/** Row 011-491: the `testFileId`s of `reading`'s files that hold a current result. */
export function currentIds(reading: Reading): Set<string> {
  const current = reading.files.filter((file) => classOf(file.row, file.checks) === "current");
  return new Set(current.map((file) => file.id));
}

/** Row 011-446: a source path's direct importers, the test files whose own imports name it. */
export type DirectImporters = (source: RelativePath) => readonly TestFileRef[];

/**
 * Row 011-446: the direct importers of a source path as the stored import
 * graph splits them (row 021-30; the edit cut's direct importers): the
 * listed test files whose own entry in their walk at this worktree's key
 * imports it. A file with no walk stored at its key is not among them.
 * The worktree's rows are read at the first ask, which comes only past
 * the cap.
 */
export function directImportersOf(
  store: Store,
  worktreeId: WorktreeId,
  walks: StoredWalks,
): DirectImporters {
  let rows: readonly TestFileKeyRecord[] | undefined;
  return (source) => {
    rows ??= store.testFileKeys.list(worktreeId);
    return walks.importers(store, rows, source).map((row) => row.testFile);
  };
}

/**
 * Row 011-446: up to `cap` of `selected`, the files that directly import
 * one of `sources`, taken one source at a time in turn so that each named
 * source path keeps some of its importers when they are many; each file
 * once, in its source's order.
 */
export function directPromotion(
  sources: readonly RelativePath[],
  selected: readonly TestFileRef[],
  importers: DirectImporters,
  cap: number,
): TestFileRef[] {
  const allowed = new Map(selected.map((file) => [testFileId(file), file]));
  const lists = sources.map((source) =>
    importers(source).flatMap((ref) => allowed.get(testFileId(ref)) ?? []),
  );
  const longest = Math.max(0, ...lists.map((list) => list.length));
  const taken = new Map<string, TestFileRef>();
  for (let i = 0; i < longest; i++) {
    for (const file of lists.flatMap((list) => list[i] ?? [])) {
      if (taken.size >= cap) return [...taken.values()];
      taken.set(testFileId(file), file);
    }
  }
  return [...taken.values()];
}

/** Row 011-445: the promotion a wait records for its end, only when the cap cut it. */
export function promotionField(sent: PromotedWaitFiles | undefined): {
  promotion?: PromotedWaitFiles;
} {
  return sent?.wakeCatchUp === true ? { promotion: sent } : {};
}

/** What `notMovedUp` reads of a wait's end. */
export interface PromotionEnd {
  readonly files: readonly NamedFile[];
  readonly promotion?: PromotedWaitFiles;
}

/**
 * Row 011-445: the selected files the capped promotion left out that are
 * still pending at the wait's end, in selection order; none when the wait
 * promoted every selected file.
 */
export function notMovedUp(wait: PromotionEnd): TestFileRef[] {
  const { promotion } = wait;
  if (promotion === undefined) return [];
  const moved = new Set(promotion.files.map(testFileId));
  return wait.files
    .filter((f) => f.state === "pending" && !moved.has(testFileId(f.testFile)))
    .map((f) => f.testFile);
}

/** How many files `notMovedUpLines` names before "and N more". */
const SHOWN = 10;

/**
 * Row 011-445 (gh-338): below the pending lines, why the selected files
 * still pending were not moved up: `Not moved up (476): the change selects
 * 512 test files, over the limit of 50; Squeal moved up the named test
 * files and 24 direct importers of the named source paths and runs these in
 * queue order: a.test.ts, ... and 466 more`.
 */
export function notMovedUpLines(wait: PromotionEnd): string[] {
  const left = notMovedUp(wait);
  const { promotion } = wait;
  if (promotion === undefined || left.length === 0) return [];
  const shown = left.slice(0, SHOWN).map(testFileText).join(", ");
  const more = left.length > SHOWN ? ` and ${left.length - SHOWN} more` : "";
  const direct =
    promotion.direct === 0
      ? ""
      : ` and ${plural(promotion.direct, "direct importer")} of the named source paths`;
  return [
    `Not moved up (${left.length}): the change selects ${plural(promotion.selected, "test file")}, ` +
      `over the limit of ${promotion.limit}; Squeal moved up the named test files${direct} ` +
      `and runs these in queue order: ${shown}${more}`,
  ];
}

/** Row 011-445: the `promotion` field of a named wait's JSON (additive); absent when the cap did not cut. */
export interface PromotionPayload {
  /** The test files the named paths select for promotion, own files included. */
  readonly selected: number;
  /** The promotion cap, `SOURCE_PROMOTE_CAP`. */
  readonly limit: number;
  readonly capped: true;
  /** How many files the wait moved up: its own files and, row 011-446, direct importers. */
  readonly movedUp: number;
  /** Of `movedUp`, the direct importers of the named source paths. */
  readonly directImporters: number;
  /** The selected files still pending that were not moved up, in selection order. */
  readonly notMovedUp: readonly TestFileRef[];
}

/** `{ promotion }` for a wait whose promotion the cap cut, else nothing. */
export function promotionPayload(wait: PromotionEnd): { promotion?: PromotionPayload } {
  const { promotion } = wait;
  if (promotion === undefined) return {};
  return {
    promotion: {
      selected: promotion.selected,
      limit: promotion.limit,
      capped: true,
      movedUp: promotion.files.length,
      directImporters: promotion.direct,
      notMovedUp: notMovedUp(wait),
    },
  };
}
