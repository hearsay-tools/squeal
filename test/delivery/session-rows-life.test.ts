import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { writeCommitReports } from "../../src/core/commit/store.js";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { expireConsumers } from "../../src/core/delivery/expiry.js";
import { markLeaving } from "../../src/core/delivery/leaving.js";
import { readSlot, slot } from "../../src/core/delivery/slots.js";
import { recordTestCommandDenied } from "../../src/core/delivery/test-command-denied.js";
import { tellUncovered } from "../../src/core/delivery/uncovered.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { mergeHoldMetaKey } from "../../src/core/scheduler/hold-rows.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { recordStopWait } from "../../src/core/slow/stop-wait.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { FEED_LATE_MS } from "../../src/core/status/feed-late.js";
import type { Consumer, HarnessDelivery, RegisterOptions } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { StateSink } from "../../src/core/types/state.js";
import {
  type Store,
  WORKTREE_META_ROWS,
  type WorktreeMetaRow,
  worktreeMetaKey,
} from "../../src/core/types/store.js";
import { CONSUMER_EXPIRY_MS, type HarnessProcess } from "../../src/core/types/store-records.js";
import { check, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus } from "./fakes.js";

/*
 * Row 005-133 (`docs/specifications/005-agent-adoption/research/told-facts.md`):
 * pins the life of all 21 per-session meta rows across unregister, the 12 hour
 * expiry, a fresh registration (after unregister, taking up parked values), and
 * a registration while still registered.
 */

/**
 * The nine rows no end path touches today (`told-facts.md`): seven untouched by
 * both `drop` and the 12 hour expiry, `registered` untouched by the 12 hour
 * expiry (cleared only by `park`), and `registeredLeft` kept by design after
 * `park`. Row 005-135 empties this list.
 */
// biome-ignore lint/suspicious/noExportsInTest: row 005-133 brief names this exported list for row 005-135 to empty.
export const LEFT_AT_END: readonly WorktreeMetaRow[] = [
  "groupTiersTold",
  "commitTold",
  "testCommandDenied",
  "stopWait",
  "registrationOwed",
  "viewMark",
  "registeredLeft",
  "registeredKeys",
  "registered",
];

