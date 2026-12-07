import { realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { importCommand } from "../../src/cli/import.js";
import type { CliIo } from "../../src/cli/main.js";
import { KEY_FORMAT_VERSION } from "../../src/core/keys/key-format.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import { exportResults } from "../../src/core/store/transfer.js";
import { encodeBundle } from "../../src/core/store/transfer-bundle.js";
import { type ImportRekeyRecord, importRekeys } from "../../src/core/store/transfer-rekeys.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { ImportStatus } from "../../src/core/types/status.js";
import type { Store } from "../../src/core/types/store.js";
import { claimRepo, fileName, side } from "../scheduler/claims-fixture.js";
import { daemonOf, environmentWith, importedPasses } from "./daemon-kit.js";
import { publish, scratch } from "./reader-kit.js";
import { cloneOf, git } from "./remote.js";

/*
 * Row 018-79 (`research/import-shared-closure.md`, option A; spec 018 D11
 * as amended 2026-12-05): an import re-keyed each file over the one closure
 * list the store shares, which the last worktree to walk the file wrote,
 * without the importer's declared inputs. A branch that deleted a declared
 * input left every list without it, so the re-key refused every file of the
 * project for every worktree (Squawk, 2026-12-04: 0 of 114 browser specs).
 * Each worktree now re-keys over its own list, for itself, from the export
 * kept beside the import.
 */

const SLOW = { timeout: 60_000 } as const;
const COUNT = 3;
/** Declared inputs of every test file; the branch deletes `GONE`. */
const KEPT = "fixtures/kept.md";
const GONE = "fixtures/gone.md";
const INPUTS = { inputs: ["fixtures/**"] };
/** CI's resolved config, and the developer's: `watch` differs within D10, so the import re-keys. */
const CI = environmentWith('{"pool":"threads","watch":false}');
const DEV = environmentWith('{"pool":"threads","watch":true}');
const FIRST: TestFileRef = { project: "", path: fileName(0) };

function io(cwd: string): CliIo & { out: string[]; err: string[] } {
  const out: string[] = [];
  const err: string[] = [];
  return {
    out,
    err,
    cwd,
    env: {},
    stdout: (text) => out.push(text),
    stderr: (text) => err.push(text),
  };
}

/**
 * CI's run at a commit whose files each declare `fixtures/**`, its export
 * published; a clone at that commit (A) and a worktree of it (B) whose
 * branch deletes `GONE`. B's daemon walked first, so the one stored list of
 * each file lacks `GONE`.
 */
async function deletedOnABranch() {
  const s = scratch();
  const config = JSON.stringify(INPUTS);
  const { main: ciRoot } = claimRepo(COUNT, {
    [KEPT]: "kept\n",
    [GONE]: "gone\n",
    "squeal.config.json": config,
  });
  const ci = side(ciRoot, { count: COUNT, policy: INPUTS });
  ci.runner.environment = CI;
  await ci.scheduler.start();
  await ci.scheduler.requestFullSuite();
  await ci.quiet();
  const commit = git(ciRoot, ["rev-parse", "HEAD"]);
  const { bundle } = exportResults(ci.store, ci.worktreeId, {
    squealVersion: "0.0.0-test",
    keyFormat: KEY_FORMAT_VERSION,
    commit,
    dirty: false,
    createdAt: 1_762_000_000_000,
    source: { kind: "local" },
  });
  expect(bundle.testFiles.map((f) => f.closure?.paths)).toEqual(
    Array.from({ length: COUNT }, (_, i) => [GONE, KEPT, fileName(i)]),
  );
  git(ciRoot, ["remote", "add", "origin", s.remote]);
  git(ciRoot, ["push", "-q", "origin", "main"]);
  const bytes = encodeBundle(bundle);
  await publish(ciRoot, commit, bytes);

  const a = realpathSync(cloneOf(s, "main"));
  const b = join(realpathSync(s.dir), "other");
  git(a, ["worktree", "add", "-q", "-b", "gone", b]);
  git(b, ["rm", "-q", GONE]);
  git(b, ["commit", "-qm", "gone"]);
  const y = await daemonOf(b, DEV, INPUTS);
  expect(y.d.store.testFiles.get(FIRST)?.closure.paths).toEqual([KEPT, fileName(0)]);
  /** Points the clone's remote nowhere: a reader that lists or fetches notes it. */
  const offline = () => git(a, ["remote", "set-url", "origin", join(s.dir, "absent.git")]);
  return { s, commit, bytes, a, b, y, offline };
}

/** Each file's stored list as B's walk stores it: without `GONE`. */
function walkedLast(store: Store, worktreeId: string): void {
  store.transaction(() => {
    for (let i = 0; i < COUNT; i++) {
      const testFile = { project: "", path: fileName(i) };
      const paths = [KEPT, fileName(i)];
      const closure = { testFile, paths, complete: true, method: METHOD };
      store.testFiles.put({ testFile, closure, updatedAt: 1, updatedBy: worktreeId });
    }
  });
}

const METHOD = "static imports plus declared inputs" as const;

/** The one import's status in `root`. */
function importOf(root: string): ImportStatus {
  const status = readStatus(root, { imports: "all" });
  if (!("imports" in status) || status.imports.length !== 1) {
    throw new Error(`no one import: ${JSON.stringify(status)}`);
  }
  return status.imports[0] as ImportStatus;
}

describe("an import re-keyed over each worktree's own list (row 018-79)", SLOW, () => {
  it("re-keys over the importer's list, declared inputs included, though the stored one lacks a path", async () => {
    const { commit, a } = await deletedOnABranch();
    const x = await daemonOf(a, DEV, INPUTS);
    const reader = x.reader();
    await reader.run();
    await x.settled(reader);
    expect(reader.commits()).toEqual([commit]);
    expect(reader.notes).toEqual([]);
    expect(importedPasses(x.d)).toBe(COUNT);
    expect(x.d.runner.runs).toEqual([]);
    expect(importOf(a)).toMatchObject({ testFiles: COUNT, currentFiles: COUNT });
  });

  it("re-keys for a worktree after another one imported first, from the kept export, and keeps B1 for that one", async () => {
    const { commit, a, b, y, offline } = await deletedOnABranch();
    const first = y.reader();
    await first.run();
    await y.settled(first);
    expect(first.commits()).toEqual([commit]);
    // B's own list lacks `GONE`, which the exported run read: its files stay at CI's keys.
    expect(importedPasses(y.d)).toBe(0);
    expect(importOf(b)).toMatchObject({
      testFiles: COUNT,
      currentFiles: 0,
      notCurrent: { environment: 0, closure: COUNT },
    });
    expect(importOf(b).environmentDifferences).toEqual([]);

    // A re-keys over its own list, with no fetch: the remote is gone.
    offline();
    const x = await daemonOf(a, DEV, INPUTS);
    const later = x.reader();
    await later.run();
    await x.settled(later);
    expect(later.notes).toEqual([]);
    expect(importedPasses(x.d)).toBe(COUNT);
    expect(x.d.runner.runs).toEqual([]);
    expect(importOf(a)).toMatchObject({ testFiles: COUNT, currentFiles: COUNT });
    // B still reads its own refusal, not A's re-key.
    expect(importOf(b)).toMatchObject({ currentFiles: 0, notCurrent: { closure: COUNT } });
  });

  it("ends each worktree at its own key when both import at once and a walk lands mid re-key", async () => {
    const { a, y } = await deletedOnABranch();
    const x = await daemonOf(a, DEV, INPUTS);
    const own = (ref: TestFileRef) => x.d.scheduler.keyIndex()?.closure(ref)?.paths;
    // The first read of A's first list is the one before a walk; the walk lands right after
    // it, before the re-key's write, and tells the reader as the scheduler's hook does.
    let walked = false;
    const racing = x.reader({
      closure: (ref) => {
        const list = own(ref);
        if (walked || ref.path !== FIRST.path || list === undefined) return list;
        walked = true;
        queueMicrotask(() => racing.reader.listsChanged([FIRST]));
        return list.filter((path) => path !== GONE);
      },
    });
    const other = y.reader();
    await Promise.all([racing.run(), other.run()]);
    await Promise.all([x.settled(racing), y.settled(other)]);
    expect(walked).toBe(true);

    const rows = (worktreeId: string) =>
      importRekeys(x.d.store, worktreeId).map((r: ImportRekeyRecord) => [r.path, r.key, r.refused]);
    const keyOf = (path: string) => x.d.scheduler.keyIndex()?.key({ project: "", path });
    expect(rows(x.d.worktreeId)).toEqual(
      Array.from({ length: COUNT }, (_, i) => [fileName(i), keyOf(fileName(i)), null]),
    );
    expect(rows(y.d.worktreeId)).toEqual(
      Array.from({ length: COUNT }, (_, i) => [fileName(i), null, "list"]),
    );
    expect(importedPasses(x.d)).toBe(COUNT);
    expect(importedPasses(y.d)).toBe(0);
  });

  it("re-keys through squeal import with no daemon over the stored list and this worktree's declared inputs", async () => {
    const { bytes, a, y } = await deletedOnABranch();
    // A's daemon ran once, which records its environment, and stopped; B walked last.
    const before = await daemonOf(a, DEV, INPUTS);
    before.d.stopBeat();
    await before.d.scheduler.close();
    walkedLast(y.d.store, y.d.worktreeId);
    const file = join(a, "..", "results.json.gz");
    writeFileSync(file, bytes);
    const cli = io(a);
    expect(await importCommand([file], cli)).toBe(0);
    expect(cli.err).toEqual([]);
    expect(cli.out.join("")).toContain(`Re-keyed ${COUNT} of ${COUNT} test files`);

    const x = await daemonOf(a, DEV, INPUTS);
    expect(importedPasses(x.d)).toBe(COUNT);
    expect(x.d.runner.runs).toEqual([]);
  });
});
