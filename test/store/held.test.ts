import { DatabaseSync } from "node:sqlite";
import { describe, expect, it } from "vitest";
import { HeldConnections } from "../../src/core/store/held.js";
import { connectionOf } from "../../src/core/store/store.js";
import { deferCleanup } from "../unit-cleanup.js";
import { fakeCommonDir, open } from "./helpers.js";

/* Spec 025 D19 (row 025-56): the daemon's idle release gives back its connections' page caches. */

/** A connection to the store in a fresh common dir, with each `exec` it ran. */
function connection() {
  const store = open(fakeCommonDir());
  const db = connectionOf(store).db;
  const ran: string[] = [];
  const exec = db.exec.bind(db);
  db.exec = (sql: string) => {
    ran.push(sql);
    exec(sql);
  };
  return { store, db, ran };
}

const shrinks = (ran: readonly string[]) => ran.filter((sql) => sql === "PRAGMA shrink_memory");

describe("HeldConnections (025 D19)", () => {
  it("runs PRAGMA shrink_memory once on each held connection, and reads still work after it", () => {
    const held = new HeldConnections();
    const a = connection();
    const b = connection();
    held.hold(a.db);
    held.hold(b.db);
    a.store.transaction(() => a.store.meta.set("k", "v"));

    expect(held.shrink()).toEqual({ shrunk: 2, inTransaction: 0 });
    expect(shrinks(a.ran)).toHaveLength(1);
    expect(shrinks(b.ran)).toHaveLength(1);
    expect(a.store.meta.get("k")).toBe("v");
  });

  it("drops a connection once it closed, so a closed one is no error", () => {
    const held = new HeldConnections();
    const a = connection();
    const b = connection();
    held.hold(a.db);
    held.hold(b.db);
    a.store.close();

    expect(held.size()).toBe(1);
    expect(held.shrink()).toEqual({ shrunk: 1, inTransaction: 0 });
    expect(shrinks(b.ran)).toHaveLength(1);
  });

  it("leaves a connection inside a transaction alone, and the transaction commits after", () => {
    const held = new HeldConnections();
    const a = connection();
    const b = connection();
    held.hold(a.db);
    held.hold(b.db);
    // Meanwhile: a write in flight on one connection while the idle release runs.
    a.store.transaction(() => {
      a.store.meta.set("during", "1");
      expect(held.shrink()).toEqual({ shrunk: 1, inTransaction: 1 });
    });

    expect(shrinks(a.ran)).toEqual([]);
    expect(shrinks(b.ran)).toHaveLength(1);
    expect(a.store.meta.get("during")).toBe("1");
  });

  it("holds a connection once however often it is held", () => {
    const held = new HeldConnections();
    const db = new DatabaseSync(":memory:");
    deferCleanup(() => db.close());
    held.hold(db);
    held.hold(db);
    expect(held.shrink()).toEqual({ shrunk: 1, inTransaction: 0 });
  });
});
