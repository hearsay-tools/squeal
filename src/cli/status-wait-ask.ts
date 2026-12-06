import { testFileId } from "../core/keys/reverse-index.js";
import { outageOf } from "../core/not-run.js";
import { type AskedKey, readAskedKeys, storedAt } from "../core/retry/kept.js";
import { outageWorkInFlight, readOutageWork } from "../core/retry/outage-work.js";
import {
  pendingAt,
  type RetryOutcome,
  type RetryRecord,
  readRetries,
} from "../core/retry/records.js";
import { claimantOf } from "../core/status/open-runs.js";
import { readRemoteFacts } from "../core/status/remote-status.js";
import { checksByFile, type UnknownReasons, unknownReasons } from "../core/status/unknown-files.js";
import type { EpochMs, WorktreeId } from "../core/types/common.js";
import { daemonIncarnation } from "../core/types/daemon.js";
import type { CheckKey, TestFileRef } from "../core/types/keys.js";
import type { KnownState } from "../core/types/state.js";
import type { UnknownTestFile } from "../core/types/status.js";
import type { Store } from "../core/types/store.js";
import type { TestFileKeyRecord } from "../core/types/store-records.js";
import { classFrom } from "../core/verdict/decide.js";
import { waitAsked } from "./status-wait-ask-lines.js";

/*
 * Row 011-207 (gh-82, 011 C15 and 005 D2 as amended 2026-10-25): a named
 * wait asks one run of each test file named by its own path that is stale or
 * unknown at its key with nothing queued, no other worktree's claim of the
 * key and no request ever stored there, as `squeal retry` with no reason
 * does, and holds for it as pending. A source path's selection and every
 * file not named stay lookup-only (the human's hold of 2026-10-20).
 */

/** A file a named wait asks one run of, at the key and in the class it read. */
export interface AskFile {
  readonly testFile: TestFileRef;
  readonly key: CheckKey;
  readonly state: "stale" | "unknown";
}

/**
 * What one ask got: `queued`, this wait's request; `joined` or `asked`, a
 * request kept at the key since its read (`askNamedRun`); `changed`, the
 * file no longer qualifies (review 0.1.322 B1); `busy`, the store stayed
 * busy past the bound. Only `queued` and `joined` stored or hold a request.
 */
export interface AskedRun extends AskFile {
  readonly answer: "queued" | "joined" | "asked" | "changed" | "busy";
  /** The request it holds for, with `queued` or `joined`. */
  readonly record?: string;
}

/**
 * Row 026-58 (#333): a pending request a recorded remote outage holds: its
 * file is unknown at the key with the outage as its reason and no runner
 * has queued it. `tried`: the daemon asked the remote again for it since
 * this wait asked (`RetryRecord.outageTriedAt`), and it stayed held.
 */
export interface HeldRun {
  readonly reason: string;
  readonly tried: boolean;
  /**
   * Row 026-108 S3 (#343, #351): not `tried`, and nothing can give it a
   * verdict now: the daemon did not act on this wait's ask within
   * `OUTAGE_ACK_MS` (it neither queued the file, nor ended the request,
   * nor asked the remote), the remote's summary shows no connect in
   * flight, and (row 026-108 R2) the daemon records no retry or recovery
   * in flight (`OutageWork`); R3: a record the daemon serving the worktree
   * now did not write is none. It no longer holds the wait.
   */
  readonly idle?: boolean;
}

/**
 * Row 026-108 S3: how long a daemon may take to acknowledge this wait's ask
 * of an outage-held run before the wait stops holding for it. A daemon that
 * acts queues the file (then the wait holds it as pending, through an
 * acquire too), ends the request, or stamps `outageTriedAt`; row 026-108
 * R2: one that took the ask records its work in flight (`OutageWork`), and
 * the wait holds for it as long as that record says so, past this window.
 */
export const OUTAGE_ACK_MS = 5_000;

/** An asked run as the wait's last read found it (`NamedWait.asked`). */
export interface AskedEnd extends AskedRun {
  /** Its request had not ended. */
  readonly pending: boolean;
  /** Pending with the file not queued at the key yet: the daemon has not taken it. */
  readonly untaken: boolean;
  readonly outcome?: RetryOutcome;
  /** Pending and held by a recorded remote outage (never `untaken`): the file reads unknown. */
  readonly held?: HeldRun;
}

/**
 * Of `files`, the selected files named by their own paths, those to ask one
 * run of, from the read whose selection is decided.
 */
