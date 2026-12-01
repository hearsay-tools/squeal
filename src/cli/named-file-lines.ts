import { testFileId } from "../core/keys/reverse-index.js";
import { formatCheck } from "../core/state/check-name.js";
import { checkIdentity, testFileKeyOf } from "../core/state/derive.js";
import type { FileClass } from "../core/state/file-class.js";
import type { NextStep } from "../core/status/next-step.js";
import {
  fill,
  fromBase,
  reasonWords,
  stepCommand,
  stepText,
} from "../core/status/next-step-text.js";
import type { NamedFile } from "../core/status/standing.js";
import { groupId, widest } from "../core/status/standing-groups.js";
import { atText } from "../core/status/test-frame.js";
import { plural, testFileText } from "../core/text.js";
import type { CheckId } from "../core/types/check.js";
import type { TestFileRef } from "../core/types/keys.js";
import type {
  BatchPlace,
  FileEnd,
  FileOverrun,
  LastYield,
  PoolWait,
  Standing,
} from "../core/types/standing.js";
import type { StatusSnapshot } from "../core/types/status.js";
import type { NamedVerdict } from "../core/types/verdict.js";
import { discoveryHeld, discoveryText } from "./named-discovery.js";
import { fileEndId, withFileEnd } from "./named-file-end.js";
import { unlistedText } from "./named-listing.js";
import type { NamedSelection } from "./named-selection.js";
import { namedStep, retriedId } from "./named-step.js";

/*
 * Task 011-12 (011 C15, issues 17 and 23): the text a named wait gives each
 * selected file. A block per class groups them, each pending, stale or
 * unknown group with what holds it and, row 011-27 (C15 as amended
 * 2026-10-20), what advances it (`nextStep`); each current one with its
 * verdict. The verdict line counts the groups, each with its command. Row
 * 011-274 (gh-111): a running file that ended reads in a line of its own.
 */

/** How many files a group's line names before "and N more". */
export const CLASS_FILES_SHOWN = 10;

const CLASSES: readonly [FileClass, string][] = [
  ["pending", "Pending"],
  ["current", "Current"],
  ["stale", "Stale"],
  ["unknown", "Unknown"],
];

/**
 * `Pending (3):`, then a line per group: `  2 queued behind the vitest tier
 * of 4 test files running since 12:00:03: a, b; no command runs them sooner
 * (…)`. One block per class there is.
 */
export function classLines(files: readonly NamedFile[], command: string, base?: string): string[] {
  return CLASSES.flatMap(([state, label]) => {
    const of = files.filter((f) => f.state === state);
    if (of.length === 0) return [];
    return [
      `${label} (${of.length}):`,
      ...groupsOf(of).map((g) => `  ${groupLine(g, command, base)}`),
    ];
  });
}

/** Files that read alike: one standing, or one verdict for a current file. */
interface Group {
  readonly files: readonly TestFileRef[];
  /** `null` for current files and an unlisted one, which `words` names. */
  readonly next: NextStep | null;
  readonly words: string;
}

function groupsOf(files: readonly NamedFile[]): Group[] {
  const groups = new Map<
    string,
    { files: TestFileRef[]; standing?: Standing; end?: FileEnd; words: string }
  >();
  for (const f of files) {
    const standing = standingOf(f);
    const id =
      standing === undefined
        ? `verdict ${f.verdict}`
        : groupId(standing) + retriedId(standing) + fileEndId(f.end);
    const group = groups.get(id);
    if (group === undefined) {
      const words = f.verdict ?? "not listed in this worktree";
      groups.set(id, {
        files: [f.testFile],
        ...(standing === undefined ? {} : { standing }),
        ...(f.end === undefined ? {} : { end: f.end }),
        words,
      });
      continue;
    }
    group.files.push(f.testFile);
    if (standing !== undefined && group.standing !== undefined) {
      group.standing = widest(group.standing, standing);
    }
  }
  return [...groups.values()].map(({ files: refs, standing, end, words }) => ({
    files: refs,
    next: standing === undefined ? null : withFileEnd(namedStep(standing), end),
    words,
  }));
}

