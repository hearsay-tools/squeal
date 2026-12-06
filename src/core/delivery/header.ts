import { groupTierLines } from "../state/group-text.js";
import { slowTierText } from "../state/slow-text.js";
import { delaysText, lateOf } from "../status/feed-late.js";
import { holdLine } from "../status/holds.js";
import { plural } from "../text.js";
import type { RevisionNumber } from "../types/common.js";
import type { Delta, OwnEdits } from "../types/delivery.js";
import type { DaemonLiveness, StatusHeader } from "../types/status.js";
import {
  daemonText,
  diedText,
  noneRunning,
  slowStartText,
  stoppedStartText,
} from "./header-daemon.js";
import { lateCarriesDelay } from "./late.js";

/*
 * The header a SQUEAL message and a Stop start with (spec 001 D6). Two forms, decided by the
 * human (task 001-407): the registration's at registration and at Stop; a change delivery sends
 * the news, only what needs attention, since the whole block on every tool call buried it (Cezar
 * session 74366d0f's feedback, item 6). Row 005-94 (the human, 2026-11-17, R1 and C2): neither
 * carries the worktree's counts, the inherited and imported counts, the test files without
 * checks, the checkpoint or the commit; `squeal status` prints them, with its own lines.
 */

/** `full`: the registration's form, at registration and Stop. `news`: every other delivery. */
export type HeaderForm = "full" | "news";

/** Row 005-94 (R1): the meaning of "current", said where a hook counts current test files. */
const CURRENT_DEFINED = "(run on the files as they are now)";

/**
 * Row 005-90 (amends 001 D7's "these counts are not complete"): before the daemon lists the
 * worktree's test files, no count is printed, since zeros read as all clear; this says why and
 * which wait gives results. `squeal status` prints it too.
 */
export function noResultsText(command: string): string {
  return (
    "Squeal is still starting in this worktree and has no results yet. " +
    `\`${command} status --wait 60000 <path>...\` waits for the files you change.`
  );
}

/** What the unlisted line says beside a start that is slow or stopped, or no daemon running. */
const NO_RESULTS_HERE = "Squeal has no results in this worktree yet";

/**
 * Row 005-90: the line of either form while the test files are not listed: the sentence, then
 * the daemon's. No counts, no delay sentence and no checkpoint sentence, which name counts. Row
 * 005-94 (texts.md 3): no sentence that results are as of a revision, since none exists; with
 * no daemon running, one sentence says both and what starts one. Row 005-108: with a start
 * past `DAEMON_START_SLOW_MS`, one sentence says since when, and never what starts one.
 */
function unlistedLine(header: StatusHeader, command: string): string | null {
  if (header.testFilesListed !== false) return null;
  const { daemon } = header;
  // Row 005-108: the start the registration said, said once more when slow, and since when.
  if (daemon?.state === "down" && daemon.startStopped === true) {
    return `${revisionPrefix(header)}${stoppedStartText(daemon)}, and ${NO_RESULTS_HERE}.${diedText(daemon)}`;
  }
  if (daemon?.state === "down" && daemon.startSlow === true) {
    return `${revisionPrefix(header)}${slowStartText(daemon)}, and ${NO_RESULTS_HERE}.${diedText(daemon)}`;
  }
  if (noneRunning(daemon)) {
    return (
      `${revisionPrefix(header)}${NO_RESULTS_HERE}, and no daemon is ` +
      `running; \`${command} start\` starts one.${diedText(daemon)}`
    );
  }
  // Spec 026 D14.6 (row 026-44): a dormant remote is why, not a start still going on.
  if (header.remoteState === "dormant") {
    return `${revisionPrefix(header)}${dormantText(command)}${daemonText(header, command, true)}`;
  }
  return `${revisionPrefix(header)}${noResultsText(command)}${daemonText(header, command, true)}`;
}

/**
 * Spec 026 D14.6: the unlisted line of a dormant worktree, in place of "still starting". It
 * never borrows another worktree's list; a code edit or a run wakes the remote.
 */
export function dormantText(command: string): string {
  return (
    "Tests not listed: remote dormant (starts on first code edit or squeal run). " +
    `\`${command} status --wait 60000 <path>...\` on a code path wakes it and waits for its files.`
  );
}

