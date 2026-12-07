import { checkIdentity } from "../core/state/derive.js";
import { formatStatus } from "../core/status/format-status.js";
import { DORMANT_UNLISTED } from "../core/status/remote-status.js";
import { importsDetail } from "../core/status/snapshot.js";
import type { EpochMs, RevisionNumber } from "../core/types/common.js";
import type { TestFileRef } from "../core/types/keys.js";
import type { NamedLint } from "../core/types/lint-delivery.js";
import type { FileVerdict, NoVerdictReason, SelectionWord } from "../core/types/verdict.js";
import { resultCode } from "../core/verdict/decide.js";
import type { CliIo } from "./main.js";
import { type AddedPath, type DiscoveryProgress, pendingPaths } from "./named-discovery.js";
import { fileEntry, type NamedFileEntry } from "./named-file-lines.js";
import { namedPathLines } from "./named-path-lines.js";
import type { NamedPath, NamedSelection } from "./named-selection.js";
import { namedPaths, WAIT_AGAIN_MS } from "./no-verdict-lines.js";
import type { NextCheck } from "./remote-outage-text.js";
import { statusCommand } from "./status-command.js";
import { statusSnapshotJson } from "./status-json.js";
import { markUnseen, type UnseenPayload, unseenPayload } from "./status-unseen.js";
import { type AskedPayload, askedLines, askedPayload } from "./status-wait-ask-lines.js";
import { CheckUsageError } from "./status-wait-focus.js";
import {
  type FocusedPayload,
  focusLines,
  focusPayload,
  refusedLine,
} from "./status-wait-focus-lines.js";
import {
  type NamedTextOptions,
  namedClassLines,
  namedLine,
  namedText,
  selectedLine,
} from "./status-wait-lines.js";
import {
  type NamedWait,
  type NamedWaitOptions,
  type NamedWaitOutcome,
  namedResult,
  waitForNamed,
} from "./status-wait-paths.js";
import { sessionOf } from "./store-writes.js";

import type { NamedWaitEnded } from "./wait/named-types.js";
import { notMovedUpLines, type PromotionPayload, promotionPayload } from "./wait/promotion.js";
/*
 * The named wait's command and how a named wait or snapshot prints (spec
 * 005 D2, row 011-28): its lines, or with `--json` its payload. Row 011-241
 * moved them from `status-wait-paths.ts`, which keeps the wait.
 */

/** Row 011-479 (additive): one counted failed global setup in `NamedWaitPayload.setups`. */
export interface SetupFailurePayload {
  readonly project: string;
  readonly path: string;
  readonly summary: string;
  readonly observedAt: number;
}

/**
 * The `selection` field both `status --json --wait <ms> <path>...` and
 * `status --json <path>...` add to the snapshot (row 011-63, gh-65), whose
 * outcome is `snapshot` for the latter; also the wait's `wait` field and the
 * snapshot's `named` field (row 011-28), kept.
 */
export interface NamedWaitPayload {
  readonly outcome: NamedWaitOutcome | "snapshot";
  readonly waitedMs: number;
  readonly code: 0 | 1 | 3;
  /** Row 011-206 (gh-88, gh-84): `code` as a word, from `namedResult`, as the text says it. */
  readonly result: SelectionWord;
  /** Row 011-206: with `none`, the one reason from the closed list (`NoVerdictReason`). */
  readonly reason?: NoVerdictReason;
  readonly testFiles: readonly NamedFileEntry[];
  readonly unmatched: readonly string[];
  /** Row 011-206 (gh-83): each named path with how it was read. */
  readonly paths: readonly NamedPath[];
  /**
   * Row 011-401 (gh-242, additive): `false` while the list may be incomplete, the runner
   * not having listed the revision or the daemon's pass not stored (`selectionPartial`).
   */
  readonly complete: boolean;
  /** The selected slow files it did not hold for, waiting for a pause or `run --slow` (task 004-78). */
  readonly leftForPause: readonly TestFileRef[];
  readonly verdict: FileVerdict;
  /** Row 011-479 (additive): failed global setups counted for this selection; absent when none. */
  readonly setups?: readonly SetupFailurePayload[];
  /** Row 011-146: with `--check`, the focused answers (011 C15, additive). */
  readonly focused?: FocusedPayload;
  /** Row 011-207: the runs the wait asked, its stored requests only (011 C15, additive); absent with none. */
  readonly asked?: readonly AskedPayload[];
  /**
   * Row 017-37 (gh-238, additive): the named paths' lint, apart from the
   * snapshot's repository-wide `lint.linting`; absent when lint is off or
   * includes no named path.
   */
  readonly lint?: NamedLint;
  /**
   * Row 026-59 (#330, additive): the list is unknown, not empty: the test
   * files are not listed while a remote is refused or lost under `whenLost:
   * "not-run"`. `testFiles` and `unmatched` then say nothing of which test
   * files read the paths; absent when no outage holds the listing.
   */
  readonly unknown?: SelectionUnknown;
  /** Row 011-445 (additive): the promotion the cap cut, and the pending files it did not move up. */
  readonly promotion?: PromotionPayload;
  /**
   * Row 011-444, review 0.1.678 B1 (additive): each named path edited on disk
   * since Squeal recorded it, with the selected test files that edit leaves
   * not current; absent with none.
   */
  readonly unseen?: readonly UnseenPayload[];
}

