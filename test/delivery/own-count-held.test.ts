import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { editsToPark } from "../../src/core/delivery/edits.js";
import { readOwn } from "../../src/core/delivery/own-count.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { writeCheckpointProgress } from "../../src/core/scheduler/checkpoint-progress.js";
import { publishNarrowAsks } from "../../src/core/scheduler/narrow-asks-row.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import { recordRekeyed } from "../../src/core/scheduler/rekeyed-record.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { TestFileKeyRecord } from "../../src/core/types/store-records.js";
import { FILE, WT } from "../state/helpers.js";
import {
  boundary,
  C1,
  clock,
  delivery,
  edit,
  failB,
  finishA,
  key,
  LATE,
  OTHER_FILE,
  revision,
  setUp,
  store,
  tick,
} from "./late-fixture.js";

/*
 * Row 005-143: the own count (`readOwn`) leaves out (1) an unrun test file
 * held for a later moment (`commit`, `manual`, an unasked `stop`) while the
 * repository runs tests at `edit`, and (2) revisions that change only
 * git-ignored paths. Observed: a held `at: "commit"` file made "results for
 * your edits are late" repeat; `.venv` churn before the first edit said
 * "your edit queued 105 test files".
 */

const PUB: TestFileRef = { project: "", path: "test/publish/p.test.ts" };
const MAN: TestFileRef = { project: "", path: "test/browser/m.test.ts" };
const STOP: TestFileRef = { project: "", path: "test/e2e/s.test.ts" };

const UNIT = { name: "unit", runner: "vitest", tests: ["src/**"], at: "edit" };
const HELD = [
  { name: "publish", runner: "vitest", tests: ["test/publish/**"], at: "commit" },
  { name: "browser", runner: "vitest", tests: ["test/browser/**"], at: "manual" },
  { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "stop" },
];