/** A file's standing; a pending one built before row 011-27 has only its reason. */
function standingOf(f: NamedFile): Standing | undefined {
  return f.state === "current" ? undefined : (f.standing ?? f.pending);
}

function groupLine({ files, next, words }: Group, command: string, base?: string): string {
  const paths = files.map((f) => fromBase(base, f.path));
  const shown = files.slice(0, CLASS_FILES_SHOWN).map(testFileText).join(", ");
  const more =
    files.length > CLASS_FILES_SHOWN ? ` and ${files.length - CLASS_FILES_SHOWN} more` : "";
  if (next === null) return `${files.length} ${words}: ${shown}${more}`;
  const step = stepText(next.step, paths, command);
  return `${files.length} ${reasonWords(next, paths, command)}: ${shown}${more}${step === "" ? "" : `; ${step}`}`;
}

/** How many reason groups the verdict line names before the rest's count (task 011-13). */
export const REASON_GROUPS_SHOWN = 5;

/**
 * The files without a verdict counted by reason, for the verdict line, as
 * `noVerdictText` counts them: the pending ones while any is, else every one
 * without a current result. `1 running since 12:00:03 in the vitest lane, 1
 * stale, nothing queued it: \`squeal retry src/a.test.ts\``: a group whose
 * next step is a command ends with it, so a `tail -1` keeps it (row 011-27).
 * A group gives one clock time, its earliest start or its latest bound, and
 * the line names `REASON_GROUPS_SHOWN` groups, then counts the files of the
 * rest, so it stays bounded however many files are selected and however many
 * worktrees hold them (review wave-1.11 S1). The class lines and
 * `wait.testFiles` still give every file's own reason.
 */
export function reasonGroups(files: readonly NamedFile[], command: string, base?: string): string {
  const pending = files.filter((f) => f.state === "pending");
  const counted = pending.length > 0 ? pending : files.filter((f) => f.state !== "current");
  const all = groupsOf(counted);
  const shown = all.slice(0, REASON_GROUPS_SHOWN).map((g) => groupShort(g, command, base));
  const rest = all.slice(REASON_GROUPS_SHOWN);
  if (rest.length === 0) return shown.join(", ");
  const more = rest.reduce((sum, { files: of }) => sum + of.length, 0);
  const others = rest.length === 1 ? "1 other reason" : `${rest.length} other reasons`;
  return [...shown, `and ${more} more for ${others}`].join(", ");
}