/**
 * Spec 026 D29.3 (row 026-70): the dormant clause of a listed worktree, beside its counts: the
 * files a dormant listing left unknown are not run until something starts the remote, and what
 * does; D21.4: a stack waiting for a lease says so. Empty when listed and not dormant, and
 * before the listing, whose line says it (`unlistedLine`).
 */
function dormantListedText(header: StatusHeader, command: string): string {
  if (header.testFilesListed === false || header.remoteState !== "dormant") return "";
  return header.remoteLeaseWait === undefined
    ? ` The remote is dormant: \`${command} run\` or a code edit starts it.`
    : ` The remote is dormant, waiting for a lease (${header.remoteLeaseWait}); runs start once one is free.`;
}

/**
 * `Revision 12 (changed src/a.ts): `, which both forms start with. Row 005-94: no `· sha + N,
 * dirty` in a hook; `squeal status` names the commit.
 */
function revisionPrefix(header: StatusHeader): string {
  return `Revision ${header.revision}${changedText(header)}: `;
}

/** Paths a header names before the rest is counted (task 001-85). */
const CHANGED_PATHS_SHOWN = 3;

/**
 * `(changed a, b, c and N more)` after the revision number; nothing without
 * a change set. Row 011-262 (gh-105): a path git ignores reads
 * `git-ignored a`, since no `git status` shows the change that moved checks.
 */
function changedText(header: StatusHeader): string {
  const paths = header.changedPaths;
  if (paths === undefined || paths.length === 0) return "";
  const ignored = new Set(header.ignoredPaths);
  const shown = paths
    .slice(0, CHANGED_PATHS_SHOWN)
    .map((path) => (ignored.has(path) ? `git-ignored ${path}` : path))
    .join(", ");
  const more = paths.length - CHANGED_PATHS_SHOWN;
  return ` (changed ${shown}${more > 0 ? ` and ${more} more` : ""})`;
}

/**
 * What the counts leave out, in one sentence (row 011-311): the revision's test files not listed
 * yet, the edits a late change feed has not read, or both. A stopping daemon's own sentence says
 * what it does instead (`livenessSentence`). The worktree's listing not done is `unlistedLine`.
 */
function incompleteText(header: StatusHeader, command: string): string {
  const late = header.daemon?.stopping === undefined ? lateOf(header.daemon) : undefined;
  const delays = delaysText(header, late, command);
  return delays === null ? "" : ` ${delays}`;
}

/**
 * Row 005-94 (R1, C2): the registration's and Stop's line after the title, only when it has
 * something to say: the changed paths, a delay, the daemon, an install or a hold. Without one
 * the title names the revision, so `null`. `squeal status` keeps the counts this form leaves out.
 */
function fullLine(header: StatusHeader, command: string): string | null {
  const unlisted = unlistedLine(header, command);
  if (unlisted !== null) return `${unlisted}${holdsText(header, command)}`;
  const rest = `${dormantListedText(header, command)}${incompleteText(header, command)}${daemonText(header, command)}${holdsText(header, command)}`;
  const revision = revisionPrefix(header).slice(0, -2);
  if (rest !== "") return `${revision}:${rest}`;
  return changedText(header) === "" ? null : `${revision}.`;
}

/**
 * Row 005-94 (R1): how many test files are current, the word defined in place, and where the
 * rest is counted: `468 of 584 test files are current (run on the files as they are now), and
 * \`squeal status\` counts the rest.`; `all` only while a live daemon has read every edit and
 * listed the revision. `null` while the header counts no test files, or before the listing.
 */
export function currentFilesText(header: StatusHeader, command: string): string | null {
  const files = header.testFileCounts;
  if (files === undefined || header.testFilesListed === false) return null;
  const total = files.current + files.pending + files.stale + files.unknown;
  if (total === 0) return "the daemon listed no test files.";
  // `1 of 2 test files is`, `0 of 1 test file is`, `0 of 5 test files are`.
  const are = (...ns: number[]) => (ns.includes(1) ? "is" : "are");
  if (files.current < total) {
    return (
      `${files.current} of ${plural(total, "test file")} ${are(files.current, total)} current ` +
      `${CURRENT_DEFINED}, and \`${command} status\` counts the rest.`
    );
  }
  const live = header.daemon?.state === "alive" && header.daemon.late === undefined;
  const all = live && header.runnerPartPending !== true && header.awaitingInstall !== true;
  return `${all ? "all " : ""}${plural(total, "test file")} ${are(total)} current ${CURRENT_DEFINED}.`;
}

