import type { Store } from "../../src/core/types/store.js";

/*
 * Row 011-498 (gh-371 slice 2): a store whose chosen writes a busy store
 * refuses, as another connection holding the write lock past the store's
 * own wait would, so the keying's retry can be watched without a second
 * process.
 */

/** The error a busy store throws (`isBusy`). */
export const busyError = () => Object.assign(new Error("database is locked"), { errcode: 5 });

/** One refusal plan: `refuse()` says whether the write starting now is refused. */
export interface Refusals {
  /** Refusals left; `Infinity` until `free()`. */
  left: number;
  /** Writes refused so far. */
  readonly refused: () => number;
  /** The store frees: no further write is refused. */
  free(): void;
  /** Whether the write starting now is refused (and counts it). */
  refuse(): boolean;
}

/** Refuses the next `times` writes it is asked about; `Infinity` holds until `free`. */
export function refusals(times = 1): Refusals {
  let refused = 0;
  const plan: Refusals = {
    left: times,
    refused: () => refused,
    free() {
      plan.left = 0;
    },
    refuse() {
      if (plan.left <= 0) return false;
      plan.left -= 1;
      refused += 1;
      return true;
    },
  };
  return plan;
}

/** `store.meta.set` of `key` refused while `plan` says so. Returns the restore. */
export function refuseMeta(store: Store, key: string, plan: Refusals): () => void {
  const meta = store.meta;
  const real = meta.set.bind(meta);
  meta.set = (k: string, value: string) => {
    if (k === key && plan.refuse()) throw busyError();
    real(k, value);
  };
  return () => {
    meta.set = real;
  };
}

/**
 * The store's outermost transactions refused while `plan` says so and
 * `when()` holds (a stack read, say). Returns the restore.
 */
export function refuseTransactions(store: Store, plan: Refusals, when: () => boolean): () => void {
  const real = store.transaction.bind(store);
  let depth = 0;
  store.transaction = ((fn: () => unknown) => {
    if (depth === 0 && when() && plan.refuse()) throw busyError();
    depth += 1;
    try {
      return real(fn);
    } finally {
      depth -= 1;
    }
  }) as typeof store.transaction;
  return () => {
    store.transaction = real;
  };
}
