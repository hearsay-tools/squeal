import { isInstalledLockfile } from "../keys/environment.js";
import { testFileId } from "../keys/reverse-index.js";
import { readPresence } from "../presence/decide.js";
import { forgetRest } from "../presence/events.js";
import { readTold, type ToldLiveness } from "../presence/told.js";
import { headerView, newsChange, toldAtRegistration, withToldStart } from "../presence/views.js";
import { headerView, newsChange, toldOf, withToldStart } from "../presence/views.js";
import { readHeader } from "../state/header.js";
import { readHolds } from "../status/holds.js";
import { openRuns } from "../status/open-runs.js";
import type {
  AbsolutePath,
  EpochMs,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../types/common.js";
import type { Consumer } from "../types/delivery.js";
import type { FileChange } from "../types/revision.js";
import type { KnownState } from "../types/state.js";
import type { DaemonLiveness, StatusHeader } from "../types/status.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import type { TestFileKeyRecord } from "../types/store-records.js";
import { readRow, writeRow } from "./session-rows/io.js";
import { CLEAR, defineRow, type Next } from "./session-rows/row.js";
import { CLEAR, defineRow } from "./session-rows/row.js";
import { actsAtStop } from "./stop-news.js";

// Row 011-293: the heartbeat rule, the told start and the rest are daemon presence's (`presence/`).
export type { ToldLiveness } from "../presence/told.js";

/** What `readLiveHeader` reads beside the worktree and the time. */
export interface LiveHeaderRead {
  /**
   * The repository's common Git directory: it finds the lock, and so the start, of a worktree
   * with no row (row 005-108). A required key, so no reader leaves it out (row 005-115);
   * `undefined` only where the caller has none (a delivery made without one), which reads no
   * start for a worktree with no row.
   */
  readonly commonDir: AbsolutePath | undefined;
  /** The worktree's known states, when the caller read them in the same transaction. */
  readonly states?: readonly KnownState[];
  /** The revision last told; the header names the paths changed since (`changedSince`). */
  readonly since?: RevisionNumber | null;
  /** The worktree's test file keys, when the caller read them in the same transaction. */
  readonly keys?: readonly TestFileKeyRecord[];
}

/**
 * The shared header (D6) with the worktree's daemon presence as delivered
 * text reads it (`headerView`), the paths
 * changed since revision `since` (`changedSince`), which every delivered
 * message names (task 001-85; task 001-89, review wave 10 S4 (b)), those
 * of them git ignores (row 011-262), and the installed lockfile those
 * changes wrote, if any (task 001-94, S1). `commonDir` finds the lock of a
 * worktree with no row (row 005-108), for every reader (row 005-115).
 */
export function readLiveHeader(
  store: Store,
  worktreeId: WorktreeId,
  now: EpochMs,
  { commonDir, states, since = null, keys }: LiveHeaderRead,
): StatusHeader {
  const worktree = store.worktrees.get(worktreeId);
  const presence = readPresence(store, worktreeId, now, worktree, commonDir);
  // Row 011-26: the files the live daemon's open runs hold count running, as status counts them (C15).
  const runs = openRuns(store, worktree, presence.heartbeat);
  const open = new Set(runs.flatMap((run) => run.testFiles.map(testFileId)));
  const header = readHeader(store, worktreeId, states, keys, undefined, open);
  const changes = changedSince(store, worktreeId, header.revision, since);
  const installed = [...changes.values()].find(
    (c) => c.newHash !== null && isInstalledLockfile(c.path),
  );
  const ignored = [...changes.values()].filter((c) => c.ignored === true).map((c) => c.path);
  // Row 011-73 (C8 as amended 2026-10-21): the registration header carries the hold, as status does.
  const holds = readHolds(store, worktree, presence.heartbeat, now);
  return {
    ...header,
    ...(holds.length === 0 ? {} : { holds }),
    daemon: headerView(presence),
    changedPaths: [...changes.keys()],
    ...(ignored.length === 0 ? {} : { ignoredPaths: ignored }),
    ...(installed === undefined ? {} : { installedLockfile: installed.path }),
  };
}

/**
 * The paths revisions after `since` up to `revision` changed, oldest first,
 * each once with its newest change: what changed since a consumer's last
 * report, so a check that broke at one revision and is reported at a later
 * one names both edits. With nothing after `since`, or no `since`, the paths
 * `revision` changed. One query (review wave 10b, N3).
 */
export function changedSince(
  store: Store,
  worktreeId: WorktreeId,
  revision: RevisionNumber,
  since: RevisionNumber | null,
): ReadonlyMap<RelativePath, FileChange> {
  const after = since === null || since >= revision ? revision - 1 : Math.max(since, 0);
  const changes = new Map<RelativePath, FileChange>();
  for (const r of store.revisions.range(worktreeId, after, revision)) {
    for (const change of r.changes) changes.set(change.path, change);
  }
  return changes;
}

/*
 * What each consumer was last told about liveness, the liveness part of its
 * view (`slots.ts`): `ToldLiveness`, the presence state and notes it was told
 * (row 011-295), or `{ startingSince }` after a registration that said a
 * daemon is starting (task 001-156). A hook from before either reads the
 * object as `alive`, or as `{ short }` when it names a short handoff.
 */

/** `meta` key of a worktree's told liveness. */
export function livenessMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("livenessTold", worktreeId);
}

