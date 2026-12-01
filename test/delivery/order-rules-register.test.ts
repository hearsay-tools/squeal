import { mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { acquireDaemonLock, type DaemonLock } from "../../src/core/daemon/lock.js";
import type { Life } from "../../src/core/daemon/terminate.js";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { formatDelta } from "../../src/core/delivery/format.js";
import { isLeaving, markLeaving } from "../../src/core/delivery/leaving.js";
import { owedRegistration } from "../../src/core/delivery/registration-owed.js";
import { tellUncovered, uncoveredTold } from "../../src/core/delivery/uncovered.js";
import { DAEMON_START_GRACE_MS, DAEMON_START_SLOW_MS } from "../../src/core/presence/heartbeat.js";
import { markStart } from "../../src/core/presence/lock-events.js";
import { startMarkFor } from "../../src/core/presence/marks.js";
import { recordStopWait, stopWaitRuns } from "../../src/core/slow/stop-wait.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { lockFileFor } from "../../src/core/store/paths.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { check, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus, liveDaemon } from "./fakes.js";

/*
 * Row 005-133 (`docs/specifications/005-agent-adoption/research/told-facts.md`):
 * direct `createDelivery` pins for registration rules 53, 54, 55, 59 and 68.
 */

const stoppedPids = new Set<number>();

vi.mock("../../src/core/daemon/terminate.js", async (real) => {
  const actual = await real<typeof import("../../src/core/daemon/terminate.js")>();
  return {
    ...actual,
    lifeOf: (pid: number): Life | null => {
      const life = actual.lifeOf(pid);
      return life === null ? null : { ...life, stopped: stoppedPids.has(pid) };
    },
  };
});

const T0 = Date.UTC(2026, 10, 18, 9, 0);
const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const TEST_FILE: TestFileRef = { project: "", path: "src/a.test.ts" };

const dirs: string[] = [];
const locks: DaemonLock[] = [];
afterEach(() => {
  stoppedPids.clear();
  for (const lock of locks.splice(0)) lock.release();
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function holdStart(lockFile: AbsolutePath, at: number): DaemonLock {
  const taken = acquireDaemonLock(lockFile);
  if (taken === null) throw new Error("the lock is taken");
  const lock = markStart(lockFile, taken);
  utimesSync(startMarkFor(lockFile), at / 1000, at / 1000);
  return lock;
}

function makeSetup() {
  const root = mkdtempSync(join(tmpdir(), "squeal-005-133-reg-"));
  dirs.push(root);
  const commonDir = join(root, ".git") as AbsolutePath;
  const store = freshStore();
  store.worktrees.upsert({
    id: WT,
    root,
    commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: null,
  });
  return { root, commonDir, store };
}

describe("registration order rules at createDelivery (row 005-133)", () => {
  it("writes owed registration text and clears it when a later registration has no owesText (rule 53)", async () => {
    const { store } = makeSetup();
    liveDaemon(store, WT);
    const delivery = createDelivery(store, { status: fixedStatus(), now: () => T0 });

    await delivery.register(C1, { atStart: true, owesText: { primer: true } });
    expect(owedRegistration(store, C1)).toEqual({ primer: true });

    await delivery.register(C1, { atStart: true });
    expect(owedRegistration(store, C1)).toBeNull();
  });

  it("forgets the Stop-wait mark on every registration (rule 54)", async () => {
    const { store } = makeSetup();
    liveDaemon(store, WT);
    let now = T0;
    const delivery = createDelivery(store, { status: fixedStatus(), now: () => now });

    await delivery.register(C1, { atStart: true });
    recordStopWait(store, C1, "claude-code", "0.1.706");
    expect(stopWaitRuns(store, C1, "claude-code", "0.1.706")).toBe(true);

    // Same clock tick so registeredAt alone cannot hide an unforgotten mark.
    await delivery.register(C1, { atStart: true });
    expect(stopWaitRuns(store, C1, "claude-code", "0.1.706")).toBe(false);

    now = T0 + 1;
    recordStopWait(store, C1, "claude-code", "0.1.706");
    await delivery.unregister(C1);
    await delivery.register(C1, { atStart: true });
    expect(stopWaitRuns(store, C1, "claude-code", "0.1.706")).toBe(false);
  });

  it("clears the leaving mark on every registration (rule 55)", async () => {
    const { store } = makeSetup();
    liveDaemon(store, WT);
    const delivery = createDelivery(store, { status: fixedStatus(), now: () => T0 });

    await delivery.register(C1, { atStart: true });
    store.transaction(() => markLeaving(store, C1, T0));
    expect(isLeaving(store, C1)).toBe(true);

    await delivery.register(C1, { atStart: true });
    expect(isLeaving(store, C1)).toBe(false);
  });

  it("records a stopped start told at registration so the next boundary stays silent (rule 59)", async () => {
    const { commonDir, store } = makeSetup();
    const lockFile = lockFileFor(commonDir, WT);
    mkdirSync(dirname(lockFile), { recursive: true });
    locks.push(holdStart(lockFile, T0));
    stoppedPids.add(process.pid);

    let now = T0 + 5_000;
    const delivery = createDelivery(store, {
      status: fixedStatus(),
      commonDir,
      now: () => now,
    });

    const reg = await delivery.register(C1, { atStart: true, startingSince: now });
    expect(reg.header.daemon).toMatchObject({ state: "down", startStopped: true });

    // Past DAEMON_START_GRACE_MS so a wrongly stored `{ startingSince }` would re-read the mark.
    now += DAEMON_START_GRACE_MS + 1_000;
    expect(await delivery.onToolBoundary(C1)).toBeNull();
  });

  it("records a slow start told at registration so the next boundary stays silent (rule 59)", async () => {
    const { commonDir, store } = makeSetup();
    const lockFile = lockFileFor(commonDir, WT);
    mkdirSync(dirname(lockFile), { recursive: true });
    locks.push(holdStart(lockFile, T0));

    let now = T0 + DAEMON_START_SLOW_MS + 1_000;
    const delivery = createDelivery(store, {
      status: fixedStatus(),
      commonDir,
      now: () => now,
    });

    const reg = await delivery.register(C1, { atStart: true, startingSince: T0 });
    expect(reg.header.daemon).toMatchObject({ state: "down", startSlow: true });

    now += 5_000;
    expect(await delivery.onToolBoundary(C1)).toBeNull();
  });

  it("records a waiting group's state at registration so the next boundary omits it (rule 61)", async () => {
    const { root, store } = makeSetup();
    const e2eFile: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
    const unitCheck = check("unit", TEST_FILE);
    writeFileSync(
      join(root, "squeal.config.json"),
      JSON.stringify({
        checks: [{ name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" }],
      }),
    );
    liveDaemon(store, WT);
    const sink = createStateSink(store);
    setKey(store, "u1", { file: TEST_FILE });
    setKey(store, "e1", { file: e2eFile, pending: "queued" });
    const pass = [result(unitCheck, "pass", { key: "u1" })];
    store.results.putMany(pass);
    sink.applyResults(WT, 1, pass, { checkpointId: null });

    const delivery = createDelivery(store, { status: fixedStatus(), now: () => T0 });
    await delivery.register(C1, { atStart: true });

    const fail = [result(unitCheck, "fail", { key: "u1" })];
    store.results.putMany(fail);
    sink.applyResults(WT, 2, fail, { checkpointId: null });

    const delta = await delivery.onToolBoundary(C1);
    if (delta === null) throw new Error("expected a delta");
    expect(delta.groupTiersChanged).toBeUndefined();
    expect(formatDelta(delta)).not.toMatch(/^e2e:/m);
  });

  it("restores a resumed session's uncovered paths so they are not told again (rule 68)", async () => {
    const { store } = makeSetup();
    liveDaemon(store, WT);
    setKey(store, "k1", { file: TEST_FILE });
    store.testFiles.put({
      testFile: TEST_FILE,
      closure: {
        testFile: TEST_FILE,
        paths: ["src/a.ts"],
        complete: true,
        method: "static imports plus declared inputs",
      },
      updatedAt: T0,
      updatedBy: WT,
    });
    store.revisions.append({
      worktreeId: WT,
      createdAt: T0,
      head: null,
      dirty: true,
      trigger: "watch",
      changes: [{ path: "src/a.ts", oldHash: null, newHash: "h1" }],
    });
    const delivery = createDelivery(store, { status: fixedStatus(), now: () => T0 });

    await delivery.register(C1, { atStart: true });
    store.revisions.append({
      worktreeId: WT,
      createdAt: T0 + 1,
      head: null,
      dirty: true,
      trigger: "watch",
      changes: [{ path: "src/orphan.ts", oldHash: null, newHash: "h2" }],
    });
    expect(tellUncovered(store, C1, () => true)).toEqual(["src/orphan.ts"]);

    await delivery.unregister(C1);
    await delivery.register(C1, { atStart: true });

    expect(uncoveredTold(store, C1)).toEqual(["src/orphan.ts"]);
    expect(tellUncovered(store, C1, () => true)).toEqual([]);
  });
});