/**
 * Row 011-73 (C8 as amended 2026-10-21): the full form carries the status
 * line of each hold; a change delivery says a hold's start and end in its
 * title instead (`formatDelta`).
 */
function holdsText(header: StatusHeader, command: string): string {
  return (header.holds ?? []).map((hold) => ` ${holdLine(hold, command)}`).join("");
}

/**
 * Task 001-407: the news form drops the current count, the inherited
 * sentence and the checkpoint sentence. Row 005-93 (c): it counts the test
 * files the consumer's own edits affect in place of the worktree's queue
 * (`Revision 12 (changed src/a.ts): 3 of the 9 test files your edits affect
 * have not run.`); a consumer with no edit since its count began gets no
 * count, so the line ends after the changed paths. The sentences on a late
 * change feed and an unlisted revision stay after it, except while the late line carries
 * them (rows 005-97 and 005-114, `lateCarriesDelay`). `squeal status` keeps
 * the worktree's counts. Row 011-262 (gh-105): it names the changed paths as
 * the full form does, so an agent sees why checks re-ran. Row 005-141: the own count is left to
 * the edit line below when that line carries it (`editLineCounts`).
 */
function newsLine(
  header: StatusHeader,
  command: string,
  told: Pick<Delta, "countsOwed" | "ownEdits" | "editsLate" | "caughtUp" | "sawEdit">,
): string | null {
  const unlisted = unlistedLine(header, command);
  if (unlisted !== null) return unlisted;
  const revision = revisionPrefix(header);
  const own = told.ownEdits;
  // Rows 005-97 and 005-114: the delay sentence, and its path wait, once per message.
  const delays = lateCarriesDelay(header, own?.owed ?? 0, told.editsLate)
    ? ""
    : incompleteText(header, command);
  const rest = `${dormantListedText(header, command)}${delays}${daemonText(header, command)}`;
  // Row 011-205: the first delivery after the listing to a consumer registered before it. Row
  // 005-94: how far the results reach, as the registration's `Known failures` line says it.
  if (!showsOwnCount(header, "news", told)) {
    const files = currentFilesText(header, command);
    const line = files === null ? `${revision.slice(0, -2)}.` : `${revision}${files}`;
    return `${line}${rest}`;
  }
  if (own === undefined) return `${revision.slice(0, -2)}.${rest}`;
  if (!editLineCounts(own, told)) return `${revision}${ownCountText(own)}${rest}`;
  // Row 005-141: no own count here; as `fullLine`, no bare `Revision N.` under a title naming it.
  if (rest !== "") return `${revision.slice(0, -2)}:${rest}`;
  return changedText(header) === "" ? null : `${revision.slice(0, -2)}.`;
}

/**
 * Row 005-141 (wave 37, the human 2026-12-01): whether the edit line below the news header
 * carries the own count exactly, so the header leaves it out and the message says it once. The
 * caught-up line counts the files and the unknown ones; the owed late line the owed and the
 * files, but not the unknown ones; the first edit's line the files, when none has run.
 */
function editLineCounts(
  own: OwnEdits,
  told: Pick<Delta, "editsLate" | "caughtUp" | "sawEdit">,
): boolean {
  const unknown = own.unknown ?? 0;
  if (told.caughtUp !== undefined) return true;
  if (told.editsLate?.kind === "owed") return unknown === 0;
  return told.sawEdit !== undefined && own.owed === own.files && unknown === 0;
}

/**
 * Whether a header of `form` shows the own count, in `newsLine`'s order: not the full form, not
 * the unlisted form, not the owed full counts. Review 0.1.534 B1: only such a header
 * acknowledges the own count.
 */
export function showsOwnCount(
  header: StatusHeader,
  form: HeaderForm,
  told: Pick<Delta, "countsOwed">,
): boolean {
  return form === "news" && header.testFilesListed !== false && told.countsOwed === undefined;
}

/**
 * `the 9 test files your edits affect`, `the 1 test file your edits affect`. Row 005-162: a count
 * spanning edits before the latest revision says from when: `your edits since this session began
 * affect` from revision 0, `your edits since revision 42 affect` after it.
 */
function affected(files: number, since?: RevisionNumber): string {
  return `the ${plural(files, "test file")} your edits${spanText(since)} affect`;
}

