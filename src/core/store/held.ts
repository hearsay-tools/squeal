import type { DatabaseSync } from "node:sqlite";

/** What one idle release did to the connections a daemon holds. */
export interface Shrunk {
  /** Connections whose page cache `PRAGMA shrink_memory` gave back. */
  readonly shrunk: number;
  /** Connections inside a transaction, left alone. */
  readonly inTransaction: number;
}

/**
 * Spec 025 D19 (row 025-56): the SQLite connections a daemon holds on its
 * main thread, whose page caches its idle release gives back. A connection
 * fills its cache up to `cache_size` as it reads and keeps it while it is
 * open; `PRAGMA shrink_memory` frees the cache's unused pages. The next read
 * reads its pages again, from the OS's file cache.
 *
 * A connection closed since it was held is dropped at the next `hold` or
 * `shrink`. One inside a transaction is skipped: its pages belong to the
 * transaction. On the main thread no transaction is open while the idle
 * release runs (every store transaction is synchronous); the skip is for a
 * caller that ever holds one across an `await`.
 */
export class HeldConnections {
  readonly #held = new Set<DatabaseSync>();

  /** Holds `db` until it closes; returns it. */
  hold(db: DatabaseSync): DatabaseSync {
    this.#prune();
    this.#held.add(db);
    return db;
  }

  /** The open connections held now. */
  size(): number {
    this.#prune();
    return this.#held.size;
  }

  /** `PRAGMA shrink_memory` on each open connection outside a transaction. */
  shrink(): Shrunk {
    this.#prune();
    let shrunk = 0;
    let inTransaction = 0;
    for (const db of this.#held) {
      if (db.isTransaction) {
        inTransaction += 1;
        continue;
      }
      db.exec("PRAGMA shrink_memory");
      shrunk += 1;
    }
    return { shrunk, inTransaction };
  }

  #prune(): void {
    for (const db of this.#held) if (!db.isOpen) this.#held.delete(db);
  }
}