/**
 * Row 026-59: why a named selection is unknown (`NamedWaitPayload.unknown`).
 * Row 011-443 (gh-142): `pending-discovery`, the daemon has not listed the
 * revision, which may add a named path or the test files that read it; a
 * remote outage that holds the listing too gives its own reason instead.
 */
export interface SelectionUnknown {
  readonly reason:
    | "remote-refused"
    | "remote-unreachable"
    | "remote-not-connected"
    | "remote-dormant"
    | "pending-discovery";
  /** The remote, as its lane or summary names it; `null` for `remote-dormant` and `pending-discovery`. */
  readonly remote: string | null;
  /** The recorded reason, such as `degraded disk: 22 ms/sync, limit 10 ms`; `null`: none recorded. */
  readonly detail: string | null;
  /** When the remote went down, ISO; `null`: not recorded. */
  readonly since: string | null;
  /** A refused disk's next check (`RemoteOutage.nextCheck`); `null`: none recorded. */
  readonly nextCheck: NextCheck | null;
  /**
   * Row 011-443, `pending-discovery` only: the revision not listed yet;
   * `null` while the daemon has listed none of the worktree's test files,
   * or for a path new to a done listing, whose revision is not recorded yet.
   */
  readonly revision?: RevisionNumber | null;
  /** Row 011-443, `pending-discovery` only: the named paths it holds (`NamedPath.kind`). */
  readonly pending?: readonly string[];
  /**
   * Row 011-443, `pending-discovery` only: of `pending`, those a revision not
   * listed yet adds, `revision` or an earlier pending one (review 0.1.677 S1).
   */
  readonly adds?: readonly string[];
  /** Review 0.1.677 S1, `pending-discovery` only: `adds`, each with the revision that adds it. */
  readonly addedAt?: readonly AddedPath[];
  /** Row 011-443, `pending-discovery` only: the listing's progress so far; `null`: not read. */
  readonly progress?: DiscoveryProgress | null;
  /**
   * Row 011-443, `remote-dormant` only: the command that wakes the remote and
   * waits for the test files the paths select; a snapshot never wakes it.
   */
  readonly wake?: string;
}

/**
 * Row 026-59: the payload's `unknown` of an outage that holds the listing;
 * row 011-443: else of the paths pending discovery; else nothing.
 */
function unknownOf(selection: NamedSelection, command: string): { unknown?: SelectionUnknown } {
  const { unlisted } = selection;
  const outage = unlisted?.outage;
  if (outage === undefined) {
    return unlisted?.dormant === true ? dormantOf(selection, command) : discoveryOf(selection);
  }
  const reason = `remote-${outage.state.replace(" ", "-")}` as SelectionUnknown["reason"];
  return {
    unknown: {
      reason,
      remote: outage.remote,
      detail: outage.reason,
      since: outage.since,
      nextCheck: outage.nextCheck ?? null,
    },
  };
}

/** Row 011-443 (the human, 2026-11-30): a dormant remote's listing, which a wait wakes. */
function dormantOf(selection: NamedSelection, command: string): { unknown: SelectionUnknown } {
  return {
    unknown: {
      reason: "remote-dormant",
      remote: null,
      detail: selection.unlisted?.text ?? DORMANT_UNLISTED,
      since: null,
      nextCheck: null,
      pending: pendingPaths(selection),
      wake: `${command} status --wait ${WAIT_AGAIN_MS} ${namedPaths({ selection })}`,
    },
  };
}

/** Row 011-443: the `pending-discovery` unknown, when a named path is pending discovery. */
function discoveryOf(selection: NamedSelection): { unknown?: SelectionUnknown } {
  const { unlisted } = selection;
  const pending = pendingPaths(selection);
  if (unlisted === undefined || pending.length === 0) return {};
  return {
    unknown: {
      reason: "pending-discovery",
      remote: null,
      detail: null,
      since: null,
      nextCheck: null,
      revision: unlisted.paths === undefined ? unlisted.revision : null,
      pending,
      adds: unlisted.adds ?? [],
      addedAt: unlisted.addedAt ?? [],
      progress: unlisted.progress ?? null,
    },
  };
}

/** How a named wait or snapshot prints (`printNamed`). */
export interface NamedPrint extends NamedTextOptions {
  readonly json: boolean;
}

/** `{ asked }` when the wait stored a request, else nothing (review 0.1.322 B3). */
function withAsked(asked: readonly AskedPayload[] | undefined) {
  return asked === undefined ? {} : { asked };
}

