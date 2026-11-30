import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { printNamed } from "../../src/cli/named-print.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import type { RelativePath, RevisionNumber } from "../../src/core/types/common.js";
import type { CheckKey } from "../../src/core/types/keys.js";
import { A, B, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Row 011-443 (gh-142; 011 C6, C15): a named path that selects nothing while
 * the daemon has not listed the revision is pending discovery: text and JSON
 * name the revision, whether it adds the path, and the listing's progress,
 * and never a closure that does not hold it, "Not a listed test file", or a
 * file nothing queued; exit 3 until the listing. Once listed, a path that
 * still selects nothing reads as before.
 */

const NEW_TEST = "src/new.test.ts";
const NEW_SOURCE = "src/new.ts";
const OLD = /closure holds|Not a listed test file|excluded|nothing queued it/;

/** A queued, B current at revision 4, the last listed; revision 5 adds `NEW_TEST` and `NEW_SOURCE`. */
function unlistedRepo() {
  const { repo, store } = repoWith([A], [B]);
  mkdirSync(join(repo.main, "src"), { recursive: true });
  writeFileSync(join(repo.main, NEW_TEST), "");
  writeFileSync(join(repo.main, NEW_SOURCE), "");
  store.revisions.append({
    worktreeId: repo.mainId,
    createdAt: NOW - 3_000,
    head: null,
    dirty: false,
    trigger: "watch",
    changes: [
      { path: NEW_TEST, oldHash: null, newHash: "t" },
      { path: NEW_SOURCE, oldHash: null, newHash: "s" },
    ] as never,
  });
  recordRefinedApplied(store, repo.mainId, 4);
  return { repo, store };
}

/** The daemon's pass stored at `revision`, naming B as a reader of the new test file. */
const synced = (revision: number): SyncState => ({
  state: "synced",
  revision: revision as RevisionNumber,
  incarnation: null,
  readers: new Map([[NEW_TEST as RelativePath, [ref(B)]]]),
});

/** `status [--json] --wait 200 <paths>`: its code, stdout and stderr. */
async function named(root: string, paths: readonly string[], json: boolean, state: SyncState) {
  const sync = (): DaemonSync => ({ current: () => state, stop: () => {} });
  let stdout = "";
  let stderr = "";
  const io = {
    stdout: (t: string) => {
      stdout += t;
    },
    stderr: (t: string) => {
      stderr += t;
    },
    cwd: root,
    env: {},
  };
  const read = waitForNamed(root as never, paths, {
    timeoutMs: 200,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync,
    ask: async () => [],
  });
  const code = await printNamed(read, { json } as never, io as never, () => NOW as never);
  return { code, stdout, stderr };
}

describe("a named path in a revision not listed yet reads pending discovery (row 011-443)", () => {
  it("a new test file: pending discovery in text and JSON, exit 3, no reader selected", async () => {
    const { repo } = unlistedRepo();

    const text = await named(repo.main, [NEW_TEST], false, synced(5));
    const json = await named(repo.main, [NEW_TEST], true, synced(5));

    // Before: B, a reader of it, was selected under "Not a listed test file: src/new.test.ts".
    expect(text.code).toBe(3);
    expect(text.stdout).toContain(
      "nothing is selected yet; src/new.test.ts is pending discovery: the daemon has not yet listed revision 5, which adds it (3 s; 2 test files listed so far, 1 queued); wait again with the same command",
    );
    expect(text.stdout).not.toMatch(OLD);
    expect(text.stdout).not.toContain(B);
    expect(json.code).toBe(3);
    const { selection } = JSON.parse(json.stdout);
    expect(selection).toMatchObject({ result: "none", reason: "unlisted", testFiles: [] });
    expect(selection.paths).toEqual([{ path: NEW_TEST, kind: "pending-discovery", selects: 0 }]);
    expect(selection.unknown).toEqual({
      reason: "pending-discovery",
      remote: null,
      detail: null,
      since: null,
      nextCheck: null,
      revision: 5,
      pending: [NEW_TEST],
      adds: [NEW_TEST],
      addedAt: [{ path: NEW_TEST, revision: 5 }],
      progress: { listed: 2, queued: 1, running: 0 },
    });
    expect(json.stderr).not.toMatch(OLD);
  });

  it("a new source path: pending discovery while the pass is not stored, exit 3", async () => {
    const { repo } = unlistedRepo();

    const json = await named(repo.main, [NEW_SOURCE], true, { state: "pending" });

    expect(json.code).toBe(3);
    const { selection } = JSON.parse(json.stdout);
    expect(selection.reason).toBe("unsynced");
    expect(selection.paths).toEqual([{ path: NEW_SOURCE, kind: "pending-discovery", selects: 0 }]);
    expect(selection.unknown).toMatchObject({
      reason: "pending-discovery",
      revision: 5,
      adds: [NEW_SOURCE],
    });
    expect(json.stderr).toContain(
      "the daemon has not stored its pass over the edits made before the wait; results are as of revision 5; src/new.ts is pending discovery: the daemon has not yet listed revision 5, which adds it (3 s; 2 test files listed so far, 1 queued)",
    );
    expect(json.stderr).not.toMatch(OLD);
  });

  it("names the revision without `adds` for a path it does not add", async () => {
    const { repo } = unlistedRepo();

    const json = await named(repo.main, ["src/none.ts", NEW_SOURCE], true, synced(5));

    const { selection } = JSON.parse(json.stdout);
    expect(selection.unknown).toMatchObject({
      pending: ["src/none.ts", NEW_SOURCE],
      adds: [NEW_SOURCE],
    });
    expect(json.stderr).toContain(
      "src/none.ts, src/new.ts are pending discovery: the daemon has not yet listed revision 5, which adds src/new.ts (",
    );
  });

  it("once listed, a path that still selects nothing keeps D2's wording", async () => {
    const { repo, store } = unlistedRepo();
    recordRefinedApplied(store, repo.mainId, 5);

    const json = await named(repo.main, ["src/none.ts"], true, synced(5));

    expect(json.code).toBe(3);
    const { selection } = JSON.parse(json.stdout);
    expect(selection.paths).toEqual([{ path: "src/none.ts", kind: "unmatched", selects: 0 }]);
    expect(selection.unknown).toBeUndefined();
    expect(json.stderr).toContain("no test file's closure holds src/none.ts");
    expect(json.stderr).not.toContain("pending discovery");
  });
});

describe("a test file keyed after the last listing (row 011-443, the 0.1.675 case)", () => {
  it("waits for the listing, never 'nothing queued it', exit 3", async () => {
    const { repo, store } = unlistedRepo();
    // A content pass keyed the new test file at revision 5; the runner has not listed 5.
    store.testFileKeys.upsertMany([
      {
        worktreeId: repo.mainId,
        testFile: ref(NEW_TEST),
        key: "key-new" as CheckKey,
        revision: 5 as RevisionNumber,
        pending: null,
      },
    ]);

    const text = await named(repo.main, [NEW_TEST], false, synced(5));
    const json = await named(repo.main, [NEW_TEST], true, synced(5));

    expect(text.code).toBe(3);
    // Before: "Unknown (1): never run at its inputs, nothing queued it (the baseline is lookup-only)".
    expect(text.stdout).not.toMatch(OLD);
    expect(text.stdout).toContain("not listed revision 5's test files yet");
    const { selection, unknownTestFiles } = JSON.parse(json.stdout);
    expect(selection.paths).toEqual([{ path: NEW_TEST, kind: "test-file", selects: 1 }]);
    const own = unknownTestFiles.files.find(
      (f: { testFile: { path: string } }) => f.testFile.path === NEW_TEST,
    );
    expect(own).toMatchObject({
      reason: "revision 5, which keys it, is not listed yet; its listing queues it",
    });
    expect(own.cause).toBeUndefined();
  });
});

describe("several revisions not listed yet (review 0.1.677 S1)", () => {
  /** `unlistedRepo`, with a never-run `src/a.test.ts` keyed at 5 and revision 6 editing `src/other.ts`. */
  function twoPending() {
    const { repo, store } = unlistedRepo();
    store.testFileKeys.upsertMany([
      {
        worktreeId: repo.mainId,
        testFile: ref(NEW_TEST),
        key: "key-new" as CheckKey,
        revision: 5 as RevisionNumber,
        pending: null,
      },
    ]);
    store.revisions.append({
      worktreeId: repo.mainId,
      createdAt: NOW - 2_000,
      head: null,
      dirty: false,
      trigger: "watch",
      changes: [{ path: "src/other.ts", oldHash: "o", newHash: "p" }] as never,
    });
    return { repo, store };
  }

  it("names revision 5 as the one that adds the path, and 6 as the listing target", async () => {
    const { repo } = twoPending();

    const json = await named(repo.main, [NEW_SOURCE], true, synced(6));

    // Before: "the daemon has not yet listed revision 6, which adds it".
    expect(json.stderr).toContain(
      "src/new.ts is pending discovery: the daemon has not yet listed revision 6; revision 5 adds it (",
    );
    expect(json.stderr).not.toContain("revision 6, which adds");
    const { selection } = JSON.parse(json.stdout);
    expect(selection.unknown).toMatchObject({
      revision: 6,
      adds: [NEW_SOURCE],
      addedAt: [{ path: NEW_SOURCE, revision: 5 }],
    });
  });

  it("names revision 5 as the one that keys the test file, and 6 as the listing that queues it", async () => {
    const { repo } = twoPending();

    const json = await named(repo.main, [NEW_TEST], true, synced(6));

    const { unknownTestFiles } = JSON.parse(json.stdout);
    const own = unknownTestFiles.files.find(
      (f: { testFile: { path: string } }) => f.testFile.path === NEW_TEST,
    );
    // Before: "revision 6, which keys it, is not listed yet; its listing queues it".
    expect(own.reason).toBe(
      "revision 5, which keys it, is not listed yet; the listing of revision 6 queues it",
    );
  });
});
