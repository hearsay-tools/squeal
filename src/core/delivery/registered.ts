import { scannedBy } from "../daemon/bootstrapped.js";
import { isRecord } from "../fs/json.js";
import { recordRegisteredKeys } from "../state/before-edits.js";
import { readGitHead } from "../status/git-head.js";
import type {
  AbsolutePath,
  EpochMs,
  RelativePath,
  RevisionNumber,
  WorktreeId,
} from "../types/common.js";
import type { Consumer } from "../types/delivery.js";
import { type Store, worktreeMetaKey } from "../types/store.js";
import { CONSUMER_EXPIRY_MS } from "../types/store-records.js";
import type { Headed, Resumed as ResumedMoment } from "./session-rows/at-registration.js";
import { readRow, writeRow } from "./session-rows/io.js";
import { CLEAR, defineOwnRow, defineRow } from "./session-rows/row.js";
import { readAll, slot } from "./slots.js";

/*
 * Where the changes a consumer is told about start (task 001-91, D6): the revision a consumer
 * registered at. Task 001-94 (review wave 10b): a consumer still registered
 * keeps it (B1); one that left and comes back within `CONSUMER_EXPIRY_MS`
 * keeps it too, minus the revisions made while it was away (N4). Task 001-96
 * (review wave 10c B1, S1): a `start` revision is never the agent's
 * (`changedAfter`), and "none of the files changed here" needs the daemon that was
 * live and past its start scan at registration (`seesEveryChange`).
 */

/**
 * A revision range `(after, upTo]` that is not the consumer's: it was not
 * registered. `upTo` is the revision it came back at, so the range is empty
 * when nothing changed while it was away (review 0.1.290 B1).
 */
type Gap = readonly [after: RevisionNumber, upTo: RevisionNumber];

/** The revision `consumer`'s changes start after, and the ranges left out since. */
export interface Registration {
  readonly since: RevisionNumber;
  readonly gaps: readonly Gap[];
  /**
   * The `startedAt` of the live daemon whose bootstrap marker was written
   * when the consumer registered; absent when none was.
   */
  readonly scanned?: EpochMs;
  /**
   * Row 011-312: the commit `HEAD` named when the consumer first registered
   * (`registrationHead`); absent when Git's files could not tell, or for a
   * registration from before it.
   */
  readonly head?: string;
}

/** A registration of a consumer that left, kept until `leftTime + CONSUMER_EXPIRY_MS`. */
interface Parked extends Registration {
  readonly leftAt: RevisionNumber;
  readonly leftTime: EpochMs;
  /** The 001-224 line was said in the session (review wave 13u, B2); absent when not. */
  readonly said?: true;
  /** The paths the consumer was told no test reads (review wave 13as, B2); absent when none. */
  readonly uncovered?: readonly RelativePath[];
  /** Row 005-100: the revision its own count counted from (`edits.ts`); absent when none. */
  readonly editsSince?: RevisionNumber;
}

/** What a parked registration taken up brings back beside its revisions. */
export interface Resumed {
  readonly said: boolean;
  /** `uncoveredTold` when it left: told once per consumer, so not again after it returns. */
  readonly uncovered: readonly RelativePath[];
  /**
   * Row 005-100: the revision its own count counted from when it left, so a resumed session's
   * count goes on; `null` when it had none.
   */
  readonly editsSince: RevisionNumber | null;
}

const RESUMED_MOMENT: unique symbol = Symbol("registration:resumed");

/** Brand held only by `takeUp` so no other module can build a `Resumed` registration moment. */
export interface ResumedBrand {
  readonly [RESUMED_MOMENT]: true;
}

/** `meta` key of a worktree's registration revisions. */
export function registeredMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("registered", worktreeId);
}

/** `meta` key of the registrations of consumers that left. */
function parkedMetaKey(worktreeId: WorktreeId): string {
  return worktreeMetaKey("registeredLeft", worktreeId);
}

const isNumber = (value: unknown): value is number => typeof value === "number";
const isString = (value: unknown): value is string => typeof value === "string";
const isGap = (value: unknown): value is Gap =>
  Array.isArray(value) && value.length === 2 && value.every(isNumber);

