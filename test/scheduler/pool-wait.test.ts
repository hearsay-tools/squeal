import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clearMark, type PoolMark, writeMark } from "../../src/core/capacity/marks.js";
import { TierCapacity, WAIT_FOR_CAPACITY } from "../../src/core/scheduler/capacity.js";
import { POOL_WAIT_REFRESH_MS, PoolWaits, runWaitKey } from "../../src/core/scheduler/pool-wait.js";
import type { AbsolutePath, WorktreeId } from "../../src/core/types/common.js";
import type { PoolGate, PoolWait } from "../../src/core/types/standing.js";

/*
 * Row 011-309 (spec 011 C10 Capacity as amended 2026-11-07, "a pool wait is
 * told"; `tasks/011-308/design.md` D2): a lane whose tier the pool refused
 * waits for CPU from its first refusal to a grant in that lane. The daemon
 * logs one line at its start and one, with its seconds, at its grant, none
 * per recheck, and publishes since when and what the pool read for status.
 * A batch's tier, which goes on without a permit (row 011-308), names no
 * lane: nothing waits. What the act step asks the pool for each is
 * `tier-start-batch.test.ts`'s (row 011-349).
 */

/** A background ceiling of 12 busy CPUs, the slots, on any machine with 12 CPUs or more (row 011-404). */
const CEILING_12 = Math.min(1, 12 / availableParallelism());
const GATE: PoolGate = { busyCores: 21.4, cpus: 24, hostSlots: 12, grants: 7 };

/** A `PoolWaits` on a clock the test moves, its log lines and its writes. */
function waits() {
  const at = { now: 1_000_000 };
  const lines: string[] = [];
  const rows: { lanes: Map<string, PoolWait>; at: number }[] = [];
  const pool = new PoolWaits({
    now: () => at.now,
    log: (line) => lines.push(line),
    publish: (lanes, written) => rows.push({ lanes: new Map(lanes), at: written }),
  });
  return { pool, at, lines, rows };
}

describe("a lane's wait for the pool (row 011-309)", () => {
  it("logs its start once and its grant with its seconds, none per recheck", () => {
    const { pool, at, lines } = waits();
    pool.refused("vitest", GATE);
    for (let s = 2; s <= 62; s += 2) {
      at.now += 2_000;
      pool.refused("vitest", { ...GATE, busyCores: 20 + (s % 3) });
    }
    at.now += 1_000;
    pool.granted("vitest");

    expect(lines).toEqual([
      "the pool refused the vitest lane's tier: it waits for CPU (21 of 24 cores in use; Squeal's daemons hold 7 of 12 test slots); the daemon asks again every 2 s",
      "the pool granted the vitest lane's tier after 63 s of waiting for CPU",
    ]);
    // A grant with no wait open logs nothing.
    pool.granted("vitest");
    expect(lines).toHaveLength(2);
  });

  it("writes since when at its start, the pool's latest reading every 10 s, and no row once granted", () => {
    const { pool, at, rows } = waits();
    const start = at.now;
    pool.refused("vitest", GATE);
    at.now += 2_000;
    pool.refused("vitest", { ...GATE, grants: 8 });
    expect(rows).toHaveLength(1);
    at.now += POOL_WAIT_REFRESH_MS;
    pool.refused("vitest", { ...GATE, grants: 9 });

    expect(rows.map((r) => r.at)).toEqual([start, at.now]);
    expect(rows[1]?.lanes.get("vitest")).toEqual({ ...GATE, grants: 9, since: start });
    pool.granted("vitest");
    expect(rows.at(-1)?.lanes.size).toBe(0);
  });

  it("refusals more than 30 s apart are two waits; a lane that stops looking leaves the row", () => {
    const { pool, at, lines, rows } = waits();
    pool.refused("vitest", GATE);
    at.now += 31_000;
    pool.refused("node", GATE);
    expect(rows.at(-1)?.lanes.has("vitest")).toBe(false);
    pool.refused("vitest", GATE);
    expect(rows.at(-1)?.lanes.get("vitest")?.since).toBe(at.now);
    expect(lines.filter((l) => l.startsWith("the pool refused the vitest"))).toHaveLength(2);
  });

  it("drops its row when the scheduler closes, and writes none when it held no wait", () => {
    const quiet = waits();
    quiet.pool.close();
    expect(quiet.rows).toEqual([]);

    const { pool, rows } = waits();
    pool.refused("vitest", GATE);
    pool.close();
    expect(rows.at(-1)?.lanes.size).toBe(0);
  });

  it("moment 5: a lane's wait and a run's wait do not end each other, and left logs no-grant once (row 026-94)", () => {
    const { pool, at, lines, rows } = waits();
    const r1 = runWaitKey("6f1c-1");
    const r2 = runWaitKey("6f1c-2");
    expect(r1).toBe("run:6f1c-1");

    // `left` with no entry logs and writes nothing.
    pool.left(r1);
    expect(lines).toEqual([]);
    expect(rows).toEqual([]);

    // Both a lane's wait and a run's wait are open.
    pool.refused("vitest", GATE);
    pool.refused(r1, GATE);
    expect([...(rows.at(-1)?.lanes.keys() ?? [])]).toEqual(["vitest", r1]);

    // Granting the run's wait leaves the lane's entry and logs the run's line.
    at.now += 10_000;
    pool.granted(r1);
    expect([...(rows.at(-1)?.lanes.keys() ?? [])]).toEqual(["vitest"]);

    // Open a second run wait, then grant the lane's: the run's entry stays.
    pool.refused(r2, GATE);
    at.now += 5_000;
    pool.granted("vitest");
    expect([...(rows.at(-1)?.lanes.keys() ?? [])]).toEqual([r2]);

    // Ending the second run's wait with `left` drops the row and logs stopped waiting.
    at.now += 4_000;
    pool.left(r2);
    expect(rows.at(-1)?.lanes.size).toBe(0);

    // Calling `left` again after the entry is gone logs and writes nothing.
    const writesAfterLeft = rows.length;
    pool.left(r2);
    expect(rows).toHaveLength(writesAfterLeft);

    expect(lines).toEqual([
      "the pool refused the vitest lane's tier: it waits for CPU (21 of 24 cores in use; Squeal's daemons hold 7 of 12 test slots); the daemon asks again every 2 s",
      "the pool refused run 6f1c-1, back from the remote: it waits for CPU (21 of 24 cores in use; Squeal's daemons hold 7 of 12 test slots); the daemon asks again every 2 s",
      "the pool granted run 6f1c-1, back from the remote, after 10 s of waiting for CPU",
      "the pool refused run 6f1c-2, back from the remote: it waits for CPU (21 of 24 cores in use; Squeal's daemons hold 7 of 12 test slots); the daemon asks again every 2 s",
      "the pool granted the vitest lane's tier after 15 s of waiting for CPU",
      "run 6f1c-2, back from the remote, stopped waiting for CPU after 9 s with no grant",
    ]);
  });
});