/** Row 011-479: the counted failed global setups for `NamedWaitPayload.setups`; absent when none. */
function setupsPayload(wait: NamedWaitEnded): { readonly setups?: readonly SetupFailurePayload[] } {
  const { setups } = wait;
  if (setups === undefined || setups.length === 0) return {};
  const byId = new Map(wait.result.knownFailures.map((f) => [checkIdentity(f.check), f]));
  return {
    setups: setups.map((check) => {
      const found = byId.get(checkIdentity(check));
      return {
        project: check.project,
        path: check.testPath,
        summary: found?.summary ?? "",
        observedAt: found?.observedAt ?? wait.verdict.revision,
      };
    }),
  };
}

/**
 * `squeal status [--json] [--full] --wait <ms> <path>...` (spec 005 D2):
 * the wait, then `printNamed`.
 */
export async function namedWaitCommand(
  paths: readonly string[],
  how: NamedPrint,
  io: CliIo,
  options: NamedWaitOptions,
): Promise<number> {
  const checks = how.checks ?? [];
  // Row 011-207: its requests name the session, as `retry`'s do.
  const asker = options.asker ?? sessionOf(io);
  // Row 005-158 (review wave 42 B1): container consent reads the invocation's environment.
  const env = options.env ?? io.env ?? process.env;
  const imports = importsDetail(how.full === true, true);
  const wait = waitForNamed(io.cwd ?? process.cwd(), paths, {
    ...options,
    checks,
    asker,
    env,
    imports,
  });
  return printNamed(wait, how, io, options.now);
}

/**
 * Prints a named wait or snapshot (005 D2 as amended 2026-10-20, row
 * 011-28): the revision line, or with `--full` the worktree's status, then
 * the line naming the selected files and their failures in full, then last
 * the verdict on them (issue 26); with `--json` the naming and verdict lines
 * go to stderr and stdout is the snapshot plus a `selection` field
 * (`NamedWaitPayload`) in both forms (row 011-63, gh-65), and the same
 * payload under `wait`, or `named` for a snapshot, as before. Returns D1's
 * code for the selected files only: 0, 1 with known failures among them, 3
 * without a verdict, an unreadable store included; 2 for a `CheckUsageError`
 * (row 011-146, C15).
 */
export async function printNamed(
  read: Promise<NamedWait>,
  how: NamedPrint,
  io: CliIo,
  now: () => EpochMs,
): Promise<number> {
  let wait: NamedWait;
  try {
    wait = await read;
  } catch (error) {
    if (!(error instanceof CheckUsageError)) throw error;
    io.stderr(`squeal status: ${error.message}\n`);
    return 2;
  }
  if (wait.outcome === "unavailable") {
    const { result } = wait;
    io.stdout(
      how.json
        ? `${JSON.stringify(statusSnapshotJson(result), null, 2)}\n`
        : formatStatus(result, now()),
    );
    return 3;
  }
  const result = namedResult(wait);
  const code = resultCode(result);
  const command = statusCommand(io.env ?? process.env);
  if (!how.json) {
    io.stdout(namedText(wait, now(), command, how));
    return code;
  }
  const payload: NamedWaitPayload = {
    outcome: wait.snapshot === true ? "snapshot" : wait.outcome,
    waitedMs: Math.round(wait.waitedMs),
    code,
    result: result.result,
    ...(result.result === "none" ? { reason: result.reason } : {}),
    testFiles: markUnseen(
      wait.files.map((f) => fileEntry(f, command, wait.selection.base)),
      wait.unseen,
    ),
    unmatched: wait.selection.unmatched,
    paths: wait.selection.paths,
    complete: wait.selection.partial === undefined,
    leftForPause: wait.leftForPause ?? [],
    verdict: wait.verdict,
    ...setupsPayload(wait),
    ...(wait.focus === undefined ? {} : { focused: focusPayload(wait.focus) }),
    ...withAsked(askedPayload(wait.asked)),
    ...(wait.lint === undefined ? {} : { lint: wait.lint }),
    ...unknownOf(wait.selection, command),
    ...promotionPayload(wait),
    ...unseenPayload(wait.unseen),
  };
  const field = wait.snapshot === true ? "named" : "wait";
  const json = { ...statusSnapshotJson(wait.result), [field]: payload, selection: payload };
  io.stdout(`${JSON.stringify(json, null, 2)}\n`);
  const selected = selectedLine(wait);
  const refused = refusedLine(wait.focus);
  const lines = [
    ...(refused === null ? [] : [refused]),
    ...(selected === null ? [] : [selected]),
    ...namedPathLines(wait.selection, command),
    ...askedLines(wait.asked, command, wait.selection.base),
    ...focusLines(wait.focus, wait.selection.base),
    ...namedClassLines(wait, command),
    ...notMovedUpLines(wait),
  ];
  io.stderr(`${lines.map((line) => `${line}\n`).join("")}${namedLine(wait, command)}\n`);
  return code;
}