const T0 = 1_000_000;
const T1 = T0 + 1_000;
const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const C2: Consumer = { worktreeId: WT, sessionId: "s2", agentId: "main" };
const FAST: TestFileRef = { project: "", path: "src/a.test.ts" };
const SLOW: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
const UNIT = check("unit", FAST);
const E2E = check("e2e", SLOW);
const H1: HarnessProcess = { pid: 101, startTime: 10, pidNamespace: "ns1" };
const H2: HarnessProcess = { pid: 202, startTime: 20, pidNamespace: "ns1" };
const HOLD = JSON.stringify({ v: 1, since: 1, revision: 1, paths: ["a.ts"], count: 1 });
const SLOW_POLICY = { slow: { include: ["test/e2e/**"] } };
const GROUP_POLICY = {
  checks: [{ name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" }],
};
const COMMIT_POLICY = {
  checks: [{ name: "ci", runner: "vitest", tests: ["test/**"], at: "commit" }],
};

type Moment = "unregister" | "expire12h" | "registerFresh" | "registerStill";
type Expected =
  | { readonly state: "cleared" }
  | { readonly state: "kept" }
  | { readonly state: "untouched" }
  | { readonly state: "written"; readonly value: unknown };

interface Ctx {
  readonly store: Store;
  readonly sink: StateSink;
  now: number;
  harness: HarnessProcess;
  version: string;
  delivery(): HarnessDelivery;
  rev(path?: string): number;
  setPolicy(policy: object): void;
  setDaemon(alive: boolean): void;
  listWithPass(): void;
}

const roots: string[] = [];
afterEach(() => {
  for (const dir of roots.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function makeCtx(): Ctx {
  const root = mkdtempSync(join(tmpdir(), "squeal-005-133-life-"));
  roots.push(root);
  const store = freshStore();
  store.worktrees.upsert({
    id: WT,
    root,
    commonDir: join(root, ".git"),
    isMain: true,
    registeredAt: 1,
    daemon: null,
  });
  const ctx: Ctx = {
    store,
    sink: createStateSink(store),
    now: T0,
    harness: H1,
    version: "0.1.705",
    delivery: () =>
      createDelivery(store, {
        status: fixedStatus(),
        now: () => ctx.now,
        harnessProcess: () => ctx.harness,
        squealVersion: ctx.version,
      }),
    rev(path = "src/x.ts") {
      const n = store.revisions.append({
        worktreeId: WT,
        createdAt: ctx.now,
        head: null,
        dirty: true,
        trigger: "watch",
        changes: [{ path, oldHash: null, newHash: `h${ctx.now}-${path}` }],
      }).number;
      recordRefinedApplied(store, WT, n);
      return n;
    },
    setPolicy: (policy) => writeFileSync(join(root, "squeal.config.json"), JSON.stringify(policy)),
    setDaemon(alive) {
      store.worktrees.setDaemon(
        WT,
        alive
          ? {
              socketPath: "/run/squeal.sock",
              startedAt: 1,
              heartbeatAt: ctx.now,
              heartbeatIntervalMs: 3_600_000,
              squealVersion: "0.0.0-test",
              token: "live",
            }
          : null,
      );
    },
    listWithPass() {
      setKey(store, "u1", { file: FAST, revision: 1 });
      const res = [result(UNIT, "pass", { key: "u1", revision: 1 })];
      store.results.putMany(res);
      ctx.sink.applyResults(WT, 1, res, { checkpointId: null });
    },
  };
  ctx.setDaemon(true);
  ctx.rev();
  return ctx;
}

function readRowSlot(store: Store, row: WorktreeMetaRow, consumer: Consumer): unknown {
  const key = worktreeMetaKey(row, consumer.worktreeId);
  if (row !== "registeredKeys") return readSlot(store, key, consumer);
  const raw = store.meta.get(key);
  if (raw === null) return undefined;
  const parsed = JSON.parse(raw) as {
    snapshots: Record<string, string>[];
    slots: Record<string, number>;
  };
  const idx = parsed.slots[slot(consumer)];
  return idx === undefined ? undefined : parsed.snapshots[idx];
}

const putClosure = (store: Store, testFile: TestFileRef, paths: readonly string[]) =>
  store.testFiles.put({
    testFile,
    closure: { testFile, paths, complete: true, method: "static imports plus declared inputs" },
    updatedAt: T0,
    updatedBy: WT,
  });

const writeReport = (ctx: Ctx, commit: string) =>
  writeCommitReports(ctx.store.meta, WT, commit, {
    commit,
    revision: 1,
    at: ctx.now,
    tests: { files: 1, failures: 0, notDetermined: 0, running: 0, unknown: 0 },
  });

function seedSlow(ctx: Ctx, policy: object): void {
  ctx.setPolicy(policy);
  setKey(ctx.store, "s1", { file: SLOW, revision: 1 });
  const res = [result(E2E, "pass", { key: "s1", revision: 1 })];
  ctx.store.results.putMany(res);
  ctx.sink.applyResults(WT, 1, res, { checkpointId: null });
}

function queueSlow(ctx: Ctx): void {
  setKey(ctx.store, "s2", { file: SLOW, revision: 2, pending: "queued" });
  ctx.sink.refresh(WT, ctx.rev(), { checkpointId: null });
}

async function seedEdits(ctx: Ctx, late: boolean): Promise<void> {
  ctx.listWithPass();
  await ctx.delivery().register(C1, { atStart: true });
  const r2 = ctx.rev();
  setKey(ctx.store, "u2", { file: FAST, revision: r2, pending: "queued" });
  recordRekeyed(ctx.store, WT, [{ id: testFileId(FAST), open: r2, moved: r2 }], []);
  if (late) {
    ctx.now = T0 + FEED_LATE_MS + 60_000;
    ctx.setDaemon(true);
  }
  const delta = await ctx.delivery().onToolBoundary(C1);
  expect(late ? delta?.editsLate : delta).toBeDefined();
}

const cleared: Expected = { state: "cleared" };
const kept: Expected = { state: "kept" };
const untouched: Expected = { state: "untouched" };
const written = (value: unknown): Expected => ({ state: "written", value });
const reg = (ctx: Ctx, opts: RegisterOptions = { atStart: true }) =>
  ctx.delivery().register(C1, opts);

interface RowLife {
  readonly row: WorktreeMetaRow;
  readonly seed: (ctx: Ctx, moment: Moment) => Promise<unknown>;
  readonly advance?: (ctx: Ctx, moment: Moment) => void;
  readonly registerOptions?: RegisterOptions;
  readonly unregister: Expected;
  readonly expire12h: Expected;
  readonly registerFresh: Expected;
  readonly registerStill: Expected;
}

const ROWS: readonly RowLife[] = [
  {
    row: "livenessTold",
    seed: (c) => {
      c.setDaemon(false);
      return reg(c);
    },
    advance: (c) => c.setDaemon(true),
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written({ state: "validating", notes: [] }),
    registerStill: written({ state: "validating", notes: [] }),
  },
  {
    row: "revisionTold",
    seed: (c) => reg(c),
    advance: (c) => void c.rev(),
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written(2),
    registerStill: written(2),
  },
  {
    row: "slowTierTold",
    seed: (c) => {
      seedSlow(c, SLOW_POLICY);
      return reg(c);
    },
    advance: queueSlow,
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written("[1,0,1,0,null,null]"),
    registerStill: written("[1,0,1,0,null,null]"),
  },
  {
    row: "groupTiersTold",
    seed: (c) => {
      seedSlow(c, GROUP_POLICY);
      return reg(c);
    },
    advance: queueSlow,
    unregister: untouched,
    expire12h: untouched,
    registerFresh: written('[["e2e","waiting"]]'),
    registerStill: written('[["e2e","waiting"]]'),
  },
  {
    row: "commitTold",
    seed: (c) => {
      c.setPolicy(COMMIT_POLICY);
      writeReport(c, "aaa1111");
      return reg(c);
    },
    advance: (c) => writeReport(c, "bbb2222"),
    unregister: untouched,
    expire12h: untouched,
    registerFresh: written("bbb2222"),
    registerStill: written("bbb2222"),
  },
  {
    row: "countsOwed",
    seed: (c) => reg(c),
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written(true),
    registerStill: written(true),
  },
  {
    row: "holdTold",
    seed: (c) => {
      c.store.meta.set(mergeHoldMetaKey(WT), HOLD);
      return reg(c);
    },
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written([{ id: "merge", ended: { cause: "merge" } }]),
    registerStill: written([{ id: "merge", ended: { cause: "merge" } }]),
  },
  {
    row: "edits",
    seed: (c) => seedEdits(c, false),
    advance: (c) => void c.rev(),
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written({ since: 1, said: true }),
    registerStill: kept,
  },
  {
    row: "editsLate",
    seed: (c) => seedEdits(c, true),
    advance: (c, m) => {
      if (m !== "registerStill") return;
      const fail = [result(UNIT, "fail", { key: "u2", revision: 2 })];
      c.store.results.putMany(fail);
      c.sink.applyResults(WT, 2, fail, { checkpointId: null });
    },
    unregister: cleared,
    expire12h: cleared,
    registerFresh: untouched,
    registerStill: written({ ended: 2 }),
  },
  {
    row: "viewMark",
    seed: (c) => {
      c.listWithPass();
      return reg(c);
    },
    advance: (c) => {
      c.now = T1;
      c.setDaemon(true);
    },
    unregister: untouched,
    expire12h: untouched,
    registerFresh: written({ mark: 1, at: T1 }),
    registerStill: written({ mark: 1, at: T1 }),
  },
  {
    row: "turn",
    seed: async (c) => {
      await reg(c, { atStart: true, inTurn: true });
      await c.delivery().endTurn(C1);
    },
    registerOptions: { atStart: true, inTurn: true },
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written({ turn: "in-turn" }),
    registerStill: written({ turn: "in-turn" }),
  },
  {
    row: "leaving",
    seed: async (c) => {
      await reg(c);
      c.store.transaction(() => markLeaving(c.store, C1, T0));
    },
    unregister: cleared,
    expire12h: cleared,
    registerFresh: cleared,
    registerStill: cleared,
  },
  {
    row: "uncoveredTold",
    seed: async (c) => {
      c.listWithPass();
      putClosure(c.store, FAST, ["src/a.ts"]);
      await reg(c);
      c.rev("src/orphan.ts");
      expect(tellUncovered(c.store, C1, () => true)).toEqual(["src/orphan.ts"]);
    },
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written(["src/orphan.ts"]),
    registerStill: kept,
  },
  {
    row: "testCommandDenied",
    seed: async (c) => {
      await reg(c);
      c.store.transaction(() => recordTestCommandDenied(c.store, C1, 1));
    },
    unregister: untouched,
    expire12h: untouched,
    registerFresh: untouched,
    registerStill: untouched,
  },
  {
    row: "stopWait",
    seed: async (c) => {
      await reg(c);
      recordStopWait(c.store, C1, "claude-code", "0.1.705");
    },
    unregister: untouched,
    expire12h: untouched,
    registerFresh: cleared,
    registerStill: cleared,
  },
  {
    row: "registrationOwed",
    seed: (c) => reg(c, { atStart: true, owesText: { primer: true } }),
    registerOptions: { atStart: true, owesText: { primer: false } },
    unregister: untouched,
    expire12h: untouched,
    registerFresh: written({ primer: false }),
    registerStill: written({ primer: false }),
  },
  {
    row: "harnessProcess",
    seed: (c) => reg(c),
    advance: (c) => {
      c.harness = H2;
    },
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written(H2),
    registerStill: written(H2),
  },
  {
    row: "consumerVersion",
    seed: (c) => reg(c),
    advance: (c) => {
      c.version = "0.1.706";
    },
    unregister: cleared,
    expire12h: cleared,
    registerFresh: written("0.1.706"),
    registerStill: written("0.1.706"),
  },
  {
    row: "registered",
    seed: (c) => reg(c),
    advance: (c) => void c.rev(),
    unregister: cleared,
    expire12h: untouched,
    registerFresh: written({ since: 1, gaps: [[1, 2]] }),
    registerStill: kept,
  },
  {
    row: "registeredLeft",
    seed: async (c, m) => {
      await reg(c);
      if (m === "expire12h") {
        await c.delivery().unregister(C1);
        await c.delivery().register(C2, { atStart: true });
      }
    },
    unregister: written({ since: 1, gaps: [], leftAt: 1, leftTime: T0, editsSince: 1 }),
    expire12h: untouched,
    registerFresh: cleared,
    registerStill: untouched,
  },
  {
    row: "registeredKeys",
    seed: (c) => {
      setKey(c.store, "k1", { file: FAST, revision: 1 });
      return reg(c);
    },
    advance: (c) => setKey(c.store, "k2", { file: FAST, revision: 2 }),
    unregister: untouched,
    expire12h: untouched,
    registerFresh: written({ [testFileId(FAST)]: "k1" }),
    registerStill: untouched,
  },
];

describe("life of the 21 per-session meta rows today (row 005-133)", () => {
  it("covers all 21 rows and names the 9 rows no end path touches", () => {
    expect(ROWS).toHaveLength(21);
    expect(new Set(ROWS.map((r) => r.row)).size).toBe(21);
    expect(LEFT_AT_END).toHaveLength(9);
  });

  describe.each(ROWS)("$row", (entry) => {
    it.each(["unregister", "expire12h", "registerFresh", "registerStill"] as const)(
      "%s",
      async (moment) => {
        const ctx = makeCtx();
        await entry.seed(ctx, moment);
        if (moment === "registerFresh") await ctx.delivery().unregister(C1);
        if (moment === "registerFresh" || moment === "registerStill") {
          entry.advance?.(ctx, moment);
        }
        const key = worktreeMetaKey(entry.row, WT);
        const before = readRowSlot(ctx.store, entry.row, C1);
        const rawBefore = ctx.store.meta.get(key);
        const presentBefore =
          entry.row !== "registeredLeft" &&
          (moment !== "registerFresh" || entry.unregister.state === "untouched");
        if (presentBefore) expect(before).toBeDefined();

        if (moment === "unregister") await ctx.delivery().unregister(C1);
        else if (moment === "expire12h") {
          expireConsumers(ctx.store, ctx.now + CONSUMER_EXPIRY_MS + 1);
        } else await ctx.delivery().register(C1, entry.registerOptions ?? { atStart: true });

        const expected = entry[moment];
        const after = readRowSlot(ctx.store, entry.row, C1);
        if (expected.state === "cleared") expect(after).toBeUndefined();
        else if (expected.state === "written") expect(after).toEqual(expected.value);
        else if (expected.state === "kept") expect(after).toEqual(before);
        else {
          expect(after).toEqual(before);
          expect(ctx.store.meta.get(key)).toBe(rawBefore);
        }
      },
    );
  });

  it("leaves the session slot in no worktree meta row after unregister except LEFT_AT_END and registeredLeft", async () => {
    const ctx = makeCtx();
    ctx.setPolicy({ ...SLOW_POLICY, ...GROUP_POLICY });
    setKey(ctx.store, "u1", { file: FAST, revision: 1 });
    setKey(ctx.store, "s1", { file: SLOW, revision: 1 });
    putClosure(ctx.store, FAST, ["src/a.ts"]);
    putClosure(ctx.store, SLOW, []);
    const res = [
      result(UNIT, "pass", { key: "u1", revision: 1 }),
      result(E2E, "pass", { key: "s1", revision: 1 }),
    ];
    ctx.store.results.putMany(res);
    ctx.sink.applyResults(WT, 1, res, { checkpointId: null });
    ctx.store.meta.set(mergeHoldMetaKey(WT), HOLD);
    writeReport(ctx, "aaa1111");
    await reg(ctx, { atStart: true, inTurn: true, owesText: { primer: true } });
    const r2 = ctx.rev("src/orphan.ts");
    setKey(ctx.store, "u2", { file: FAST, revision: r2, pending: "queued" });
    recordRekeyed(ctx.store, WT, [{ id: testFileId(FAST), open: r2, moved: r2 }], []);
    ctx.now = T0 + FEED_LATE_MS + 60_000;
    ctx.setDaemon(true);
    await ctx.delivery().onToolBoundary(C1);
    tellUncovered(ctx.store, C1, () => true);
    recordStopWait(ctx.store, C1, "claude-code", "0.1.705");
    ctx.store.transaction(() => {
      markLeaving(ctx.store, C1, ctx.now);
      recordTestCommandDenied(ctx.store, C1, r2);
    });

    await ctx.delivery().unregister(C1);

    const name = slot(C1);
    const jsonName = JSON.stringify(name);
    const allowed = new Set<WorktreeMetaRow>([...LEFT_AT_END, "registeredLeft"]);
    const stray = (Object.keys(WORKTREE_META_ROWS) as WorktreeMetaRow[]).filter((row) => {
      const raw = ctx.store.meta.get(worktreeMetaKey(row, WT));
      return raw !== null && (raw.includes(name) || raw.includes(jsonName)) && !allowed.has(row);
    });
    expect(stray).toEqual([]);
  });
});