function askableFiles(
  store: Store,
  worktreeId: WorktreeId,
  files: readonly TestFileRef[],
  now: EpochMs,
): AskFile[] {
  if (files.length === 0) return [];
  // Task 011-42: a queued or unkeyed file needs no state read.
  const rows = store.testFileKeys
    .list(worktreeId, files)
    .filter((row) => row.key !== null && row.pending === null);
  if (rows.length === 0) return [];
  const checks = checksByFile(
    store.knownStates.list(
      worktreeId,
      rows.map((r) => r.testFile),
    ),
  );
  let records: readonly RetryRecord[] | undefined;
  let asked: readonly AskedKey[] | undefined;
  let reasons: UnknownReasons | undefined;
  return rows.flatMap((row): AskFile[] => {
    const ref = row.testFile;
    const own = checks.get(testFileId(ref)) ?? [];
    const state = askableState(store, worktreeId, row, own, now);
    if (state === null) return [];
    records ??= readRetries(store);
    asked ??= readAskedKeys(store);
    const key = row.key as CheckKey;
    if (!storedAt(records, asked, ref, key)) return [{ testFile: ref, key, state }];
    // Row 026-58 (#333): a stored request a remote outage holds is joined, so the wait
    // asks the remote once (`askNamedRunsTelling`); any other stored request is not.
    if (!records.some(pendingAt(ref, key))) return [];
    reasons ??= unknownReasons(store, worktreeId, [], undefined, now);
    return heldReason(reasons.of(row, own)) === null ? [] : [{ testFile: ref, key, state }];
  });
}

/** `unknown.reason` when `unknown.notRun` records a remote outage under `whenLost: "not-run"`, else `null`. */
function heldReason(unknown: UnknownTestFile): string | null {
  return unknown.reason !== null &&
    unknown.notRun !== undefined &&
    outageOf(unknown.notRun) !== null
    ? unknown.reason
    : null;
}

/**
 * `row`'s class when a wait may ask its run: keyed, nothing queued, stale or
 * unknown, and no other worktree's run of its key (C7), which stores the
 * result this wait needs; else `null`.
 */
export function askableState(
  store: Store,
  worktreeId: WorktreeId,
  row: TestFileKeyRecord,
  own: readonly KnownState[],
  now: EpochMs,
): AskFile["state"] | null {
  if (row.key === null || row.pending !== null) return null;
  const state = classFrom(row, own);
  if (state !== "stale" && state !== "unknown") return null;
  return claimantOf(store, worktreeId, row.testFile, row.key, now) === null ? state : null;
}

/**
 * The asked runs as a read finds them: a request still pending for a file
 * at the key it was asked at holds the wait, read `pending` once queued and
 * so held as any queued file, `untaken` before. A poll reads the requests
 * only for a file stale or unknown at that key; the last read (`all`)
 * reads them for each. A request the row keeps no more is pending, never
 * ended (review 0.1.322 B2): this release drops no pending request at a
 * held key, but an older writer drops the oldest whatever it is.
 */
function askedEnds(
  store: Store,
  worktreeId: WorktreeId,
  runs: readonly AskedRun[],
  all: boolean,
  asks: ReadonlyMap<string, number>,
  quiet: (askedAt: number | undefined) => boolean,
): readonly AskedEnd[] {
  const held = runs.filter((r) => r.record !== undefined);
  const none = { pending: false, untaken: false } as const;
  if (held.length === 0) return runs.map((r) => ({ ...r, ...none }));
  const refs = held.map((r) => r.testFile);
  const rows = new Map(
    store.testFileKeys.list(worktreeId, refs).map((row) => [testFileId(row.testFile), row]),
  );
  const checks = checksByFile(store.knownStates.list(worktreeId, refs));
  const noResult = new Set(
    held
      .filter((run) => {
        const row = rows.get(testFileId(run.testFile));
        const state = classFrom(row, checks.get(testFileId(run.testFile)) ?? []);
        return row?.key === run.key && (state === "stale" || state === "unknown");
      })
      .map((run) => run.record),
  );
  if (!all && noResult.size === 0) return runs.map((r) => ({ ...r, ...none }));
  const records = new Map(readRetries(store).map((r) => [r.id, r]));
  const reasons = unknownReasons(store, worktreeId, [], undefined, Date.now() as EpochMs);
  return runs.map((run): AskedEnd => {
    if (run.record === undefined) return { ...run, ...none };
    const record = records.get(run.record);
    const end = record?.end ?? null;
    if (end !== null) return { ...run, outcome: end.outcome, ...none };
    const untaken = noResult.has(run.record);
    const row = rows.get(testFileId(run.testFile));
    const own = checks.get(testFileId(run.testFile)) ?? [];
    const reason = untaken && row !== undefined ? heldReason(reasons.of(row, own)) : null;
    if (reason === null) return { ...run, pending: true, untaken };
    // Row 026-58: held by the outage, the file stays unknown; tried once the daemon asked since.
    const askedAt = asks.get(run.record);
    const tried = (record?.outageTriedAt ?? 0) >= (askedAt ?? Infinity);
    // Row 026-108 S3: nothing acted on it and nothing reaches the remote: it holds the wait no more.
    const idle = !tried && quiet(askedAt);
    return {
      ...run,
      pending: true,
      untaken: false,
      held: { reason, tried, ...(idle ? { idle: true } : {}) },
    };
  });
}

