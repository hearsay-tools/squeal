import type { DatabaseSync } from "node:sqlite";

/**
 * Spec 025 D19 (review 0.1.788 B2): an open connection gives its page
 * cache back to SQLite's allocator (`PRAGMA shrink_memory`). Skipped while
 * a transaction is open, whose pages it still needs; `false` when it was
 * skipped or there is no open connection.
 */
export function shrinkMemory(db: DatabaseSync | undefined): boolean {
  if (db === undefined || !db.isOpen || db.isTransaction) return false;
  db.exec("PRAGMA shrink_memory");
  return true;
}
