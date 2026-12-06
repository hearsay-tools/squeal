import type { EpochMs, WorktreeId } from "../types/common.js";
import { type Store, worktreeMetaKey } from "../types/store.js";

/*
 * Row 026-108 R2 (review 0.1.761, B2): a named wait whose file a recorded
 * remote outage holds stops holding for it once nothing can give it a
 * verdict (S3). The daemon knows when something can: a `squeal retry` it
 * took (a wait's ask tells it one) or a remote's recovery, from the moment
 * it is taken, through its turn behind runner work, its connect and its
 * planning, to its end. It records that span here, per worktree; the wait
 * reads it (`status-wait-ask.ts`). `until` absent: work is in flight now.
 * A daemon that died in flight leaves `until` absent; its successor's next
 * piece of work writes the record again.
 */

/** The last span of outage work: begun at `since`, ended at `until` (absent while in flight). */
export interface OutageWorkRecord {
  readonly since: EpochMs;
  readonly until?: EpochMs;
}

/** `worktreeId`'s record; `null` when none was written or it does not parse. */
export function readOutageWork(store: Store, worktreeId: WorktreeId): OutageWorkRecord | null {
  const raw = store.meta.get(worktreeMetaKey("outageWork", worktreeId));
  if (raw === null) return null;
  try {
    const value = JSON.parse(raw) as Partial<OutageWorkRecord> | null;
    return typeof value?.since === "number"
      ? { since: value.since, ...(typeof value.until === "number" ? { until: value.until } : {}) }
      : null;
  } catch {
    return null;
  }
}

/** Whether `record` says outage work is in flight now. */
export const outageWorkInFlight = (record: OutageWorkRecord | null): boolean =>
  record !== null && record.until === undefined;

/**
 * One scheduler's outage work (`track`): the record is written when the
 * first piece begins and when the last one in flight ends. A write the
 * store refuses is reported (`failed`) and never fails the work: the wait
 * then reads what it read before, which bounds it by its ack window.
 */
export class OutageWork {
  #inFlight = 0;

  constructor(
    private readonly store: Store,
    private readonly worktreeId: WorktreeId,
    private readonly now: () => EpochMs,
    private readonly failed: (error: unknown) => void,
  ) {}

  /** `work`, recorded as outage work in flight until it settles. */
  async track<T>(work: () => Promise<T>): Promise<T> {
    if (this.#inFlight++ === 0) this.#write({ since: this.now() });
    try {
      return await work();
    } finally {
      if (--this.#inFlight === 0) {
        const since = readOutageWork(this.store, this.worktreeId)?.since ?? this.now();
        this.#write({ since, until: this.now() });
      }
    }
  }

  #write(record: OutageWorkRecord): void {
    try {
      this.store.meta.set(worktreeMetaKey("outageWork", this.worktreeId), JSON.stringify(record));
    } catch (error) {
      this.failed(error);
    }
  }
}
