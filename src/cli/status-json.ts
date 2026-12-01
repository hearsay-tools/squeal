import type { NotRunReason } from "../core/types/not-run.js";
import type { DaemonNote } from "../core/types/scheduler.js";
import type { OutstandingGroup } from "../core/types/standing.js";
import type { StatusResult, StatusSnapshot } from "../core/types/status.js";

/*
 * Row 026-74 (spec 026, research/not-run-reasons.md decision 6): the snapshot's
 * JSON form leaves every `notRun` member out so `status --json`,
 * `status --wait --json` and `status <path> --json` print byte for byte what
 * they printed before row 026-74. Row 026-82 leaves `laneDown` out of
 * `daemonNotes` for the same reason. Exposing those members in `--json` is
 * proposed row 026-75; deleting this leave-out is that row's whole edit.
 */

/** `result` in the JSON form `status --json` prints: every `notRun` and `laneDown` member omitted. */
export function statusSnapshotJson(result: StatusSnapshot): StatusSnapshot;
export function statusSnapshotJson(result: StatusResult): StatusResult;
export function statusSnapshotJson(result: StatusResult): StatusResult {
  if (!result.available) return result;
  const { listingFailedNotRun: _listingFailedNotRun, ...rest } = result;
  return {
    ...rest,
    daemonNotes: rest.daemonNotes.map(omitNoteValues),
    ...(rest.unknownTestFiles === undefined
      ? {}
      : {
          unknownTestFiles: {
            ...rest.unknownTestFiles,
            files: rest.unknownTestFiles.files.map(omitNotRun),
          },
        }),
    ...(rest.outstanding === undefined
      ? {}
      : { outstanding: rest.outstanding.map(omitGroupNotRun) }),
  };
}

function omitNoteValues(note: DaemonNote): DaemonNote {
  if (note.notRun === undefined && note.laneDown === undefined) return note;
  const { notRun: _notRun, laneDown: _laneDown, ...rest } = note;
  return rest;
}

function omitNotRun<T extends { readonly notRun?: NotRunReason | null }>(item: T): T {
  if (item.notRun === undefined) return item;
  const { notRun: _notRun, ...rest } = item;
  return rest as T;
}

function omitGroupNotRun(group: OutstandingGroup): OutstandingGroup {
  if (group.standing.kind !== "runner" || group.standing.notRun === undefined) return group;
  const { notRun: _notRun, ...standing } = group.standing;
  return { ...group, standing };
}