function toRegistration(value: unknown): Registration | null {
  if (isNumber(value)) return { since: value, gaps: [] };
  if (!isRecord(value) || !isNumber(value.since) || !Array.isArray(value.gaps)) return null;
  if (!value.gaps.every(isGap)) return null;
  return {
    since: value.since,
    gaps: value.gaps,
    ...(isNumber(value.scanned) ? { scanned: value.scanned } : {}),
    ...(isString(value.head) ? { head: value.head } : {}),
  };
}

/** A bare number when nothing else is kept: the form 0.1.10 hooks read. */
const stored = (r: Registration): unknown =>
  r.gaps.length === 0 && r.scanned === undefined && r.head === undefined ? r.since : r;

export const registeredRow = defineRow({
  name: "registered",
  key: registeredMetaKey,
  parse: toRegistration,
  stored: (value) => (value === null ? null : stored(value)),
  clear: "if-present",
  end: {
    park: "moved-into",
    why: "park moves it into registeredLeft at a drop; kept at the 12 hour expiry: the Stop of a session that comes back reads it before it registers again (src/harness/shared/stop.ts readTree, no-edit.ts); the next registration of that session rewrites it, and the next write of the row by another session drops it",
  },
  registration: { at: "take-up" },
  tell: { as: "outside", writer: "registration take-up" },
});

export const registeredLeftRow = defineOwnRow({
  name: "registeredLeft",
  key: parkedMetaKey,
  holds: (store, worktreeId, slotName) =>
    Object.hasOwn(readAll(store, parkedMetaKey(worktreeId)), slotName),
  end: {
    park: "itself",
    why: "the parked registration; outlives the session for 12 hours",
  },
  registration: { at: "take-up" },
  tell: { as: "outside", writer: "park and take-up" },
});

/** `consumer`'s registration; `null` when none was recorded (0.1.9 or older, or 0.1.12 before the start scan). */
export function registration(store: Store, consumer: Consumer): Registration | null {
  return readRow(store, consumer, registeredRow);
}

/** The `startedAt` of the live daemon when it has written its bootstrap marker, else `null`. */
export function scannedDaemon(
  store: Store,
  worktreeId: WorktreeId,
  alive: boolean,
): EpochMs | null {
  const daemon = store.worktrees.get(worktreeId)?.daemon ?? null;
  if (!alive || daemon === null) return null;
  return scannedBy(store, worktreeId, daemon.startedAt) ? daemon.startedAt : null;
}

/**
 * Row 011-312: the commit `HEAD` names in the worktree at `root`, as a
 * registration records it: read from the git dir without spawning git
 * (`readGitHead`), a linked worktree's and a detached `HEAD` included;
 * `null` when it is unborn or its files cannot be read, and then the
 * registration records none.
 */
export function registrationHead(root: AbsolutePath): string | null {
  try {
    return readGitHead(root);
  } catch {
    return null;
  }
}

/**
 * Whether every change since `r` registered is in a revision. A daemon's
 * start scan hashes the files it has no hash for without a revision (a new
 * worktree's every file, a file created while no daemon ran), so an agent
 * edit made before a start scan after registration can be in none. True only
 * while the daemon that had finished its start scan at registration is the
 * one recorded; "none of the files changed here" needs it (task 001-96).
 */
export function seesEveryChange(store: Store, worktreeId: WorktreeId, r: Registration): boolean {
  const daemon = store.worktrees.get(worktreeId)?.daemon ?? null;
  return r.scanned !== undefined && daemon?.startedAt === r.scanned;
}

/**
 * Records where a newly registered `consumer`'s changes start: after
 * `revision`, or after its parked registration with `(leftAt, revision]`
 * left out, with `scanned` (`scannedDaemon`) and `head`
 * (`registrationHead`, row 011-312). Call inside the registration's
 * transaction, and only for a consumer not registered before. Returns what
 * a parked registration brings back, `null` when none was kept.
 */