function groupShort({ files, next, words }: Group, command: string, base?: string): string {
  if (next === null) return `${files.length} ${words}`;
  const paths = files.map((f) => fromBase(base, f.path));
  const it = files.length === 1 ? "it" : "them";
  const cmd = stepCommand(next.step, paths, command);
  const short = fill(next.short, cmd, command, it);
  const named = cmd === null || next.short.includes("{command}");
  return `${files.length} ${short}${named ? "" : `: \`${cmd}\``}`;
}

/**
 * Row 011-243 (gh-99): what the current files of a read with no verdict
 * passed or failed, and at which revision: `9 test files passed at revision
 * 6`, `8 test files passed and 1 failed at revision 6`; `null` with none
 * current. `revision` is `null` when it is the read's own, which the clause
 * after it names.
 */
export function coverText(files: readonly NamedFile[], revision: number | null): string | null {
  const current = files.filter((f) => f.state === "current");
  const counted = filesCounted(
    (["pass", "fail", "skip"] as const).map((verdict) => [
      current.filter((f) => f.verdict === verdict).length,
      verdict === "pass" ? "passed" : verdict === "fail" ? "failed" : "skipped",
    ]),
  );
  if (counted === null) return null;
  return revision === null ? counted : `${counted} at revision ${revision}`;
}

/** `2 test files running and 677 queued`: the non-zero counts, the first naming its files; `null` with none. */
export function filesCounted(parts: readonly (readonly [number, string])[]): string | null {
  const named = parts
    .filter(([n]) => n > 0)
    .map(([n, word], i) => `${i === 0 ? plural(n, "test file") : n} ${word}`);
  const last = named.pop();
  if (last === undefined) return null;
  return named.length === 0 ? last : `${named.join(", ")} and ${last}`;
}

/**
 * Spec 005 D2's text for paths that select nothing; row 011-27 (gh-39): with
 * the directory each was resolved against and, when the same path from the
 * worktree root is a listed test file, that file, which it never selects.
 * Row 023-26 (Q7): while the listing is not done, only that, for every path.
 */
export function unmatchedText(selection: NamedSelection): string {
  const { unlisted } = selection;
  // Row 011-443 (gh-142): a revision not listed yet holds what each path selects.
  if (discoveryHeld(unlisted)) return discoveryText(unlisted, selection.unmatched);
  if (unlisted !== undefined && unlisted.paths === undefined) return unlistedText(unlisted);
  // Review wave-16 B2: a path new to the listing says only that, after the others' text.
  const fresh = new Set(unlisted?.paths ?? []);
  const listed = selection.unmatchedPaths
    .filter((p) => !fresh.has(p.resolved))
    .map((p) => {
      const base =
        p.base === undefined || (p.base === "" && p.given === p.resolved)
          ? ""
          : ` (${p.given}, resolved against ${p.base === "" ? "the worktree root" : p.base})`;
      const root =
        p.fromRoot === undefined
          ? ""
          : `; from the worktree root that path is the listed test file ${p.fromRoot}`;
      // Row 011-406 (gh-169): a folder with no listed test file, or a runner's filename prefix.
      if (p.folder === true) return `no listed test file is under the folder ${p.resolved}${base}`;
      return `no test file's closure holds ${p.resolved}${base}${root}${startsText(p.startsWith)}`;
    })
    .join("; ");
  const late = unlisted === undefined ? "" : unlistedText(unlisted);
  return [listed, late].filter((t) => t !== "").join("; ");
}

/** Row 011-406: `; it is not a file or folder; 2 listed test files start with it: a, b; name them`. */
function startsText(starts: readonly string[] | undefined): string {
  if (starts === undefined || starts.length === 0) return "";
  // The first five, then a count.
  const shown = starts.slice(0, 5).join(", ");
  const more = starts.length > 5 ? ` and ${starts.length - 5} more` : "";
  const count = plural(starts.length, "listed test file");
  return `; it is not a file or folder; ${count} start${starts.length === 1 ? "s" : ""} with it: ${shown}${more}; name them`;
}

/** One failure's lines, as `formatStatus` words it. */
function failureBlock(f: StatusSnapshot["knownFailures"][number]): string[] {
  return [
    `  FAIL  ${formatCheck(f.check)}`,
    ...(f.summary === "" ? [] : [`        ${f.summary}`]),
    `        ${[
      ...(f.location === null ? [] : [atText(f.location, undefined)]),
      `observed at revision ${f.observedAt}`,
      f.validity,
    ].join(", ")}`,
  ];
}

/** The selected files' known failures, each as status lists it (spec 005 D2: "in full"). */
export function namedFailures(
  files: readonly TestFileRef[],
  knownFailures: StatusSnapshot["knownFailures"],
): string[] {
  const ids = new Set(files.map(testFileId));
  return knownFailures.filter((f) => ids.has(testFileKeyOf(f.check))).flatMap(failureBlock);
}

/**
 * The counted failed global setups' blocks, in `setups`'s order, worded by
 * `failureBlock` as plain status words them (row 011-479). A setup absent from
 * `knownFailures` prints its `FAIL` line alone. One whose path is a selected
 * file's is left out: `namedFailures` prints it there already, counted or
 * not, as it did before this row (review lane-v-visible B1).
 */
export function namedSetupFailures(
  setups: readonly CheckId[] | undefined,
  knownFailures: StatusSnapshot["knownFailures"],
  files: readonly TestFileRef[],
): string[] {
  if (setups === undefined || setups.length === 0) return [];
  const selected = new Set(files.map(testFileId));
  const byId = new Map(knownFailures.map((f) => [checkIdentity(f.check), f]));
  return setups
    .filter((check) => !selected.has(testFileKeyOf(check)))
    .flatMap((check) => {
      const found = byId.get(checkIdentity(check));
      return found === undefined ? [`  FAIL  ${formatCheck(check)}`] : failureBlock(found);
    });
}

