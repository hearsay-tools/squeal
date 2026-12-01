import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { CommitReport } from "../../src/core/commit/report.js";
import { writeCommitReports } from "../../src/core/commit/store.js";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { formatDelta } from "../../src/core/delivery/format.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer, HarnessDelivery } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { StateSink } from "../../src/core/types/state.js";
import type { Store } from "../../src/core/types/store.js";
import type { ResultRecord } from "../../src/core/types/store-records.js";
import { check, freshStore, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus, liveDaemon } from "./fakes.js";

/*
 * Row 005-133 (`docs/specifications/005-agent-adoption/research/told-facts.md`):
 * pins today's commit-report and group-tier behaviour across session end and
 * resume, including the `commitTold` corner when `checks` is absent at resume
 * and added before the first boundary.
 */

const E2E_FILE: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
const FAST: TestFileRef = { project: "", path: "src/a.test.ts" };
const E2E = check("e2e", E2E_FILE);
const UNIT = check("unit", FAST);
const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const CHECKS = {
  checks: [{ name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" }],
};
const REPORT: CommitReport = {
  commit: "abc1234def5678",
  revision: 1,
  at: 1,
  tests: { files: 2, failures: 1, notDetermined: 0, running: 0, unknown: 0 },
};

let root: string;
let store: Store;
let sink: StateSink;
let delivery: HarnessDelivery;

function setPolicy(policy: object): void {
  writeFileSync(join(root, "squeal.config.json"), JSON.stringify(policy));
}

function apply(...results: ResultRecord[]): void {
  const at = store.revisions.append({
    worktreeId: WT,
    createdAt: 1,
    head: null,
    dirty: true,
    trigger: "watch",
    changes: [{ path: "src/x.ts", oldHash: null, newHash: "h" }],
  }).number;
  store.results.putMany(results);
  sink.applyResults(WT, at, results, { checkpointId: null });
}

beforeEach(async () => {
  root = mkdtempSync(join(tmpdir(), "squeal-005-133-commit-"));
  setPolicy(CHECKS);
  store = freshStore();
  store.worktrees.upsert({
    id: WT,
    root,
    commonDir: join(root, ".git"),
    isMain: true,
    registeredAt: 1,
    daemon: null,
  });
  liveDaemon(store, WT);
  sink = createStateSink(store);
  delivery = createDelivery(store, { status: fixedStatus() });
  setKey(store, "k1", { file: E2E_FILE });
  setKey(store, "u1", { file: FAST });
  apply(result(E2E, "pass", { key: "k1" }), result(UNIT, "pass", { key: "u1" }));
  await delivery.register(C1, { atStart: true });
});

afterEach(() => rmSync(root, { recursive: true, force: true }));

async function boundary() {
  const delta = await delivery.onToolBoundary(C1);
  if (delta === null) throw new Error("expected a delta");
  return delta;
}

describe("commit report and group lines after session end and resume (row 005-133)", () => {
  it("does not tell a commit report again after session end and re-registration with checks present", async () => {
    writeCommitReports(store.meta, WT, REPORT.commit, REPORT);
    expect(formatDelta(await boundary())).toContain("Commit abc1234: 1 known failure");

    await delivery.unregister(C1);
    await delivery.register(C1, { atStart: true });

    expect(await delivery.onToolBoundary(C1)).toBeNull();
  });

  it("tells a commit report once after resume without checks when checks is added before the first boundary", async () => {
    writeCommitReports(store.meta, WT, REPORT.commit, REPORT);
    expect(formatDelta(await boundary())).toContain("Commit abc1234: 1 known failure");

    await delivery.unregister(C1);
    setPolicy({});
    await delivery.register(C1, { atStart: true });
    setPolicy(CHECKS);

    expect(formatDelta(await boundary())).toContain("Commit abc1234: 1 known failure");
    expect(await delivery.onToolBoundary(C1)).toBeNull();
  });

  it("does not send an unchanged group line again to a resumed session", async () => {
    setKey(store, "k2", { file: E2E_FILE, pending: "queued" });
    sink.refresh(WT, 2, { checkpointId: null });
    apply(result(UNIT, "fail", { key: "u1" }));
    expect(formatDelta(await boundary())).toMatch(/^e2e: 1 test file; 1 pending\./m);

    await delivery.unregister(C1);
    await delivery.register(C1, { atStart: true });

    apply(result(UNIT, "pass", { key: "u1" }));
    expect(formatDelta(await boundary())).not.toMatch(/^e2e:/m);
  });
});
