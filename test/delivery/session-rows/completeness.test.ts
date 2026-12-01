import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { writeCommitReports } from "../../../src/core/commit/store.js";
import { createDelivery } from "../../../src/core/delivery/delivery.js";
import { expireConsumers } from "../../../src/core/delivery/expiry.js";
import { markLeaving } from "../../../src/core/delivery/leaving.js";
import { registration } from "../../../src/core/delivery/registered.js";
import { SESSION_ROWS } from "../../../src/core/delivery/session-rows/list.js";
import { slot } from "../../../src/core/delivery/slots.js";
import { recordTestCommandDenied } from "../../../src/core/delivery/test-command-denied.js";
import { tellUncovered } from "../../../src/core/delivery/uncovered.js";
import { testFileId } from "../../../src/core/keys/reverse-index.js";
import { mergeHoldMetaKey } from "../../../src/core/scheduler/hold-rows.js";
import { recordRefinedApplied } from "../../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../../src/core/scheduler/rekeyed-record.js";
import { recordStopWait } from "../../../src/core/slow/stop-wait.js";
import { registeredKeysMetaKey } from "../../../src/core/state/before-edits.js";
import { createStateSink } from "../../../src/core/state/sink.js";
import { FEED_LATE_MS } from "../../../src/core/status/feed-late.js";
import { ensureBirthMarks } from "../../../src/core/store/state-born.js";
import type { Consumer, HarnessDelivery } from "../../../src/core/types/delivery.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import {
  type SessionRowName,
  type Store,
  WORKTREE_META_ROWS,
  type WorktreeMetaRow,
  worktreeMetaKey,
} from "../../../src/core/types/store.js";
import { CONSUMER_EXPIRY_MS, type HarnessProcess } from "../../../src/core/types/store-records.js";
import { check, freshStore, result, setKey, WT } from "../../state/helpers.js";
import { fixedStatus } from "../fakes.js";

/*
 * Row 005-138 (`docs/specifications/005-agent-adoption/research/told-facts.md`):
 * completeness of session-end cleanup across every `WORKTREE_META_ROWS` prefix
 * at arbitrary JSON depth, plus a source scan pinning every file under `src/`
 * that imports `slot` from `slots.ts` or builds a `<sessionId>\n<agentId>` name.
 */

