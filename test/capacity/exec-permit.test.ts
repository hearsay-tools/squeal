import { createHash } from "node:crypto";
import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { afterEach, beforeEach, describe, expect, test } from "vitest";
import type { TreeCpu } from "../../src/core/capacity/cores.js";
import {
  acquireExecPermit,
  EXEC_GATE_FILE,
  EXEC_PERMIT_WAIT_MS,
  type ExecPermit,
  type ExecPermitOptions,
  type ExecPermitResult,
  type ExecPermitWait,
  initialExecCores,
} from "../../src/core/capacity/exec-permit.js";
import { execMarkId, readMarks, writeMark } from "../../src/core/capacity/marks.js";
import { createPermitPool, type PermitPool, poolPermitFile } from "../../src/core/capacity/pool.js";
import { heldPoolPermits } from "../../src/core/capacity/pool-holders.js";
import { takePermit } from "../../src/core/slow/slot.js";

/*
 * Spec 030 D5 (row 030-01): a local `squeal exec` or `squeal hold` takes 1
 * permit of the host pool with a mark of its own, assumes half the slots'
 * cores until its tree is measured, waits a bounded time, and is refused
 * naming what holds the pool. Waits here are milliseconds, not 120 s.
 */

let root: string;
let dir: string;
const permits: ExecPermit[] = [];
const pools: PermitPool[] = [];

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "squeal-exec-permit-test-"));
  dir = join(root, "squeal-uid");
});

afterEach(() => {
  for (const permit of permits.splice(0)) permit.release();
  for (const pool of pools.splice(0)) pool.close();
  rmSync(root, { recursive: true, force: true });
});

/** A tree whose next read gives `cores`; `null`, unmeasured, until the test sets it. */
function fakeTree(): TreeCpu & { cores: number | null } {
  return {
    cores: null,
    read() {
      return this.cores;
    },
    reset() {},
  };
}

function options(token: string, overrides: Partial<ExecPermitOptions> = {}): ExecPermitOptions {
  return {
    dir,
    token,
    worktreeId: "wt-exec",
    command: `vitest run ${token}`,
    hostSlots: 8,
    cores: null,
    waitMs: 300,
    pollMs: 10,
    refreshMs: 60_000,
    ...overrides,
  };
}

function granted(result: ExecPermitResult): ExecPermit {
  if (result.kind !== "granted") throw new Error(`refused: ${JSON.stringify(result)}`);
  permits.push(result.permit);
  return result.permit;
}

function markFiles(): string[] {
  return readdirSync(dir)
    .filter((name) => name.startsWith("pool.mark."))
    .sort();
}

function markBody(name: string): Record<string, unknown> {
  return JSON.parse(readFileSync(join(dir, name), "utf8")) as Record<string, unknown>;
}

const hash16 = (text: string) => createHash("sha256").update(text).digest("hex").slice(0, 16);

test("the built-in wait is 120 s and the initial cores half the slots, at least 1", () => {
  expect(EXEC_PERMIT_WAIT_MS).toBe(120_000);
  expect([1, 2, 3, 8, 15].map(initialExecCores)).toEqual([1, 1, 1, 4, 7]);
});