export function tellRegistered(
  store: Store,
  consumer: Consumer,
  revision: RevisionNumber,
  {
    at,
    scanned,
    head = null,
  }: {
    readonly at: EpochMs;
    readonly scanned: EpochMs | null;
    readonly head?: string | null;
  },
): Resumed | null {
  const parked = unpark(store, consumer, at);
  const next = parked === null ? fresh(revision, scanned, head) : back(parked, revision, scanned);
  writeRow(store, consumer, registeredRow, next);
  // 011-18: the keys a first-seen failure's baseline is looked up at.
  recordRegisteredKeys(store, consumer.worktreeId, slot(consumer), {
    resumed: parked !== null,
    kept: registeredSlots(store, consumer.worktreeId, at),
  });
  if (parked === null) return null;
  return {
    said: parked.said === true,
    uncovered: parked.uncovered ?? [],
    editsSince: parked.editsSince ?? null,
  };
}

/**
 * Takes up a fresh consumer's parked registration (or starts a new one) inside
 * the registration's transaction and returns the `Resumed` moment for
 * `registerRows`. Only `takeUp` can build `Resumed`.
 */
export function takeUp(headed: Headed, options: { readonly root?: AbsolutePath }): ResumedMoment {
  const { root } = options;
  // Review wave 10d, S2: after tool calls the registration revision may hold their edits.
  const alive = headed.options.atStart === true && headed.header.daemon?.state === "alive";
  const resumed = tellRegistered(headed.store, headed.consumer, headed.header.revision, {
    at: headed.at,
    scanned: scannedDaemon(headed.store, headed.consumer.worktreeId, alive),
    head: root === undefined ? null : registrationHead(root),
  });
  return {
    [RESUMED_MOMENT]: true,
    phase: "resumed",
    store: headed.store,
    consumer: headed.consumer,
    at: headed.at,
    still: headed.still,
    options: headed.options,
    states: headed.states,
    reportsNewFailure: headed.reportsNewFailure,
    mark: headed.mark,
    header: headed.header,
    told: headed.told,
    resumed,
  };
}

/** The slots of the worktree's registrations and of its parked ones not expired `at` (S1). */
function registeredSlots(store: Store, worktreeId: WorktreeId, at: EpochMs): ReadonlySet<string> {
  const slots = new Set(Object.keys(readAll(store, registeredMetaKey(worktreeId))));
  for (const [k, v] of Object.entries(readAll(store, parkedMetaKey(worktreeId)))) {
    if (isRecord(v) && isNumber(v.leftTime) && v.leftTime >= at - CONSUMER_EXPIRY_MS) slots.add(k);
  }
  return slots;
}

function fresh(since: RevisionNumber, scanned: EpochMs | null, head: string | null): Registration {
  return {
    since,
    gaps: [],
    ...(scanned === null ? {} : { scanned }),
    ...(head === null ? {} : { head }),
  };
}

/**
 * A parked registration taken up at `revision`: what changed while it was
 * away is left out, and where it came back is kept, the gap empty when
 * nothing changed (`codeSeenUpTo` reads it). It keeps `scanned` only when
 * the same daemon is live and scanned now: another one's start scan may
 * have seeded an edit. It keeps the first registration's `head`, as it
 * keeps its `since` (row 011-312).
 */
function back(parked: Parked, revision: RevisionNumber, scanned: EpochMs | null): Registration {
  const away: Gap = [parked.leftAt, revision];
  const r = {
    since: parked.since,
    gaps: revision >= parked.leftAt ? [...parked.gaps, away] : parked.gaps,
    ...(parked.head === undefined ? {} : { head: parked.head }),
  };
  return scanned !== null && parked.scanned === scanned ? { ...r, scanned } : r;
}

/**
 * Forgets `consumer`'s registration and parks it, with the revision it left
 * at, whether it was `said` the 001-224 line, the `uncovered` paths it was
 * told and the revision its own count counted from (`editsSince`, row 005-100), for a registration of the same session and agent to take up (N4,
 * review waves 13u B2 and 13as B2). They expire with it. Call inside the
 * unregistration's transaction.
 */