/**
 * Row 011-241: a named wait's asked runs, one owner per wait. It gives the
 * files to ask at the first decided read, the files whose request the
 * daemon has not taken, and the ends for the lines; `waitForNamed` calls it
 * at those places. The wait's one promotion holds an asked file once the
 * daemon queues it (row 011-283), so nothing is sent again.
 */
export class WaitAsks {
  /** The runs it asked, decided once: absent until the first decided read. */
  #runs: readonly AskedRun[] | undefined;
  /** Row 026-58: when this wait asked, wall-clock ms, by request id, as `outageTriedAt` is. */
  readonly #at = new Map<string, number>();

  /**
   * `asks` is false with `--check`: a focused wait asks nothing. `ackMs`:
   * `OUTAGE_ACK_MS`, shorter in tests (row 026-108 S3).
   */
  constructor(
    private readonly asks: boolean,
    private readonly ackMs: number = OUTAGE_ACK_MS,
  ) {}

  /**
   * At a decided read, the first only: the files to ask one run of, which
   * `asked` then gets the answers for. None decides that it asks nothing.
   */
  toAsk(store: Store, worktreeId: WorktreeId, own: readonly TestFileRef[], now: EpochMs) {
    if (this.#runs !== undefined) return [];
    const ask = this.asks ? askableFiles(store, worktreeId, own, now) : [];
    if (ask.length === 0) this.#runs = [];
    return ask;
  }

  /** What the asks `toAsk` gave got; `at`, wall-clock ms before they were asked. */
  asked(runs: readonly AskedRun[], at: number = Date.now()): void {
    this.#runs = runs;
    for (const run of runs) if (run.record !== undefined) this.#at.set(run.record, at);
  }

  /** The asked runs whose request the daemon has not taken at this read: each holds the wait. */
  untaken(store: Store, worktreeId: WorktreeId): readonly AskedEnd[] {
    return this.#ends(store, worktreeId, false).filter((e) => e.untaken);
  }

  /**
   * Row 026-58 (#333): the untaken ones, and those a remote outage holds
   * until the daemon has asked the remote once for this wait: each holds the
   * wait, but only the untaken read as pending (`answersOf`). Row 026-108
   * S3: an outage-held one nothing acts on (`HeldRun.idle`) holds it no more.
   */
  holding(store: Store, worktreeId: WorktreeId): readonly AskedEnd[] {
    return this.#ends(store, worktreeId, false).filter(
      (e) => e.untaken || (e.held !== undefined && !e.held.tried && e.held.idle !== true),
    );
  }

  /** The wait's `asked` field at its last read: the runs its lines name (`waitAsked`), absent with none. */
  ends(store: Store, worktreeId: WorktreeId): { readonly asked?: readonly AskedEnd[] } {
    const asked = waitAsked(this.#ends(store, worktreeId, true));
    return asked === undefined ? {} : { asked };
  }

  #ends(store: Store, worktreeId: WorktreeId, all: boolean): readonly AskedEnd[] {
    const now = Date.now();
    let reaching: boolean | undefined;
    // Row 026-108 S3: asked `ackMs` ago or more, with no connect of the remote in flight;
    // R2: and no retry or recovery the daemon took in flight; R3: the daemon serving now.
    const quiet = (askedAt: number | undefined) => {
      if (askedAt === undefined || now - askedAt < this.ackMs) return false;
      reaching ??=
        readRemoteFacts(store, worktreeId)?.state === "connecting" ||
        outageWorkInFlight(
          readOutageWork(store, worktreeId),
          daemonIncarnation(store.worktrees.get(worktreeId)?.daemon ?? null),
        );
      return !reaching;
    };
    return askedEnds(store, worktreeId, this.#runs ?? [], all, this.#at, quiet);
  }
}

/**
 * Row 011-207: a run it asked holds the wait as a pending file until the
 * daemon queues it, so a read that settles the classes with one untaken
 * keeps waiting.
 */
export function heldOutcome<T>(outcome: T | null, holding: readonly AskedEnd[]): T | null {
  return outcome === "settled" && holding.length > 0 ? null : outcome;
}