/** Row 005-162: ` since this session began`, ` since revision 42`, or nothing with no span. */
function spanText(since: RevisionNumber | undefined): string {
  if (since === undefined) return "";
  return since === 0 ? " since this session began" : ` since revision ${since}`;
}

/**
 * `3 of the 9 test files your edits affect have not run`; `the 1 test file your edits affect
 * has not run` when every one is owed. The own count's and the late line's words (row 005-97);
 * `since` names the count's span (row 005-162).
 */
export function notRunText(owed: number, files: number, since?: RevisionNumber): string {
  const verb = owed === 1 ? "has" : "have";
  return owed === files
    ? `${affected(files, since)} ${verb} not run`
    : `${owed} of ${affected(files, since)} ${verb} not run`;
}

/**
 * Row 005-93 (c): the news header's own count, after the revision and its changed paths:
 * `3 of the 9 test files your edits affect have not run.`, or once none is owed,
 * `the 9 test files your edits affect have all run.`; with files that ran with no result,
 * `…; 1 with no result (unknown).` "The test files your edits affect", never "re-keyed".
 */
export function ownCountText({ files, owed, unknown = 0, since }: OwnEdits): string {
  const count =
    owed > 0
      ? notRunText(owed, files, since)
      : `${affected(files, since)} ${files === 1 ? "has run" : "have all run"}`;
  // Review 0.1.530 B4: a file that ran with no result is said, so "run" never reads as passed.
  return unknown === 0 ? `${count}.` : `${count}; ${unknown} with no result (unknown).`;
}

/** The two parts of a header: its line after the title, and the tier lines after it. */
export interface HeaderParts {
  /** `null` when the registration's form has nothing to say there (`fullLine`). */
  readonly line: string | null;
  readonly tiers: readonly string[];
}

/** The header's lines, the line after the title first (`headerParts`). */
export function headerLines(...args: Parameters<typeof headerParts>): string[] {
  const { line, tiers } = headerParts(...args);
  return line === null ? [...tiers] : [line, ...tiers];
}

/**
 * Spec 004 D8: the slow-tier line, while the repository declares slow files. Row 005-94 (C5):
 * none in a hook while the listing counts no slow file; `squeal status` says so.
 */
function slowLine(header: StatusHeader, command: string): string | null {
  return header.slowTier?.testFiles === 0 ? null : slowTierText(header, command);
}

/**
 * The header line, then the slow-tier line when the repository declares slow
 * files (spec 004 D8). The news form carries the slow-tier line only when
 * `told.slowTierChanged`: the slow tier's state differs from what the
 * consumer was last shown (task 001-407); and the full counts once, when
 * `told.countsOwed` (row 011-205), and else the own count of `told.ownEdits` (row 005-93). Row 019-16 (spec 019 D5, D6), with a
 * `checks` key only: a line per configured group not all current, which
 * the news form carries when `told.groupTiersChanged`; then the newest
 * commit report's line, when `told.commitChanged` (status prints it always).
 */
export function headerParts(
  header: StatusHeader,
  command: string,
  form: HeaderForm = "full",
  told: Pick<
    Delta,
    | "slowTierChanged"
    | "countsOwed"
    | "groupTiersChanged"
    | "commitChanged"
    | "ownEdits"
    | "editsLate"
    | "caughtUp"
    | "sawEdit"
  > = {},
): HeaderParts {
  const line = form === "full" ? fullLine(header, command) : newsLine(header, command, told);
  const slow = form === "full" || told.slowTierChanged ? slowLine(header, command) : null;
  const groups =
    form === "full"
      ? groupTierLines(header, command)
      : told.groupTiersChanged === undefined
        ? []
        : groupTierLines(header, command, told.groupTiersChanged);
  const commit = told.commitChanged === true ? header.commitLine?.text : undefined;
  return {
    line,
    tiers: [...(slow === null ? [] : [slow]), ...groups, ...(commit === undefined ? [] : [commit])],
  };
}

/**
 * Row 005-116 (review 0.1.554 B2): whether a header of `daemon` names a death and what starts a
 * daemon: a death with no daemon or successor running. A message whose header does leaves both
 * out of its Not validated line.
 */
export function headerRestarts(daemon: DaemonLiveness | undefined): boolean {
  return noneRunning(daemon) && daemon.died !== undefined;
}