const T0 = 1_000_000;
const C1: Consumer = { worktreeId: WT, sessionId: "session-one", agentId: "main" };
const C2: Consumer = { worktreeId: WT, sessionId: "session-two", agentId: "main" };
const C3: Consumer = { worktreeId: WT, sessionId: "session-unlisted", agentId: "main" };
const FAST: TestFileRef = { project: "", path: "src/a.test.ts" };
const SLOW: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
const UNIT = check("unit", FAST);
const E2E = check("e2e", SLOW);
const H1: HarnessProcess = { pid: 101, startTime: 10, pidNamespace: "ns1" };
const H2: HarnessProcess = { pid: 202, startTime: 20, pidNamespace: "ns1" };
const HOLD = JSON.stringify({ v: 1, since: 1, revision: 1, paths: ["a.ts"], count: 1 });
const SLOW_POLICY = { slow: { include: ["test/e2e/**"] } };
const CHECKS_POLICY = {
  checks: [
    { name: "unit", runner: "vitest", tests: ["src/**"], at: "edit" },
    { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" },
  ],
};
const SRC = join(import.meta.dirname, "../../../src");

const tempDirs: string[] = [];
afterEach(() => {
  for (const dir of tempDirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** Recursively checks whether `needle` appears anywhere inside a parsed JSON value or raw text. */
function containsAtAnyDepth(raw: string, needle: string): boolean {
  if (raw.includes(needle) || raw.includes(JSON.stringify(needle))) return true;
  try {
    const visit = (value: unknown): boolean => {
      if (typeof value === "string") return value.includes(needle);
      if (Array.isArray(value)) return value.some(visit);
      if (value !== null && typeof value === "object") {
        return Object.entries(value).some(([k, v]) => k.includes(needle) || visit(v));
      }
      return false;
    };
    return visit(JSON.parse(raw));
  } catch {
    return false;
  }
}

/** Every `WORKTREE_META_ROWS` key whose stored value mentions `consumer`'s slot name at any depth. */
function rowsHoldingSlot(store: Store, consumer: Consumer): WorktreeMetaRow[] {
  const needle = slot(consumer);
  const found: WorktreeMetaRow[] = [];
  for (const row of Object.keys(WORKTREE_META_ROWS) as WorktreeMetaRow[]) {
    const raw = store.meta.get(worktreeMetaKey(row, consumer.worktreeId));
    if (raw !== null && containsAtAnyDepth(raw, needle)) found.push(row);
  }
  return found.sort();
}

interface Seeded {
  readonly store: Store;
  now: number;
  delivery(harness?: HarnessProcess, version?: string): HarnessDelivery;
  setDaemon(): void;
  rev(path?: string): number;
}

/**
 * Seeds C1 and C2 with values in every active session row through public paths,
 * and C3 with `countsOwed` (unlisted registration) so all 20 active session rows
 * are populated before an end runs.
 */
async function seedAllRows(): Promise<Seeded> {
  const root = mkdtempSync(join(tmpdir(), "squeal-005-138-complete-"));
  tempDirs.push(root);
  const store = freshStore();
  ensureBirthMarks(store);
  store.worktrees.upsert({
    id: WT,
    root,
    commonDir: join(root, ".git"),
    isMain: true,
    registeredAt: 1,
    daemon: null,
  });
  const sink = createStateSink(store);
  const ctx: Seeded = {
    store,
    now: T0,
    delivery: (harness = H1, version = "0.1.715") =>
      createDelivery(store, {
        status: fixedStatus(),
        now: () => ctx.now,
        harnessProcess: () => harness,
        squealVersion: version,
      }),
    setDaemon() {
      store.worktrees.setDaemon(WT, {
        socketPath: "/run/squeal.sock",
        startedAt: 1,
        heartbeatAt: ctx.now,
        heartbeatIntervalMs: 3_600_000,
        squealVersion: "0.0.0-test",
        token: "live",
      });
    },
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
  };
  const setPolicy = (policy: object) =>
    writeFileSync(join(root, "squeal.config.json"), JSON.stringify(policy));

  ctx.setDaemon();
  ctx.rev();
  // Unlisted registration seeds `countsOwed` for C3 (mutually exclusive with listed tier rows).
  await ctx.delivery(H1, "0.1.715").register(C3, { atStart: true, owesText: { primer: true } });

  setPolicy(SLOW_POLICY);
  setKey(store, "u1", { file: FAST });
  setKey(store, "s1", { file: SLOW });
  store.testFiles.put({
    testFile: FAST,
    closure: {
      testFile: FAST,
      paths: ["src/a.ts"],
      complete: true,
      method: "static imports plus declared inputs",
    },
    updatedAt: T0,
    updatedBy: WT,
  });
  store.testFiles.put({
    testFile: SLOW,
    closure: {
      testFile: SLOW,
      paths: [],
      complete: true,
      method: "static imports plus declared inputs",
    },
    updatedAt: T0,
    updatedBy: WT,
  });
  const res = [
    result(UNIT, "pass", { key: "u1", revision: 1 }),
    result(E2E, "pass", { key: "s1", revision: 1 }),
  ];
  store.results.putMany(res);
  sink.applyResults(WT, 1, res, { checkpointId: null });
  store.meta.set(mergeHoldMetaKey(WT), HOLD);
  writeCommitReports(store.meta, WT, "aaa1111", {
    commit: "aaa1111",
    revision: 1,
    at: T0,
    tests: { files: 2, failures: 0, notDetermined: 0, running: 0, unknown: 0 },
  });

  await ctx.delivery(H1, "0.1.715").register(C1, {
    atStart: true,
    inTurn: true,
    owesText: { primer: true },
  });
  await ctx.delivery(H2, "0.1.715").register(C2, {
    atStart: true,
    inTurn: true,
    owesText: { primer: true },
  });

  // Switch to `checks` policy (with an `edit` group) and lift the merge hold so a boundary
  // writes `groupTiersTold`, `commitTold`, `edits`, and `editsLate` while keeping `slowTierTold`.
  setPolicy(CHECKS_POLICY);
  store.meta.delete(mergeHoldMetaKey(WT));
  const r2 = ctx.rev("src/orphan.ts");
  setKey(store, "u2", { file: FAST, pending: "queued" });
  recordRekeyed(store, WT, [{ id: testFileId(FAST), open: r2, moved: r2 }], []);
  ctx.now = T0 + FEED_LATE_MS + 60_000;
  ctx.setDaemon();
  await ctx.delivery(H1, "0.1.715").onToolBoundary(C1);
  await ctx.delivery(H2, "0.1.715").onToolBoundary(C2);
  // Restore a hold so `holdTold` stays populated for C1 and C2.
  store.meta.set(mergeHoldMetaKey(WT), HOLD);
  await ctx.delivery(H1, "0.1.715").onToolBoundary(C1);
  await ctx.delivery(H2, "0.1.715").onToolBoundary(C2);

  for (const c of [C1, C2]) {
    expect(tellUncovered(store, c, () => true)).toEqual(["src/orphan.ts"]);
    recordStopWait(store, c, "claude-code", "0.1.715");
    store.transaction(() => {
      markLeaving(store, c, ctx.now);
      recordTestCommandDenied(store, c, r2);
    });
  }

  // Confirm all 20 active session rows are populated across C1 and C3 before any end runs.
  const activeNames = SESSION_ROWS.map((r) => r.name).filter((n) => n !== "registeredLeft");
  const seededNames = new Set([...rowsHoldingSlot(store, C1), ...rowsHoldingSlot(store, C3)]);
  expect([...seededNames].sort()).toEqual([...activeNames].sort());

  return ctx;
}

describe("end-of-session completeness across every worktree meta row (row 005-138)", () => {
  it("after unregister, the ended session's slot appears only in park rows (registeredKeys, registeredLeft)", async () => {
    const ctx = await seedAllRows();
    const c2Before = rowsHoldingSlot(ctx.store, C2);

    await ctx.delivery().unregister(C1);
    await ctx.delivery().unregister(C3);

    const dropParked = SESSION_ROWS.filter(
      (r) => "park" in r.end && (r.end.park === "itself" || r.end.park === "kept-beside"),
    )
      .map((r) => r.name)
      .sort();
    expect(dropParked).toEqual(["registeredKeys", "registeredLeft"]);
    expect(rowsHoldingSlot(ctx.store, C1)).toEqual(dropParked);
    expect(rowsHoldingSlot(ctx.store, C3)).toEqual(dropParked);
    expect(rowsHoldingSlot(ctx.store, C2)).toEqual(c2Before);
  });

  it("after 12-hour expiry, the expired session's slot appears only in registered", async () => {
    const ctx = await seedAllRows();
    const expireAt = ctx.now + CONSUMER_EXPIRY_MS + 1;
    // Keep C2 alive by touching it shortly before C1 and C3 expire.
    ctx.now = expireAt - 1_000;
    ctx.setDaemon();
    await ctx.delivery(H2, "0.1.715").onToolBoundary(C2);
    const c2Before = rowsHoldingSlot(ctx.store, C2);

    const gone = expireConsumers(ctx.store, expireAt);
    expect(gone).toEqual([C1, C3]);

    expect(rowsHoldingSlot(ctx.store, C1)).toEqual(["registered"]);
    expect(rowsHoldingSlot(ctx.store, C3)).toEqual(["registered"]);
    expect(rowsHoldingSlot(ctx.store, C2)).toEqual(c2Before);
  });

  it("registered left behind by 12-hour expiry is rewritten by a fresh registration of that session, and dropped by another session's registration", async () => {
    const ctx = await seedAllRows();
    const expireAt = ctx.now + CONSUMER_EXPIRY_MS + 1;
    ctx.now = expireAt - 1_000;
    ctx.setDaemon();
    await ctx.delivery(H2, "0.1.715").onToolBoundary(C2);
    expect(expireConsumers(ctx.store, expireAt)).toEqual([C1, C3]);
    expect(rowsHoldingSlot(ctx.store, C1)).toEqual(["registered"]);
    expect(rowsHoldingSlot(ctx.store, C3)).toEqual(["registered"]);

    // Fresh registration of C1 at a newer revision rewrites C1's `registered` row and drops
    // C3's stale slot (since C3 is unregistered and `writeSlot` prunes unregistered slots).
    ctx.now = expireAt + 1_000;
    ctx.setDaemon();
    const r3 = ctx.rev("src/after-expiry.ts");
    await ctx.delivery(H1, "0.1.715").register(C1, { atStart: true });

    expect(registration(ctx.store, C1)).toEqual({ since: r3, gaps: [] });
    expect(rowsHoldingSlot(ctx.store, C3)).toEqual([]);
  });

  it("12-hour expiry removes an unreadable registeredKeys slot entry while keeping live sessions' snapshots", async () => {
    const ctx = await seedAllRows();
    const key = registeredKeysMetaKey(WT);
    const parsed = JSON.parse(ctx.store.meta.get(key) ?? "{}") as {
      snapshots: Record<string, string>[];
      slots: Record<string, unknown>;
    };
    parsed.slots[slot(C1)] = "unreadable";
    ctx.store.meta.set(key, JSON.stringify(parsed));

    const expireAt = ctx.now + CONSUMER_EXPIRY_MS + 1;
    ctx.now = expireAt - 1_000;
    ctx.setDaemon();
    await ctx.delivery(H2, "0.1.715").onToolBoundary(C2);
    expect(expireConsumers(ctx.store, expireAt)).toEqual([C1, C3]);

    expect(rowsHoldingSlot(ctx.store, C1)).toEqual(["registered"]);
    expect(rowsHoldingSlot(ctx.store, C2)).toContain("registeredKeys");
  });
});

/**
 * Every file under `src/` permitted to import `slot` from `slots.ts` or build
 * a `<sessionId>\n<agentId>` slot key, with its reason (row 005-138).
 */
const ALLOWED_SLOT_FILES: Readonly<Record<string, string>> = {
  "core/delivery/slots.ts": "defines `slot`, `readAll`, `readSlot` and `writeSlot`",
  "core/delivery/session-rows/io.ts": "typed session-row storage facade (`forgetOwnRow`)",
  "core/delivery/registered.ts":
    "owns `registeredLeft` (`park`, `unpark`, `writeParked`) and passes `slot(consumer)` to `recordRegisteredKeys`",
  "core/delivery/attribution.ts":
    "passes `slot(consumer)` to `beforeEditsFor` to index `registeredKeys.slots`",
  "core/delivery/consumer-version.ts":
    "formats a consumer's slot when reading all slots of `consumerVersion`",
  "core/delivery/expiry.ts":
    "looks up a consumer's slot in `recordedHarnesses` and `leavingMarks` maps",
  "core/state/lane-reads.ts": "reads `turn` slots across consumers for scheduler idle checks",
  "core/ps/work.ts":
    "correlates `squeal ps` consumer rows with `harnessProcess` and `consumerVersion`",
  "harness/opencode/sessions.ts":
    'in-memory OpenCode session map key (`agentId ?? ""`, not a store meta slot)',
};

function sourceFiles(dir: string): { readonly path: string; readonly text: string }[] {
  return readdirSync(dir, { withFileTypes: true, recursive: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".ts"))
    .map((entry) => join(entry.parentPath, entry.name))
    .map((path) => ({ path: relative(SRC, path), text: readFileSync(path, "utf8") }));
}

const IMPORTS_DELIVERY_SLOT =
  /import\s+(?:type\s+)?\{[^}]*\bslot\b[^}]*\}\s+from\s+["'][^"']*\/slots\.js["']/;
const BUILDS_SLOT_NAME =
  /\$\{[^}]*sessionId[^}]*\}\\n\$\{[^}]*agentId|\$\{[^}]*agentId[^}]*\}\\n\$\{[^}]*sessionId/;

describe("source scan: slot imports and slot-name builders stay in the listed readers (row 005-138)", () => {
  it("finds no unlisted file under src/ importing `slot` from delivery/slots or building a slot name", () => {
    const matched = sourceFiles(SRC)
      .filter(({ text }) => IMPORTS_DELIVERY_SLOT.test(text) || BUILDS_SLOT_NAME.test(text))
      .map(({ path }) => path)
      .sort();

    const allowed = Object.keys(ALLOWED_SLOT_FILES).sort();
    expect(matched).toEqual(allowed);

    // Every SessionRowName in SESSION_ROWS has a declared end mode (no `left` remains).
    const names: SessionRowName[] = SESSION_ROWS.map((r) => r.name);
    expect(names).toHaveLength(21);
  });
});