const roots: string[] = [];
afterEach(() => {
  store.close();
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

/** A worktree whose `squeal.config.json` is `checks`. */
function withChecks(checks: readonly object[]): void {
  const root = mkdtempSync(join(tmpdir(), "squeal-own-held-"));
  roots.push(root);
  writeFileSync(join(root, "squeal.config.json"), JSON.stringify({ checks }));
  setUp(root);
}

const keyOf = (file: TestFileRef) => `k-${file.path}-${revision}`;

/** One watched edit that re-keys `files`, each `pending` (queued by default) and owed. */
function affect(files: readonly TestFileRef[], pending: TestFileKeyRecord["pending"] = "queued") {
  edit(["src/a.ts"]);
  for (const file of files) key(file, keyOf(file), pending);
  const marks = files.map((f) => ({ id: testFileId(f), open: revision, moved: revision }));
  recordRekeyed(store, WT, marks, []);
}

/** A watched revision whose every change is git-ignored, re-keying `files`. */
function ignoredEdit(files: readonly TestFileRef[]) {
  const appended = store.revisions.append({
    worktreeId: WT,
    createdAt: clock,
    head: null,
    dirty: true,
    trigger: "watch",
    changes: [{ path: ".venv/pyvenv.cfg", oldHash: null, newHash: `h${clock}`, ignored: true }],
  }).number;
  recordRefinedApplied(store, WT, appended);
  for (const file of files) key(file, `k-${file.path}-${appended}`, "queued");
  const marks = files.map((f) => ({ id: testFileId(f), open: appended, moved: appended }));
  recordRekeyed(store, WT, marks, []);
  return appended;
}

const own = (since = 0) => readOwn(store, C1, since, []);
const counted = (since = 0) => {
  const read = own(since);
  return { files: read?.files, owed: read?.owed.map((o) => o.file.path) };
};

describe("held non-edit groups beside a group at edit (005-143)", () => {
  it("counts only the edit group's file, says no late for the held one, and moves on", async () => {
    withChecks([UNIT, ...HELD]);
    await delivery.register(C1);
    affect([FILE, PUB]);
    expect(counted()).toEqual({ files: 1, owed: [FILE.path] });
    expect(own()?.rekeyed).toEqual(new Set([testFileId(FILE)]));
    expect(await boundary()).toContain("Squeal saw your edit and queued 1 test file;");
    finishA();
    expect(await boundary()).toBeNull();
    tick(120_000);
    expect((await boundary()) ?? "").not.toMatch(LATE);
    // The next delivery that shows the own count moves its revision past the edit.
    failB();
    expect(await boundary()).toContain("PASS -> FAIL");
    expect(editsToPark(store, C1).editsSince).toBe(revision);
  });

  for (const file of [PUB, MAN, STOP]) {
    it(`counts nothing for an edit that affects only ${file.path}`, async () => {
      withChecks([UNIT, ...HELD]);
      await delivery.register(C1);
      affect([file]);
      expect(counted()).toEqual({ files: 0, owed: [] });
      expect(own()?.rekeyed.size).toBe(0);
      expect((await boundary()) ?? "").not.toContain("Squeal saw your edit");
      tick(120_000);
      expect((await boundary()) ?? "").not.toMatch(LATE);
    });
  }

  it("holds a commit or manual file not queued, as one queued", () => {
    withChecks([UNIT, ...HELD]);
    affect([PUB, MAN], null);
    expect(counted()).toEqual({ files: 0, owed: [] });
  });

  it("keeps a held file that already ran", () => {
    withChecks([UNIT, ...HELD]);
    affect([PUB]);
    key(PUB, keyOf(PUB));
    recordRekeyed(store, WT, [{ id: testFileId(PUB), open: null, moved: null }], []);
    expect(counted()).toEqual({ files: 1, owed: [] });
  });
});

describe("a request un-holds the file (005-143)", () => {
  const asked = (more: Parameters<typeof publishNarrowAsks>[4], narrow = false) => {
    withChecks([UNIT, ...HELD]);
    affect([PUB, STOP]);
    const asks = narrow
      ? [PUB, STOP].map((f) => [testFileId(f), keyOf(f)] as const)
      : ([] as const);
    publishNarrowAsks(store, WT, asks, clock, more);
    return counted();
  };
  const both = { files: 2, owed: [PUB.path, STOP.path] };

  it("a commit ask at its key un-holds the commit file only", () => {
    expect(asked({ commit: [[testFileId(PUB), keyOf(PUB)]] })).toEqual({
      files: 1,
      owed: [PUB.path],
    });
  });

  it("a narrow ask at its key un-holds both", () => {
    expect(asked({}, true)).toEqual(both);
  });

  it("a whole-group request un-holds its group's files", () => {
    expect(asked({ requested: ["publish", "e2e"] })).toEqual(both);
  });

  it("an open run --all checkpoint un-holds both", () => {
    withChecks([UNIT, ...HELD]);
    affect([PUB, STOP]);
    writeCheckpointProgress(store, WT, {
      id: "c1",
      kind: "run-all",
      revision,
      startedAt: clock,
      done: 0,
      total: 2,
      owed: { ids: ["c1"], remaining: [PUB, STOP], strict: [] },
    });
    expect(counted()).toEqual(both);
  });

  it("a running file is not held", () => {
    withChecks([UNIT, ...HELD]);
    affect([PUB, STOP], "running");
    expect(counted()).toEqual(both);
  });
});

describe("no test group at edit keeps every file (019-49)", () => {
  it("counts the held groups' files", () => {
    withChecks([{ ...UNIT, at: "stop" }, ...HELD]);
    affect([FILE, PUB, MAN]);
    expect(counted()).toEqual({ files: 3, owed: [FILE.path, PUB.path, MAN.path] });
  });

  it("and so does a repository without a checks key", () => {
    setUp();
    affect([FILE, OTHER_FILE]);
    expect(counted()).toEqual({ files: 2, owed: [FILE.path, OTHER_FILE.path] });
  });
});

describe("revisions of git-ignored paths alone (005-143)", () => {
  it("are no edit: no own count, no first-edit line, no late", async () => {
    setUp();
    await delivery.register(C1);
    ignoredEdit([FILE, OTHER_FILE]);
    expect(own()).toBeNull();
    expect((await boundary()) ?? "").not.toContain("Squeal saw your edit");
    tick(120_000);
    expect((await boundary()) ?? "").not.toMatch(LATE);
  });

  it("do not bleed their re-keys into a later edit's count", () => {
    setUp();
    ignoredEdit([FILE, OTHER_FILE]);
    affect([FILE]);
    const read = own();
    expect(read?.files).toBe(1);
    expect(read?.owed).toEqual([{ file: FILE, from: revision }]);
  });
});