describe("the exec mark", () => {
  test("is its own file beside its worktree daemon's, which it leaves untouched", async () => {
    const pool = createPermitPool({
      dir,
      owner: { pid: process.pid, worktreeId: "wt-exec" },
      hostSlots: 8,
      cores: null,
    });
    pools.push(pool);
    expect(pool.acquire(1)?.grant).toBe(1);
    const daemonFile = `pool.mark.${hash16("wt-exec")}`;
    const before = readFileSync(join(dir, daemonFile), "utf8");

    const permit = granted(await acquireExecPermit(options("tok-1")));

    expect(readFileSync(join(dir, daemonFile), "utf8")).toBe(before);
    expect(markFiles()).toEqual([`pool.mark.exec.${hash16("tok-1")}`, daemonFile].sort());
    expect(markBody(`pool.mark.exec.${hash16("tok-1")}`)).toEqual({
      v: 1,
      id: execMarkId("tok-1"),
      want: 1,
      grant: 1,
      since: null,
      project: null,
      cores: 4,
      background: 0,
      kind: "exec",
      pid: process.pid,
      permitIndex: permit.permitIndex,
      worktreeId: "wt-exec",
      command: "vitest run tok-1",
    });
    // The daemon took pool.0.lock, so the command took the next one.
    expect(permit.permitIndex).toBe(1);
    // Its worktree's daemon reads the command's mark as another holder.
    expect(readMarks(dir, "wt-exec", Date.now())).toEqual([
      expect.objectContaining({ id: execMarkId("tok-1"), grant: 1, cores: 4 }),
    ]);
  });

  test("release clears the mark and returns the permit, once", async () => {
    const permit = granted(await acquireExecPermit(options("tok-1")));
    permit.release();
    permit.release();
    expect(markFiles()).toEqual([]);
    const db = takePermit(join(dir, poolPermitFile(permit.permitIndex)), {
      pid: process.pid,
      worktreeId: "other",
    });
    expect(db).not.toBeNull();
    db?.close();
  });

  test("the measured tree replaces the initial cores at the next refresh", async () => {
    const tree = fakeTree();
    const permit = granted(await acquireExecPermit(options("tok-1", { cores: tree })));
    const file = `pool.mark.exec.${hash16("tok-1")}`;
    expect(permit.cores).toBe(4);
    permit.refresh();
    // No sample yet: the assumption stays.
    expect(markBody(file).cores).toBe(4);
    tree.cores = 0.5;
    permit.refresh();
    expect(permit.cores).toBe(0.5);
    expect(markBody(file).cores).toBe(0.5);
    // A later unreadable window keeps the last measurement.
    tree.cores = null;
    permit.refresh();
    expect(markBody(file).cores).toBe(0.5);
  });

  test("the refresh timer rewrites the mark with the measured cores", async () => {
    const tree = fakeTree();
    tree.cores = 1.25;
    granted(await acquireExecPermit(options("tok-1", { cores: tree, refreshMs: 10 })));
    const file = `pool.mark.exec.${hash16("tok-1")}`;
    const deadline = Date.now() + 5_000;
    while (markBody(file).cores !== 1.25 && Date.now() < deadline) await delay(10);
    expect(markBody(file).cores).toBe(1.25);
  });
});

describe("burst control", () => {
  test("8 starts at once on 8 slots: the initial cores admit 2, the rest wait and time out", async () => {
    const results = await Promise.all(
      Array.from({ length: 8 }, (_, i) => acquireExecPermit(options(`tok-${i}`))),
    );
    const admitted = results.filter((r) => r.kind === "granted");
    for (const r of admitted) permits.push(r.permit);
    expect(admitted).toHaveLength(2);
    const refused = results.filter((r) => r.kind === "refused");
    expect(refused).toHaveLength(6);
    for (const r of refused) {
      expect(r).toMatchObject({ reason: "timeout", markedCores: 8, hostSlots: 8 });
      expect(r.blockers.map((b) => b.exec?.permitIndex).sort()).toEqual([0, 1]);
    }
    // The refused cleared their waiter marks.
    expect(markFiles()).toHaveLength(2);
  });

  test("a measured holder lets the next start in; the gate is strict, with no grants bypass", async () => {
    const tree = fakeTree();
    const first = granted(await acquireExecPermit(options("tok-1", { hostSlots: 4, cores: tree })));
    granted(await acquireExecPermit(options("tok-2", { hostSlots: 4 })));
    // 2 + 2 assumed cores on 4 slots, 2 grants: no third.
    const third = await acquireExecPermit(options("tok-3", { hostSlots: 4, waitMs: 50 }));
    expect(third).toMatchObject({ kind: "refused", reason: "timeout", markedCores: 4 });
    tree.cores = 0.2;
    first.refresh();
    granted(await acquireExecPermit(options("tok-3", { hostSlots: 4 })));
  });

  test("a start waits while another holds the gate lock", async () => {
    preparePool();
    const gate = takePermit(join(dir, EXEC_GATE_FILE), { pid: process.pid, worktreeId: "x" });
    expect(gate).not.toBeNull();
    const refused = await acquireExecPermit(options("tok-1", { waitMs: 50 }));
    expect(refused).toMatchObject({ kind: "refused", reason: "timeout" });
    gate?.close();
    granted(await acquireExecPermit(options("tok-1")));
  }, 10_000);
});

