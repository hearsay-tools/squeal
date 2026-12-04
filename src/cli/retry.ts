import { isAbsolute, resolve } from "node:path";
import { worktreeIdFor } from "../core/fs/git-layout.js";
import { toRelative } from "../core/fs/paths.js";
import { type HostLoad, hostLoad, loadAllows } from "../core/retry/load.js";
import {
  askNoResultRun,
  askRetry,
  cancelRetries,
  RETRY_REASONS,
  type RetryReason,
  type RetryRecord,
  readRetries,
  retriesAt,
} from "../core/retry/records.js";
import {
  IN_TURN_TEXT,
  loadRetryWhenText,
  outcomeText,
  retryStartText,
} from "../core/retry/text.js";
import { retryWaitOf } from "../core/retry/waits.js";
import { SUMMARY_MAX_CHARS } from "../core/state/fingerprint.js";
import { readRemoteFacts, unboundNotRun } from "../core/status/remote-status.js";
import { unknownReasons } from "../core/status/unknown-files.js";
import { cap } from "../core/text.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../core/types/common.js";
import type { KnownState } from "../core/types/state.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";
import { worktreeRoot } from "./daemon-access.js";
import type { CliIo } from "./main.js";
import { fileOutage, heldRunText } from "./remote-outage-text.js";
import { queueReads } from "./retry-queue.js";
import { notKeyed } from "./retry-unlisted.js";
import {
  BUSY_BOUND_MS,
  type Busy,
  isBusyAnswer,
  openCommandStore,
  sessionOf,
  tellDaemonRetries,
} from "./store-writes.js";

const USAGE =
  "usage: squeal retry <test file>... [--reason load|environment]\n       squeal retry --cancel <test file>...\n";

/**
 * What the command was asked: queue retries, with a reason or, for a file
 * with no result at its key, none (011 C5 as amended 2026-10-20, row
 * 011-27); or withdraw pending ones.
 */
type Parsed =
  | { readonly kind: "ask"; readonly reason: RetryReason | null; readonly paths: readonly string[] }
  | { readonly kind: "cancel"; readonly paths: readonly string[] };

/** One file's line, whether its request was taken, and, if not, whether no listed revision holds it yet (011-134). */
interface Answer {
  readonly ok: boolean;
  readonly text: string;
  readonly unlisted?: boolean;
}

const refuse = (text: string): Answer => ({ ok: false, text });

/** Hooks for a test: the host's load, and the busy store's bound. */
export interface RetryInternal {
  readonly hostLoad?: () => HostLoad;
  readonly busyBoundMs?: number;
}

/**
 * `squeal retry <file>... [--reason load|environment]` and `squeal retry
 * --cancel <file>...` (spec 001 D6 as amended, 001-368). Stores each request
 * in the shared store and tells the worktree's daemon, which claims and runs
 * it; with no daemon it waits there for the next daemon at the file's key.
 * Each file's line prints once it is answered. Exit code 0 when every file
 * was queued or withdrawn, 1 when any was refused or the store stayed busy
 * past the bound (row 011-212), else 3 when any is in a revision the daemon
 * has not listed yet (row 011-134, gh-76), 2 on a usage error.
 */