/**
 * One selected file in `NamedWaitPayload.testFiles` (011 C15, issue 23): its
 * class, its verdict when it is `current` or `stale` (the last stored), and
 * for one without a current result the reason the text gives and, row
 * 011-27, its own next step and command.
 */
export interface NamedFileEntry extends TestFileRef {
  /** Row 011-444 (#336): `unseen-edit`, edited on disk since Squeal recorded it (`markUnseen`). */
  readonly state: FileClass | "unseen-edit";
  /** Row 011-444, with `unseen-edit`: the revision that holds the old bytes. */
  readonly since?: number;
  /**
   * Review 0.1.678 B1, with `unseen-edit`: the named paths edited since, its
   * own path when the edit is to it, else the source paths it reads.
   */
  readonly edited?: readonly string[];
  readonly verdict?: NamedVerdict;
  readonly reason?: string;
  /** Row 011-27: what advances it, in words with its command; absent when nothing is needed. */
  readonly next?: string;
  /** Row 011-27: that command alone, with its path, when there is one. */
  readonly command?: string;
  /** Row 011-209 (F4): how many test files of its run ended, once the runner named one. */
  readonly ended?: number;
  /** Row 011-209 (F2, F3): its daemon's last yield in its lane, as its line names it. */
  readonly lastYield?: LastYield;
  /** Row 011-268: its named wait's batch, its place and its tier's estimated end, as its line names it. */
  readonly batch?: BatchPlace;
  /** Rows 011-309, 026-94: the pool refused its lane's tier or returning run, since when and what it read. */
  readonly pool?: PoolWait;
  /** Row 011-274 (gh-111): its runner reported it ended while its tier runs, as its line names it. */
  readonly fileEnd?: FileEnd;
  /** Row 011-399 (gh-233): its tier overruns and it may be hung, as its line names it. */
  readonly overrun?: FileOverrun;
}

export function fileEntry(f: NamedFile, command: string, base?: string): NamedFileEntry {
  const { project, path } = f.testFile;
  const named = fromBase(base, path);
  const standing = standingOf(f);
  const next = standing === undefined ? null : withFileEnd(namedStep(standing), f.end);
  const reason =
    f.unknown !== undefined
      ? `${f.unknown.ran ? "ran, nothing recorded" : "no result"}: ${f.unknown.reason ?? "no reason was kept"}`
      : next === null
        ? undefined
        : reasonWords(next, [named], command);
  const step = next === null ? "" : stepText(next.step, [named], command);
  const run = next === null ? null : stepCommand(next.step, [named], command);
  return {
    project,
    path,
    state: f.state,
    ...(f.verdict === undefined ? {} : { verdict: f.verdict }),
    ...(reason === undefined ? {} : { reason }),
    ...(step === "" ? {} : { next: step }),
    ...(run === null ? {} : { command: run }),
    ...yieldFields(standing),
    ...(f.end === undefined ? {} : { fileEnd: f.end }),
  };
}

/** The data behind a running or queued line's tier words (rows 011-209, 011-268, 026-94), for `--json`. */
function yieldFields(
  standing: Standing | undefined,
): Pick<NamedFileEntry, "ended" | "lastYield" | "batch" | "pool" | "overrun"> {
  if (standing?.kind !== "running" && standing?.kind !== "queued") return {};
  const ended = standing.kind === "running" ? standing.ended : undefined;
  const overrun = standing.kind === "running" ? standing.overrun : undefined;
  return {
    ...(ended === undefined ? {} : { ended }),
    ...(overrun === undefined ? {} : { overrun }),
    ...(standing.lastYield === undefined ? {} : { lastYield: standing.lastYield }),
    ...(standing.batch === undefined ? {} : { batch: standing.batch }),
    ...(standing.pool === undefined ? {} : { pool: standing.pool }),
  };
}
