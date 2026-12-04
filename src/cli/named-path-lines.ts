import { DORMANT_UNLISTED } from "../core/status/remote-status.js";
import { plural } from "../core/text.js";
import type { SelectionResult } from "../core/types/verdict.js";
import { blockedContainerNote } from "./container-blocked.js";
import { unmatchedText } from "./named-file-lines.js";
import type { NamedSelection } from "./named-selection.js";
import { namedPaths, WAIT_AGAIN_MS } from "./no-verdict-lines.js";
import type { RemoteOutage } from "./remote-outage-text.js";

/**
 * Row 011-206 (gh-83, 011 C15): after `Selected:`, a line per named path
 * that is not a listed test file and selects the test files that read it,
 * so `Selected:` keeps naming test files only (the evals parser splits it).
 * A folder names how many listed test files under it it selects (row 011-406).
 * One Squeal does not run says so, and that their verdict is not its own. A
 * path that selects nothing is named on the verdict line (row 011-63).
 * Row 011-401: a partial list (`NamedSelection.partial`) is said first.
 */
export function namedPathLines(selection: NamedSelection, command = "squeal"): string[] {
  // Row 011-401 (gh-242): a list that may still grow gives its counts as lower bounds.
  const some = selection.partial === undefined ? "the" : "at least";
  const lines = selection.paths.flatMap((p) => {
    if (p.selects === 0 || p.kind === "test-file") return [];
    if (p.kind === "directory") {
      // Row 011-406 (gh-169): a folder selects the listed test files under it.
      return [
        `Directory: ${p.path}; it selects ${some} ${plural(p.selects, "listed test file")} under it`,
      ];
    }
    const readers = `it selects ${some} ${plural(p.selects, "test file")} that ${p.selects === 1 ? "reads" : "read"} it`;
    if (p.kind !== "not-run") return [`Not a listed test file: ${p.path}; ${readers}`];
    // Row 005-156: a container project's file says which project and why it is not listed.
    const why =
      p.container === undefined ? `is ${NOT_LISTED}` : blockedContainerNote(p.container, command);
    return [`Not run by Squeal: ${p.path} ${why}; ${readers}, whose verdict is not its own`];
  });
  return selection.partial === undefined ? lines : [partialLine(selection, command), ...lines];
}

/**
 * Row 011-401 (gh-242): `Selection: at least 1 test file; the list is partial while Squeal
 * catches up with revision 14`, or with the edits the daemon's pass has not stored;
 * `no test file yet` when it selects none so far.
 */
function partialLine(selection: NamedSelection, command: string): string {
  // Row 026-59 (#330): a listing a remote outage holds is unknown, never an empty list.
  const outage = selection.unlisted?.outage;
  if (outage !== undefined) return unknownLine(outage, selection.files.length);
  // Row 011-443: a dormant remote's listing is unknown too, until a wait wakes it.
  if (selection.unlisted?.dormant === true) return dormantLine(selection, command);
  const revision = selection.partial?.revision ?? null;
  const target = revision === null ? "your latest edits" : `revision ${revision}`;
  const n = selection.files.length;
  const count = n === 0 ? "no test file yet" : `at least ${plural(n, "test file")}`;
  return `Selection: ${count}; the list is partial while Squeal catches up with ${target}`;
}

/**
 * Row 026-59: `Selection: unknown, not empty: no test file is listed here
 * while remote X is refused (why); which test files read these paths is not
 * known yet`.
 */
function unknownLine(outage: RemoteOutage, found: number): string {
  const why = outage.reason === null ? "" : ` (${outage.reason})`;
  const some = found === 0 ? "" : `; at least ${plural(found, "test file")} so far`;
  return (
    `Selection: unknown, not empty: the test files here are not listed while remote ${outage.remote} is ${outage.state}${why}; ` +
    `which test files read these paths is not known yet${some}`
  );
}

/**
 * Row 011-443 (the human, 2026-11-30): `Selection: unknown, not empty: tests
 * not listed: remote dormant (…); \`squeal status --wait 60000 a.ts\` wakes
 * it and waits for the test files these paths select`. A snapshot never
 * wakes a dormant remote (spec 026 D14.5), so its empty list says nothing.
 */
function dormantLine(selection: NamedSelection, command: string): string {
  const why = selection.unlisted?.text ?? DORMANT_UNLISTED;
  const wake = `${command} status --wait ${WAIT_AGAIN_MS} ${namedPaths({ selection })}`;
  return `Selection: unknown, not empty: ${why}; \`${wake}\` wakes it and waits for the test files these paths select`;
}

const NOT_LISTED = "not a test file any runner here lists";

/**
 * The named paths that leave no clean verdict, as the verdict line names
 * them: row 011-206's test files Squeal does not run, then D2's paths that
 * select nothing (row 011-27); empty when there is none.
 */
export function pathsText(selection: NamedSelection, command = "squeal"): string {
  const notRunPaths = selection.paths.filter((p) => p.kind === "not-run");
  const notRun = notRunPaths.map((p) => p.path);
  const skip = new Set(notRun);
  const unmatched = selection.unmatched.filter((p) => !skip.has(p));
  const rest: NamedSelection = {
    ...selection,
    unmatched,
    unmatchedPaths: selection.unmatchedPaths.filter((p) => !skip.has(p.resolved)),
  };
  return [
    ...notRunPaths.map((p) =>
      // Row 005-156: a container project's file names its project, target and why.
      p.container === undefined
        ? `Squeal does not run ${p.path}, which is ${NOT_LISTED}`
        : `Squeal does not run ${p.path}: ${blockedContainerNote(p.container, command)}`,
    ),
    ...(unmatched.length === 0 ? [] : [unmatchedText(rest)]),
  ].join("; ");
}

/**
 * Whether only the named paths leave the selection without a verdict, every
 * selected file current and passing: the verdict line names them first.
 */
export function heldByPaths(
  result: SelectionResult,
): result is { readonly result: "none"; readonly reason: "unmatched" | "not-run" } {
  return result.result === "none" && (result.reason === "unmatched" || result.reason === "not-run");
}