export async function retryCommand(
  args: readonly string[],
  io: CliIo,
  internal: RetryInternal = {},
): Promise<number> {
  const parsed = parse(args);
  if (typeof parsed === "string") {
    io.stderr(`squeal retry: ${parsed}\n${USAGE}`);
    return 2;
  }
  const root = worktreeRoot(undefined, io);
  if (root === null) return 1;
  const boundMs = internal.busyBoundMs ?? BUSY_BOUND_MS;
  // Spec 021 D15: its writes go to the serving daemon, or are written here within D1's bound.
  const opened = openCommandStore(root, { boundMs });
  if ("not" in opened) {
    io.stderr(`squeal retry: no Squeal store for ${root}; start a daemon with squeal start\n`);
    return 1;
  }
  const { store } = opened;
  const worktreeId = worktreeIdFor(root);
  const cwd = io.cwd ?? process.cwd();
  const env = io.env ?? process.env;
  const load = (internal.hostLoad ?? hostLoad)();
  const deadline = (Date.now() + boundMs) as EpochMs;
  const write = <T>(fn: () => T) => opened.write(fn, deadline);
  let refused = 0;
  let unlisted = 0;
  try {
    const keys = store.testFileKeys.list(worktreeId);
    for (const path of parsed.paths) {
      const rel = inWorktree(root, cwd, path);
      const row = rel === null ? undefined : keys.find((k) => k.testFile.path === rel);
      const shown = rel ?? path;
      const where = { root, worktreeId, shown, write };
      const answer: Answer =
        row === undefined || row.key === null
          ? {
              ok: false,
              ...notKeyed(store, { root, worktreeId, rel, shown, given: path, env }, keys),
            }
          : parsed.kind === "cancel"
            ? await cancelLine(store, row, where)
            : await askLine(store, row, where, parsed.reason, sessionOf(io), load);
      if (answer.unlisted === true) unlisted++;
      else if (!answer.ok) refused++;
      io.stdout(`${answer.text}\n`);
    }
  } finally {
    store.close();
  }
  if (refused + unlisted < parsed.paths.length) io.stdout(await tellDaemon(root));
  return refused > 0 ? 1 : unlisted > 0 ? 3 : 0;
}

function parse(args: readonly string[]): Parsed | string {
  let reason: string | null = null;
  let cancel = false;
  const paths: string[] = [];
  for (let i = 0; i < args.length; i++) {
    const arg = args[i] as string;
    if (arg === "--cancel") cancel = true;
    else if (arg === "--reason") {
      reason = args[++i] ?? "";
    } else if (arg.startsWith("--reason=")) reason = arg.slice("--reason=".length);
    else if (arg.startsWith("--")) return `unknown option "${arg}"`;
    else paths.push(arg);
  }
  if (paths.length === 0) return "names no test file";
  if (cancel) {
    return reason === null ? { kind: "cancel", paths } : "--cancel takes no --reason";
  }
  if (reason === null) return { kind: "ask", reason: null, paths };
  if (!RETRY_REASONS.includes(reason as RetryReason)) {
    return `--reason must be load or environment, not "${reason}"`;
  }
  return { kind: "ask", reason: reason as RetryReason, paths };
}

/** `path` from `cwd`, relative to `root` with `/`; `null` when outside it (a root-level `..foo` is inside). */
function inWorktree(root: AbsolutePath, cwd: string, path: string): string | null {
  return toRelative(root, (isAbsolute(path) ? path : resolve(cwd, path)) as AbsolutePath);
}

/**
 * The worktree a request is asked in, the file as the reply shows it, and
 * how its writes are made: through the serving daemon or here, within the
 * command's bound (`CommandStore.write`, spec 021 D1 and D15).
 */
interface Where {
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  readonly shown: string;
  readonly write: <T>(fn: () => T) => Promise<T | Busy>;
}

/** A file's line when the store stayed busy past the bound, as 011-01 words a busy read. */
function busyLine(not: string, shown: string, { busyMs }: Busy): Answer {
  return refuse(
    `${not}: ${shown}: store busy, waited ${busyMs} ms: another process holds the store's lock; ` +
      "run the command again for this file once it is released.",
  );
}