export function park(
  store: Store,
  consumer: Consumer,
  at: EpochMs,
  { said, uncovered, editsSince }: Resumed = { said: false, uncovered: [], editsSince: null },
): void {
  const current = registration(store, consumer);
  writeRow(store, consumer, registeredRow, CLEAR);
  if (current === null) return;
  const leftAt = store.revisions.latest(consumer.worktreeId)?.number ?? 0;
  const told = {
    ...(said ? { said: true as const } : {}),
    ...(uncovered.length > 0 ? { uncovered } : {}),
    ...(editsSince === null ? {} : { editsSince }),
  };
  writeParked(store, consumer, at, { ...current, leftAt, leftTime: at, ...told });
}

/**
 * Row 005-100: the revisions the parked registrations' own counts count from, so the re-key
 * record keeps what a resumed session's count still reads (`edits.ts`, `prune`).
 */
export function parkedEditsSinces(store: Store, worktreeId: WorktreeId): RevisionNumber[] {
  return Object.values(readAll(store, parkedMetaKey(worktreeId))).flatMap((v) =>
    isRecord(v) && isNumber(v.editsSince) ? [v.editsSince] : [],
  );
}

/** Takes `consumer`'s parked registration out of the row; `null` when none is kept. */
function unpark(store: Store, consumer: Consumer, at: EpochMs): Parked | null {
  const value = readAll(store, parkedMetaKey(consumer.worktreeId))[slot(consumer)];
  if (value === undefined) return null;
  writeParked(store, consumer, at, null);
  const r = toRegistration(value);
  if (r === null || !isRecord(value) || !isNumber(value.leftAt) || !isNumber(value.leftTime)) {
    return null;
  }
  if (value.leftTime < at - CONSUMER_EXPIRY_MS) return null;
  const told = {
    ...(value.said === true ? { said: true as const } : {}),
    ...(Array.isArray(value.uncovered)
      ? { uncovered: value.uncovered.filter((p): p is string => typeof p === "string") }
      : {}),
    ...(isNumber(value.editsSince) ? { editsSince: value.editsSince } : {}),
  };
  return { ...r, leftAt: value.leftAt, leftTime: value.leftTime, ...told };
}

/** Writes `consumer`'s parked value, `null` to drop it; drops every entry older than the expiry. */
function writeParked(store: Store, consumer: Consumer, at: EpochMs, value: Parked | null): void {
  const key = parkedMetaKey(consumer.worktreeId);
  const all = readAll(store, key);
  const next: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(all)) {
    if (isRecord(v) && isNumber(v.leftTime) && v.leftTime >= at - CONSUMER_EXPIRY_MS) next[k] = v;
  }
  if (value === null) delete next[slot(consumer)];
  else next[slot(consumer)] = value;
  if (Object.keys(next).length === 0 && Object.keys(all).length === 0) return;
  store.meta.set(key, JSON.stringify(next));
}

/**
 * What revisions after `r.since` up to `revision` changed, gaps left out, in
 * one query (N3). `changed` holds the paths of revisions the daemon saw as
 * they happened. `unknown` holds the paths of `start` revisions: a start
 * scan records what changed while no daemon ran, and absorbs an edit made
 * before it ran, so whose they are is not known (task 001-96, review wave
 * 10c B1). That includes `r.since` when it is one and the registration has
 * no `scanned`: only a registration made before the scan can have an edit
 * in it (task 001-99, review wave 10d S1).
 */
export function changedAfter(
  store: Store,
  worktreeId: WorktreeId,
  r: Registration,
  revision: RevisionNumber,
): Changed {
  const changed = new Set<RelativePath>();
  const unknown = new Set<RelativePath>();
  for (const { number, trigger, changes } of store.revisions.range(
    worktreeId,
    Math.max(r.since - 1, 0),
    revision,
  )) {
    if (r.gaps.some(([after, upTo]) => number > after && number <= upTo)) continue;
    const start = trigger === "start";
    if (number === r.since && (!start || r.scanned !== undefined)) continue;
    for (const change of changes) (start ? unknown : changed).add(change.path);
  }
  return { changed, unknown };
}

/** `changedAfter`'s answer. */
export interface Changed {
  readonly changed: ReadonlySet<RelativePath>;
  readonly unknown: ReadonlySet<RelativePath>;
}