describe("waiting", () => {
  test("a waiter is marked, reported at once, and refused at its deadline naming the holders", async () => {
    granted(await acquireExecPermit(options("holder", { hostSlots: 2 })));
    granted(await acquireExecPermit(options("holder-2", { hostSlots: 2 })));
    const statuses: ExecPermitWait[] = [];
    let waiterMark: unknown = null;
    const result = await acquireExecPermit(
      options("waiter", {
        hostSlots: 2,
        waitMs: 100,
        onWait: (status) => {
          statuses.push(status);
          waiterMark = markBody(`pool.mark.exec.${hash16("waiter")}`);
        },
      }),
    );
    expect(statuses).toHaveLength(1);
    expect(statuses[0]).toMatchObject({ markedCores: 2, hostSlots: 2, waitMs: 100 });
    expect(waiterMark).toMatchObject({ want: 1, grant: 0, cores: 0, background: 0 });
    expect((waiterMark as { since: unknown }).since).toEqual(expect.any(Number));
    expect(result).toMatchObject({ kind: "refused", reason: "timeout", markedCores: 2 });
    if (result.kind !== "refused") return;
    expect(result.waitedMs).toBeGreaterThanOrEqual(100);
    expect(result.blockers.map((b) => b.exec?.command).sort()).toEqual([
      "vitest run holder",
      "vitest run holder-2",
    ]);
    expect(existsSync(join(dir, `pool.mark.exec.${hash16("waiter")}`))).toBe(false);
  });

  test("the status repeats at most every statusEveryMs", async () => {
    granted(await acquireExecPermit(options("holder", { hostSlots: 1 })));
    // The waiter's own clock, 5 ms further at each look: on a busy machine one real wait of
    // 10 ms can outlast the whole 200.
    const from = Date.now();
    let looks = 0;
    const told: number[] = [];
    const now = () => from + 5 * looks++;
    const onWait = (status: ExecPermitWait) => told.push(status.waitedMs);
    await acquireExecPermit(
      options("waiter", { hostSlots: 1, waitMs: 200, statusEveryMs: 60, onWait, now }),
    );
    expect(told.length).toBeGreaterThanOrEqual(2);
    expect(told.length).toBeLessThanOrEqual(4);
    const gaps = told.slice(1).map((at, i) => at - (told[i] ?? at));
    expect(Math.min(...gaps)).toBeGreaterThanOrEqual(60);
  });

  test("a daemon yields its fair share to a waiting command", async () => {
    const pool = createPermitPool({
      dir,
      owner: { pid: process.pid, worktreeId: "daemon" },
      hostSlots: 2,
      cores: null,
    });
    pools.push(pool);
    const lease = pool.acquire(2);
    expect(lease?.grant).toBe(2);
    let waiting!: () => void;
    const marked = new Promise<void>((resolve) => {
      waiting = resolve;
    });
    const pending = acquireExecPermit(
      options("tok-1", { hostSlots: 2, waitMs: 5_000, onWait: () => waiting() }),
    );
    await marked;
    lease?.release();
    // The daemon's next look leaves the older waiter its share.
    expect(pool.acquire(2)?.grant).toBe(1);
    expect(granted(await pending).permitIndex).toBeGreaterThanOrEqual(0);
  });

  test("the oldest waiting command takes the next permit", async () => {
    const first = granted(await acquireExecPermit(options("a", { hostSlots: 4 })));
    granted(await acquireExecPermit(options("b", { hostSlots: 4 })));
    const younger = new AbortController();
    let olderWaits!: () => void;
    const olderMarked = new Promise<void>((resolve) => {
      olderWaits = resolve;
    });
    const older = acquireExecPermit(
      options("older", {
        hostSlots: 4,
        waitMs: 5_000,
        now: () => Date.now() - 10_000,
        onWait: () => olderWaits(),
      }),
    );
    await olderMarked;
    const youngerResult = acquireExecPermit(
      options("younger", { hostSlots: 4, waitMs: 5_000, signal: younger.signal }),
    );
    await delay(30);
    first.release();
    granted(await older);
    younger.abort();
    expect(await youngerResult).toMatchObject({ kind: "refused", reason: "aborted" });
    expect(existsSync(join(dir, `pool.mark.exec.${hash16("younger")}`))).toBe(false);
  });
  test("timeout names a held pool lock holder after its mark expired (review 0.1.775 B2)", async () => {
    const pool = createPermitPool({
      dir,
      owner: { pid: process.pid, worktreeId: "stopped-daemon" },
      hostSlots: 1,
      cores: null,
      refreshMs: 60_000,
    });
    pools.push(pool);
    const lease = pool.acquire(1);
    expect(lease?.grant).toBe(1);
    const daemonMark = join(dir, `pool.mark.${hash16("stopped-daemon")}`);
    const old = new Date(Date.now() - 60_000);
    utimesSync(daemonMark, old, old);

    const result = await acquireExecPermit(options("waiter", { hostSlots: 1, waitMs: 30 }));
    expect(result).toMatchObject({ kind: "refused", reason: "timeout", markedCores: 0 });
    if (result.kind !== "refused") return;
    expect(result.blockers).toEqual([
      {
        id: "stopped-daemon",
        grant: 1,
        lock: {
          file: "pool.0.lock",
          permitIndex: 0,
          pid: process.pid,
          worktreeId: "stopped-daemon",
          since: expect.any(Number),
        },
      },
    ]);
    expect(existsSync(join(dir, `pool.mark.exec.${hash16("waiter")}`))).toBe(false);
  });

  test("timeout does not report a free permit file's historical last holder", async () => {
    const pool = createPermitPool({
      dir,
      owner: { pid: process.pid, worktreeId: "released-daemon" },
      hostSlots: 2,
      cores: null,
    });
    pools.push(pool);
    pool.acquire(1)?.release();
    // Permit 0 is now free on disk, still carrying `released-daemon` in its holder table.
    writeMark(dir, { id: "busy-daemon", want: 2, grant: 2, since: null, cores: 2, background: 0 });

    const result = await acquireExecPermit(options("waiter", { hostSlots: 2, waitMs: 30 }));
    expect(result).toMatchObject({ kind: "refused", reason: "timeout", markedCores: 2 });
    if (result.kind !== "refused") return;
    expect(result.blockers.map((b) => b.id)).toEqual(["busy-daemon"]);
  });

  test("timeout reports an unknown holder when a locked permit lacks a readable holder row", async () => {
    preparePool();
    const lockPath = join(dir, poolPermitFile(0));
    const db = new DatabaseSync(lockPath);
    try {
      db.exec("PRAGMA busy_timeout = 0");
      db.exec("PRAGMA locking_mode = EXCLUSIVE");
      db.exec("BEGIN EXCLUSIVE");
      db.exec("DROP TABLE IF EXISTS holder");
      db.exec("COMMIT");

      const result = await acquireExecPermit(options("waiter", { hostSlots: 1, waitMs: 30 }));
      expect(result).toMatchObject({ kind: "refused", reason: "timeout" });
      if (result.kind !== "refused") return;
      expect(result.blockers).toEqual([
        {
          id: "unknown:pool.0.lock",
          grant: 1,
          lock: { file: "pool.0.lock", permitIndex: 0, unknown: true },
        },
      ]);
    } finally {
      db.close();
    }
  });

  test("heldPoolPermits flags a corrupted non-SQLite lock file as unknown", () => {
    preparePool();
    writeFileSync(join(dir, poolPermitFile(0)), "not a sqlite database");
    expect(heldPoolPermits(dir, 1)).toEqual([
      { permitIndex: 0, file: "pool.0.lock", record: { kind: "unreadable" }, unknown: true },
    ]);
  });
});

describe("abort", () => {
  test("an abort after the grant releases the permit and the mark", async () => {
    const controller = new AbortController();
    const permit = granted(
      await acquireExecPermit(options("tok-1", { signal: controller.signal })),
    );
    controller.abort();
    expect(markFiles()).toEqual([]);
    const db = takePermit(join(dir, poolPermitFile(permit.permitIndex)), {
      pid: process.pid,
      worktreeId: "other",
    });
    expect(db).not.toBeNull();
    db?.close();
  });

  test("an aborted signal takes nothing", async () => {
    const controller = new AbortController();
    controller.abort();
    const result = await acquireExecPermit(options("tok-1", { signal: controller.signal }));
    expect(result).toMatchObject({ kind: "refused", reason: "aborted" });
    expect(markFiles()).toEqual([]);
  });
});

function preparePool(): void {
  // The first start prepares the directory; a gate lock needs it first.
  const pool = createPermitPool({ dir, owner: { pid: process.pid, worktreeId: "p" }, cores: null });
  pool.acquire(1)?.release();
  pool.close();
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