async function askLine(
  store: Store,
  row: TestFileKeyRecord,
  where: Where,
  reason: RetryReason | null,
  asker: string,
  load: HostLoad,
): Promise<Answer> {
  const { worktreeId, shown, write } = where;
  const key = row.key as string;
  // Spec 026 D21.4, D29.2 (row 026-70): a stack bound to no pool stores the request, not started.
  const unbound = unboundNotRun(readRemoteFacts(store, worktreeId));
  const states = store.knownStates.list(worktreeId);
  const own = states.filter(
    (s) =>
      s.check.kind !== "setup" &&
      s.check.project === row.testFile.project &&
      s.check.testPath === row.testFile.path,
  );
  // Only a current FAIL is a counted failure (011-15); a stale one has no result at these inputs.
  if (!own.some((s) => s.outcome === "fail" && s.validity === "current")) {
    return noResultLine({ store, row, own, states, where, reason, asker, unbound });
  }
  if (reason === null) {
    return refuse(
      `Not retried: ${shown} has a known failure at its inputs; a retry of it needs --reason load or --reason environment, the cause outside the code.`,
    );
  }
  const others = pendingOf(store, row).filter((r) => r.session !== asker);
  const answer = await write(() =>
    askRetry(store, {
      testFile: row.testFile,
      key,
      session: asker,
      reason,
      at: Date.now(),
      worktreeId,
    }),
  );
  if (isBusyAnswer(answer)) return busyLine("Not retried", shown, answer);
  if (answer.kind === "spent") return refuse(spentLine(shown, answer.record));
  // Row 011-272 (gh-114): queued, never "now"; past the load gate, where its run stands.
  const when = reason === "environment" ? IN_TURN_TEXT : loadRetryWhenText(load);
  const gated = reason === "load" && !loadAllows(load);
  const wait = gated ? null : retryWaitOf(row.testFile, queueReads(store, worktreeId, states));
  const start = wait === null ? "" : `; ${retryStartText(wait)}`;
  const joins = others.length > 0 ? " It joins a retry another session asked for." : "";
  if (unbound !== null) {
    return {
      ok: true,
      text:
        `Retry queued (reason: ${reason}): ${shown} is not started: ${unbound}.${joins} ` +
        "Its FAIL stays counted until a retry passes; squeal status lists the retry while it is pending.",
    };
  }
  return {
    ok: true,
    text:
      `Retry queued (reason: ${reason}): ${shown} ${when}${start}.${joins} ` +
      "Its FAIL stays counted until a retry passes; squeal status lists the retry while it is pending. " +
      retryWaitText(shown),
  };
}

/** What `noResultLine` reads: `askLine`'s file, its states and the stack's unbound state. */
interface NoResultAsk {
  readonly store: Store;
  readonly row: TestFileKeyRecord;
  readonly own: readonly KnownState[];
  readonly states: readonly KnownState[];
  readonly where: Where;
  readonly reason: RetryReason | null;
  readonly asker: string;
  readonly unbound: string | null;
}

/**
 * `askLine` for a file with no counted failure: its one run at these
 * inputs is stored. Spec 026 D21.4, D29.2 (row 026-70): a stack bound to
 * no pool says the run is not started and why (`unboundNotRun`).
 */
async function noResultLine(input: NoResultAsk): Promise<Answer> {
  const { store, row, own, states, where, reason, asker, unbound } = input;
  const { worktreeId, shown, write } = where;
  const key = row.key as string;
  // Its run starts at once whatever the reason; the record keeps one for older readers.
  const kept = reason ?? "environment";
  const ask = {
    testFile: row.testFile,
    key,
    session: asker,
    reason: kept,
    at: Date.now(),
    worktreeId,
  };
  const pending = row.pending !== null || own.some((s) => s.validity === "pending");
  if (pending)
    return {
      ok: true,
      text: `${shown} has a run queued or running at its inputs already, so nothing more is queued. ${waitText(shown)}`,
    };
  if (own.length > 0 && own.every((s) => s.validity === "current")) {
    return refuse(`Not retried: ${shown} has no known failure in this worktree.`);
  }
  const answer = await write(() => askNoResultRun(store, ask));
  if (isBusyAnswer(answer)) return busyLine("Not queued", shown, answer);
  // Row 026-58 (#333): a lost remote's outage holds the run, whose words name it, never "pending".
  const unknown = unknownOf(store, row, own, where, states);
  const held = fileOutage(store, worktreeId, unknown.notRun);
  if (answer.kind === "joined") {
    return {
      ok: true,
      text:
        unbound !== null
          ? `${shown} has a run asked at its inputs already, not started: ${unbound}.`
          : held === null
            ? `${shown} has a run asked at its inputs already, pending, so nothing more is queued. ${waitText(shown)}`
            : `${shown} has a run asked at its inputs already, not started: ${heldRunText(held)} ${waitText(shown)}`,
    };
  }
  const state = noResultText(own, unknown.reason);
  if (held !== null) {
    return {
      ok: true,
      text: `Run queued: ${shown} has no result at its inputs (${state}), not started: ${heldRunText(held)} ${waitText(shown)}`,
    };
  }
  if (unbound !== null) {
    return {
      ok: true,
      text:
        `Run queued: ${shown} has no result at its inputs, not started: ${unbound}; ` +
        "that is its one run at these inputs, and it spends no retry of this session.",
    };
  }
  const whatever = reason === null ? "" : ", whatever the reason";
  return {
    ok: true,
    text:
      `Run queued: ${shown} has no result at its inputs (${state}). It runs once in its turn at its normal priority${whatever}; ` +
      `that is its one run at these inputs, and it spends no retry of this session. ${waitText(shown)}`,
  };
}

