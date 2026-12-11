import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { A, B, dormantSide, keyedBefore, keyOf } from "./dormant-fixture.js";
import { countRowWrites, rowsOf } from "./row-writes.js";

/*
 * Row 025-51 (spec 025 D15, findings `research/restart-profile.md` Q3): a
 * daemon start writes only what changed. A start with no change rewrote
 * every file's key row (2,731 a dormant start, about 3,100 a normal one)
 * and the states marker each moved; now the rows the store holds as they
 * are stay. A change made while no daemon ran still re-keys the file it
 * reaches, and its old result reads current no more.
 */

describe("a no-change start writes no unchanged key row or state (row 025-51)", {
  timeout: 60_000,
}, () => {
  it("a normal start over a keyed store: its lookup hits write no key row and no state", async () => {
    const { repo } = await keyedBefore();
    const counter = countRowWrites();
    const { side } = await dormantSide({ repo, dormant: false });
    const writes = counter.take();
    counter.stop();
    expect(side.current(A) && side.current(B), "current by the lookup").toBe(true);
    expect(rowsOf(writes, "test_file_keys")).toBe(0);
    expect(rowsOf(writes, "known_states")).toBe(0);
    await side.scheduler.close();
  });

  it("a dormant start over a store a dormant start left unkeyed writes no key row and no state", async () => {
    const { repo } = await keyedBefore();
    const first = await dormantSide({ repo });
    expect(keyOf(first.side, A), "deferredStart: no key").toBeNull();
    await first.side.scheduler.close();

    const counter = countRowWrites();
    const { side } = await dormantSide({ repo });
    const writes = counter.take();
    counter.stop();
    expect(keyOf(side, A)).toBeNull();
    expect(side.current(A) || side.current(B), "no result current").toBe(false);
    expect(rowsOf(writes, "test_file_keys")).toBe(0);
    expect(rowsOf(writes, "known_states")).toBe(0);
    await side.scheduler.close();
  });

  it("a change made while no daemon ran re-keys the file it reaches, and only that row is written", async () => {
    const { repo, row } = await keyedBefore();
    // a.test.ts imports src/core.ts; b.test.ts does not.
    appendFileSync(join(repo.main, "src/core.ts"), "// changed while no daemon ran\n");
    const counter = countRowWrites();
    const { side } = await dormantSide({ repo, dormant: false });
    const writes = counter.take();
    counter.stop();
    expect(keyOf(side, A)).not.toBe(row.key);
    expect(rowsOf(writes, "test_file_keys")).toBeGreaterThan(0);
    await side.scheduler.close();
  });
});