describe("TierCapacity tells a lane's wait what the pool read (row 011-309)", () => {
  let root: string;
  let dir: AbsolutePath;
  beforeEach(() => {
    root = mkdtempSync(join(tmpdir(), "squeal-pool-wait-test-"));
    dir = join(root, "squeal-uid") as AbsolutePath;
    mkdirSync(dir, { recursive: true, mode: 0o700 });
  });
  afterEach(() => rmSync(root, { recursive: true, force: true }));

  it("a refused tier that names its lane starts its wait, and a grant there ends it", () => {
    // Two other daemons hold 7 of 12 permits on 13 cores, above the ceiling: the gate refuses (row 011-98).
    const others: PoolMark[] = [
      { id: "other-0", want: 3, grant: 3, since: null, cores: 6 },
      { id: "other-1", want: 4, grant: 4, since: null, cores: 7 },
    ];
    for (const mark of others) writeMark(dir, mark);
    const { pool, at, lines, rows } = waits();
    const capacity = new TierCapacity(
      { dir, hostSlots: 12, host: null, backgroundShare: CEILING_12 },
      "wt-011-309" as WorktreeId,
      () => {},
      pool,
    );
    try {
      expect(capacity.take(4, "fast", 1, "backlog")).toBe(WAIT_FOR_CAPACITY);
      expect(lines).toEqual([]);
      expect(capacity.take(4, "fast", 1, "backlog", "vitest")).toBe(WAIT_FOR_CAPACITY);
      expect(rows.at(-1)?.lanes.get("vitest")).toEqual({
        since: at.now,
        busyCores: 13,
        cpus: availableParallelism(),
        hostSlots: 12,
        grants: 7,
      });

      for (const mark of others) clearMark(dir, mark.id as WorktreeId);
      at.now += 5_000;
      const lease = capacity.take(4, "fast", 1, "backlog", "vitest");
      expect(lease).not.toBe(WAIT_FOR_CAPACITY);
      if (lease !== WAIT_FOR_CAPACITY) lease?.release();
      expect(lines).toHaveLength(2);
      expect(lines[1]).toBe("the pool granted the vitest lane's tier after 5 s of waiting for CPU");
      expect(rows.at(-1)?.lanes.size).toBe(0);
    } finally {
      capacity.close();
    }
  });

  it("a batch's grant ends its lane's wait; a batch's refusal starts none (review 0.1.413 B2)", () => {
    const others: PoolMark[] = [
      { id: "other-0", want: 3, grant: 3, since: null, cores: 6 },
      { id: "other-1", want: 4, grant: 4, since: null, cores: 7 },
    ];
    for (const mark of others) writeMark(dir, mark);
    const { pool, at, lines, rows } = waits();
    const capacity = new TierCapacity(
      { dir, hostSlots: 12, host: null, backgroundShare: CEILING_12 },
      "wt-011-309" as WorktreeId,
      () => {},
      pool,
    );
    try {
      // A batch's refusal (it goes on as an edit's tier) starts no wait.
      expect(capacity.take(4, "fast", 1, "backlog", "vitest", false)).toBe(WAIT_FOR_CAPACITY);
      expect(lines).toEqual([]);
      // The backlog's refusal does.
      expect(capacity.take(4, "fast", 1, "backlog", "vitest")).toBe(WAIT_FOR_CAPACITY);
      expect(lines).toHaveLength(1);
      expect(rows.at(-1)?.lanes.has("vitest")).toBe(true);

      for (const mark of others) clearMark(dir, mark.id as WorktreeId);
      at.now += 7_000;
      const lease = capacity.take(6, "fast", 1, "backlog", "vitest", false);
      expect(lease).not.toBe(WAIT_FOR_CAPACITY);
      if (lease !== WAIT_FOR_CAPACITY) lease?.release();
      expect(lines[1]).toBe("the pool granted the vitest lane's tier after 7 s of waiting for CPU");
      expect(rows.at(-1)?.lanes.size).toBe(0);
    } finally {
      capacity.close();
    }
  });
});
