import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { createDelivery } from "../../src/core/delivery/delivery.js";
import { editsMetaKey } from "../../src/core/delivery/edits.js";
import { formatDelta } from "../../src/core/delivery/format.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import { createStateSink } from "../../src/core/state/sink.js";
import type { Consumer } from "../../src/core/types/delivery.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { check, freshStore, OTHER, result, setKey, WT } from "../state/helpers.js";
import { fixedStatus, liveDaemon } from "./fakes.js";

const C1: Consumer = { worktreeId: WT, sessionId: "s1", agentId: "main" };
const NONE = { checkpointId: null };

let store: Store | null = null;
let root: string | null = null;

afterEach(() => {
  store?.close();
  store = null;
  if (root !== null) {
    rmSync(root, { recursive: true, force: true });
    root = null;
  }
});

function setupWithPolicy(policy: object, at: number): { store: Store; root: string } {
  root = mkdtempSync(join(tmpdir(), "squeal-005-132-"));
  writeFileSync(join(root, "squeal.config.json"), JSON.stringify(policy));
  const s = freshStore();
  store = s;
  s.worktrees.upsert({
    id: WT,
    root,
    commonDir: join(root, ".git"),
    isMain: true,
    registeredAt: 1,
    daemon: null,
  });
  liveDaemon(s, WT, { startedAt: 1 });
  s.worktrees.setDaemon(WT, {
    socketPath: "/run/squeal.sock",
    startedAt: 1,
    heartbeatAt: at,
    heartbeatIntervalMs: 3_600_000,
    squealVersion: "0.0.0-test",
    token: "live",
  });
  return { store: s, root };
}