export const livenessToldRow = defineRow({
  name: "livenessTold",
  key: livenessMetaKey,
  parse: readTold,
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header, told }) => registrationLiveness(header, told),
  tell: {
    as: "gated",
    probe: (at, told) => {
      const presence = readPresence(
        at.store,
        at.consumer.worktreeId,
        at.at,
        undefined,
        at.commonDir,
      );
      const { change, forgetRest: overdue } = newsChange(presence, told());
      if (overdue) forgetRest(at.store, at.consumer.worktreeId);
      return change;
    },
    actsAtStop,
    next: (change) => toldOf(change),
    part: (change) => ({ liveness: change }),
  },
});

/**
 * What a registration records as told liveness for `header`: a daemon the hook
 * spawned and that has not heartbeat yet (`told`) while the header reads it as
 * starting, unless the registration already said the start was slow (row 005-108)
 * or stopped (row 005-111).
 */
function registrationLiveness(header: StatusHeader, told: ToldLiveness | null): Next<ToldLiveness> {
  const starting = header.daemon?.state === "down" && header.daemon.startingSince !== undefined;
  const daemon = header.daemon === undefined ? null : toldAtRegistration(header.daemon);
  const slow =
    header.daemon?.state === "down" &&
    (header.daemon.startSlow === true || header.daemon.startStopped === true);
  const next = starting && !slow ? told : daemon;
  return next === null ? CLEAR : next;
}

/**
 * Liveness last told to `consumer` (`readTold`). A consumer registered before
 * liveness was tracked was told nothing, which read as a validating daemon: `alive`.
 */
export function toldLiveness(store: Store, consumer: Consumer): ToldLiveness {
  return readRow(store, consumer, livenessToldRow);
}

/** Records what `consumer` was told; `null` forgets it. Call inside a transaction. */
export function tellLiveness(store: Store, consumer: Consumer, told: ToldLiveness | null): void {
  writeRow(store, consumer, livenessToldRow, told === null ? CLEAR : told);
}

/** `header` with a start its consumer was told of (`withToldStart`). */
export function withTold(header: StatusHeader, told: ToldLiveness, at: EpochMs): StatusHeader {
  return header.daemon === undefined
    ? header
    : { ...header, daemon: withToldStart(header.daemon, told, at) };
}

/**
 * The daemon's liveness when it differs from what `consumer` was told, else
 * `null`: daemon presence's news view (`newsChange`). A rest whose restart is
 * overdue is forgotten here, so this and every later boundary report the
 * daemon down as before. Row 005-91 (a): a short late heartbeat is no change
 * (`newsChange`, row 005-118). `commonDir`
 * finds the lock of a worktree with no row (row 005-108). Call inside a
 * transaction.
 */
export function livenessChange(
  store: Store,
  consumer: Consumer,
  at: EpochMs,
  commonDir?: AbsolutePath,
): DaemonLiveness | null {
  const presence = readPresence(store, consumer.worktreeId, at, undefined, commonDir);
  const { change, forgetRest: overdue } = newsChange(presence, toldLiveness(store, consumer));
  if (overdue) forgetRest(store, consumer.worktreeId);
  return change;
}

/*
 * The revision each consumer was last told about, in a delivered header or
 * its registration (task 001-89, review wave 10 S4 (b)): the next header
 * names the paths changed since.
 */

/** `meta` key of a worktree's told revisions. */
export function revisionMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("revisionTold", worktreeId);
}

export const revisionToldRow = defineRow({
  name: "revisionTold",
  key: revisionMetaKey,
  parse: (stored): RevisionNumber | null => (typeof stored === "number" ? stored : null),
  stored: (value) => value,
  clear: "write",
  end: { clears: true },
  registration: {
    at: "headed",
    next: ({ header }) => header.revision,
  tell: {
    as: "header",
    from: "live",
    changed: () => null,
    records: "spoken",
    next: (header) => header.revision,
  },
});

/** The revision last told to `consumer`; `null` when none was recorded (registered by 0.1.8 or older). */
export function toldRevision(store: Store, consumer: Consumer): RevisionNumber | null {
  return readRow(store, consumer, revisionToldRow);
}

/** Records the revision `consumer` was told about; `null` forgets it. Call inside a transaction. */
export function tellRevision(store: Store, consumer: Consumer, revision: RevisionNumber | null) {
  writeRow(store, consumer, revisionToldRow, revision === null ? CLEAR : revision);
}