/** The named wait that waits for `shown`'s run and moves it ahead in the queue (011 C15). */
function waitText(shown: string): string {
  return `squeal status --wait 60000 ${shown} waits for its result and moves it ahead in the queue.`;
}

/**
 * The named wait for a retried failure's result (row 011-343, gh-214): it
 * waits, and moves the retry no further than its normal priority (011 C5).
 */
function retryWaitText(shown: string): string {
  return `squeal status --wait 60000 ${shown} waits for its result; the wait leaves the retry at its normal priority.`;
}

/**
 * The state of a file with no result at its key (011 C5, gh-36): `stale`, its
 * last result at other inputs, or `unknown` with why (`why`), as status words it.
 */
function noResultText(own: readonly KnownState[], why: string | null): string {
  if (own.length > 0 && own.every((s) => s.validity !== "unknown")) {
    return "stale: its last result is at other inputs";
  }
  // Its first line: a stack the reason carries stays in status (011-02).
  const line = why?.split("\n")[0]?.trim() || "no reason was kept";
  return `unknown: ${cap(line, SUMMARY_MAX_CHARS)}`;
}

/** Why a file with no result at its key is `unknown`, as status words it, with its not-run reason. */
function unknownOf(
  store: Store,
  row: TestFileKeyRecord,
  own: readonly KnownState[],
  { root, worktreeId }: Where,
  states: readonly KnownState[],
) {
  return unknownReasons(store, worktreeId, states, root, Date.now()).of(row, own);
}

function spentLine(shown: string, record: RetryRecord): string {
  const how = record.end === null ? "it is still pending" : `${outcomeText(record.end.outcome)}`;
  return `Not retried: ${shown} was already retried in this session at its current inputs (${record.reason}; ${how}). The failure stands.`;
}

async function cancelLine(
  store: Store,
  row: TestFileKeyRecord,
  { worktreeId, shown, write }: Where,
): Promise<Answer> {
  const withdrawn = await write(() =>
    cancelRetries(store, row.testFile, row.key as string, worktreeId, Date.now()),
  );
  if (isBusyAnswer(withdrawn)) return busyLine("Not withdrawn", shown, withdrawn);
  if (withdrawn.length === 0) return refuse(`No pending retry of ${shown} at its current inputs.`);
  const count = withdrawn.length === 1 ? "1 request" : `${withdrawn.length} requests`;
  return { ok: true, text: `Retry withdrawn: ${shown} (${count}).` };
}

function pendingOf(store: Store, row: TestFileKeyRecord): RetryRecord[] {
  return retriesAt(readRetries(store), row.testFile, row.key as string).filter(
    (r) => r.end === null,
  );
}

/** Tells the worktree's daemon; a line when none listens. */
async function tellDaemon(root: AbsolutePath): Promise<string> {
  if (await tellDaemonRetries(root)) return "";
  return "No daemon took the request now; it waits in the store for the next daemon at this file's inputs (squeal start starts one).\n";
}