describe("order rules: groups and owed counts in header (row 005-132)", () => {
  it("rule 45: two groups, one changes kind: only that group is named, and the next delivery names none", async () => {
    const at = 10_000;
    const { store: s } = setupWithPolicy(
      {
        checks: [
          { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" },
          { name: "browser", runner: "vitest", tests: ["test/browser/**"], at: "stop" },
        ],
      },
      at,
    );
    const e2eFile: TestFileRef = { project: "", path: "test/e2e/a.test.ts" };
    const browserFile: TestFileRef = { project: "", path: "test/browser/b.test.ts" };
    const unitFile: TestFileRef = { project: "", path: "src/unit.test.ts" };
    const e2e = check("e2e", e2eFile);
    const browser = check("browser", browserFile);
    const unit = check("unit", unitFile);

    setKey(s, "ke1", { file: e2eFile });
    setKey(s, "kb1", { file: browserFile });
    setKey(s, "ku1", { file: unitFile });
    const sink = createStateSink(s, { now: () => at });
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });

    let rev = 0;
    const nextRev = () => {
      rev = s.revisions.append({
        worktreeId: WT,
        createdAt: at,
        head: null,
        dirty: true,
        trigger: "watch",
        changes: [{ path: "src/x.ts", oldHash: null, newHash: `h-${rev + 1}` }],
      }).number;
      return rev;
    };

    const r1 = nextRev();
    const initial = [
      result(e2e, "pass", { key: "ke1", revision: r1 }),
      result(browser, "pass", { key: "kb1", revision: r1 }),
      result(unit, "pass", { key: "ku1", revision: r1 }),
    ];
    s.results.putMany(initial);
    sink.applyResults(WT, r1, initial, NONE);
    await delivery.register(C1, { atStart: true });

    // Only e2e moves from "current" to "waiting"; browser stays "current".
    setKey(s, "ke2", { file: e2eFile, pending: "queued" });
    const r2 = nextRev();
    sink.refresh(WT, r2, NONE);
    const failUnit = [result(unit, "fail", { key: "ku1", revision: r2 })];
    s.results.putMany(failUnit);
    sink.applyResults(WT, r2, failUnit, NONE);

    const changed = await delivery.onToolBoundary(C1);
    expect(changed?.groupTiersChanged).toEqual(["e2e"]);

    // Next delivery with neither group changing kind names no group.
    const r3 = nextRev();
    const passUnit = [result(unit, "pass", { key: "ku1", revision: r3 })];
    s.results.putMany(passUnit);
    sink.applyResults(WT, r3, passUnit, NONE);

    const next = await delivery.onToolBoundary(C1);
    expect(next?.groupTiersChanged).toBeUndefined();
  });

  it("rule 47: a delivery that pays owed counts leaves edits.since unmoved so the next news carries the own count", async () => {
    const at = 10_000;
    const { store: s } = setupWithPolicy({ baseline: { onStart: "lookup-only" } }, at);
    const inheritedFile: TestFileRef = { project: "", path: "src/inherited.test.ts" };
    const ownFile: TestFileRef = { project: "", path: "src/own.test.ts" };
    const neverRunFile: TestFileRef = { project: "", path: "src/never-run.test.ts" };
    const shared = check("shared", inheritedFile);
    const mine = check("mine", ownFile);

    const sink = createStateSink(s, { now: () => at });
    const delivery = createDelivery(s, { status: fixedStatus(), now: () => at });

    // Register before listing so countsOwed is true and edits.since starts at 0.
    await delivery.register(C1, { atStart: true });
    const readSince = () => {
      const raw = s.meta.get(editsMetaKey(WT));
      if (raw === null) return null;
      const slots = JSON.parse(raw) as Record<string, { since: number }>;
      return slots[`${C1.sessionId}\n${C1.agentId}`]?.since;
    };
    expect(readSince()).toBe(0);

    // Listing lands at revision 0.
    setKey(s, "ki", { file: inheritedFile });
    setKey(s, "ko", { file: ownFile });
    setKey(s, "kn", { file: neverRunFile });
    const listed = [
      result(shared, "pass", { key: "ki", worktreeId: OTHER, revision: 0 }),
      result(mine, "pass", { key: "ko", revision: 0 }),
    ];
    s.results.putMany(listed);
    sink.applyResults(WT, 0, listed, NONE);

    // Consumer edits at revision 1; ownFile is rekeyed and resolves with a failure so boundary 1
    // has news AND pays countsOwed.
    const rev1 = s.revisions.append({
      worktreeId: WT,
      createdAt: at,
      head: null,
      dirty: true,
      trigger: "watch",
      changes: [{ path: "src/own.ts", oldHash: null, newHash: "h1" }],
    }).number;
    recordRefinedApplied(s, WT, rev1);
    s.testFileKeys.upsertMany([
      { worktreeId: WT, testFile: ownFile, key: "ko2", revision: rev1, pending: null },
    ]);
    recordRekeyed(s, WT, [{ id: testFileId(ownFile), open: rev1, moved: rev1 }], []);
    recordRekeyed(s, WT, [{ id: testFileId(ownFile), open: null, moved: null }], []);
    const fail1 = [result(mine, "fail", { key: "ko2", revision: rev1 })];
    s.results.putMany(fail1);
    sink.applyResults(WT, rev1, fail1, NONE);

    const first = await delivery.onToolBoundary(C1);
    expect(first?.countsOwed).toEqual({ lookupOnly: true });
    expect(readSince()).toBe(0);

    // Next news delivery (countsOwed already paid) carries the own count and advances edits.since.
    const pass2 = [result(mine, "pass", { key: "ko2", revision: rev1 })];
    s.results.putMany(pass2);
    sink.applyResults(WT, rev1, pass2, NONE);
    const second = await delivery.onToolBoundary(C1);
    if (second === null) throw new Error("expected second delta");
    expect(second.countsOwed).toBeUndefined();
    expect(second.ownEdits).toEqual({ files: 1, owed: 0 });
    expect(formatDelta(second)).toContain("the 1 test file your edits affect has run.");
    expect(readSince()).toBe(rev1);
  });
});
