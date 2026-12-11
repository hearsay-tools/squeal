import { DatabaseSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import { shrinkMemory } from "../../src/core/store-process/relay-shrink.js";

/* Spec 025 D19 (review 0.1.788 B2): the relay thread's own write connection at the idle release. */

/** An in-memory connection whose `exec` calls the test reads. */
function recorded() {
  const db = new DatabaseSync(":memory:");
  const calls: string[] = [];
  const exec = db.exec.bind(db);
  db.exec = (sql: string) => {
    calls.push(sql);
    exec(sql);
  };
  return { db, calls };
}

describe("shrinking the relay thread's own connection (row 025-54)", () => {
  it("shrinks an open connection between transactions", () => {
    const { db, calls } = recorded();
    db.exec("CREATE TABLE t (v)");
    expect(shrinkMemory(db)).toBe(true);
    expect(calls).toContain("PRAGMA shrink_memory");
    db.close();
  });

  it("skips a connection inside a transaction, a closed one and none", () => {
    const { db, calls } = recorded();
    db.exec("BEGIN");
    expect(shrinkMemory(db)).toBe(false);
    db.exec("COMMIT");
    db.close();
    expect(shrinkMemory(db)).toBe(false);
    expect(shrinkMemory(undefined)).toBe(false);
    expect(calls).not.toContain("PRAGMA shrink_memory");
  });
});
