import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { git } from "../hash/git-repo.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  CatchUpRunner,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";
import { groupPolicy, nodeTestGroup } from "./group-lanes-fixture.js";
import {
  drop,
  EXT_ONLY,
  NO_RECORDS,
  recordsOf,
  seeded,
  seen,
  startSide,
  touchSame,
} from "./start-touch-fixture.js";
import { installGraph, packagesRepo, SRC, T } from "./stored-packages-fixture.js";

/*
 * Row 025-65, repair 2 (the human, 2026-12-11: "Delete records instead";
 * review 025-w20-r2): the reconciliation that finds a path touched deletes
 * every stored record naming it, in the transaction that stores the path's
 * new stat. Inside the start, a file keyed or walked before the touch was
 * found is walked again or left unknown.
 */

const U = "test/u.test.ts";

describe("review 025-w20-r2 B1a: a walk before the runtime reconciliation", () => {
  it("cannot stand for a touch the runtime reconciliation finds later", SLOW, async () => {
    const files: CatchUpFile[] = [
      { path: T, ms: 1, imports: [SRC] },
      { path: U, ms: 1, imports: ["src/u.ts"] },
    ];
    const repo = catchUpRepo(files);
    git(repo.main, ["rm", "-q", "--cached", SRC]);
    writeFileSync(join(repo.main, ".gitignore"), `node_modules/\n${SRC}\n`);
    writeFileSync(join(repo.main, SRC), 'import "ext";\nimport "ext2";\n');
    installGraph(repo.main);
    git(repo.main, ["add", ".gitignore"]);
    git(repo.main, ["commit", "-qm", "ignored runtime-selected source"]);
    const policy = { runtimeFiles: [{ project: "", tests: [U], paths: [SRC] }] };
    const first = await startSide(repo, repo.main, { files, runMissing: true, policy });
    const old = first.key();
    await first.close();
    installGraph(repo.main, true);
    // `T`'s own touch makes it walk at once, before the runtime reconciliation finds `SRC` touched.
    touchSame(repo.main, T);
    const raced = await startSide(repo, repo.main, { files, policy, race: { mid: EXT_ONLY } });
    // Walked again once `SRC`'s touch is found: never left at the raced walk's key.
    expect(raced.walked().filter((path) => path === T)).toEqual([T, T]);
    expect(raced.key()).not.toBe(old);
    expect(raced.current()).toBe(false);
    await raced.close();
    const { side, ...next } = await seen(repo, repo.main, { files, policy });
    drop(side, LIST_PACKAGES_TABLE);
    const { side: _, ...control } = await seen(repo, repo.main, { files, policy });
    expect(control.current).toBe(false);
    expect(next.key).toBe(control.key);
    expect(next.current).toBe(control.current);
  });
});

describe("review 025-w20-r2 B1b: a deferred runner's kept files", () => {
  it("a deferred close leaves no raced record for an enabled restart", SLOW, async () => {
    const { repo } = await seeded();
    installGraph(repo.main, true);
    const raced = await startSide(repo, repo.main, { race: { mid: EXT_ONLY } });
    await raced.close();
    const deferred = await mixed(repo);
    // The deferred start walks no Vitest file, and the touch took `T`'s records all the same.
    expect(deferred.walked).toEqual([]);
    expect(recordsOf(deferred.side, T)).toEqual(NO_RECORDS);
    await deferred.side.scheduler.close();
    const { side, ...next } = await seen(repo, repo.main);
    drop(side, LIST_PACKAGES_TABLE);
    const { side: _, ...control } = await seen(repo, repo.main);
    expect(control.current).toBe(false);
    expect(next.walks).toBe(1);
    expect(next.key).toBe(control.key);
    expect(next.current).toBe(control.current);
  });
});

describe("the deletion and the stat are one transaction", () => {
  it(
    "a deletion that throws leaves the old stat: the next start finds the touch",
    SLOW,
    async () => {
      const repo = packagesRepo();
      const seed = await startSide(repo, repo.main, { runMissing: true });
      await seed.close();
      const stored = seed.side.store.fileHashes.get(seed.side.worktreeId, SRC);
      touchSame(repo.main, SRC);
      const conn = connectionOf(seed.side.store);
      conn.db.exec(`CREATE TRIGGER forget_fails BEFORE DELETE ON test_files
      BEGIN SELECT RAISE(ABORT, 'the deletion fails'); END`);
      await expect(startSide(repo, repo.main)).rejects.toThrow("the deletion fails");
      conn.db.exec("DROP TRIGGER forget_fails");
      expect(seed.side.store.fileHashes.get(seed.side.worktreeId, SRC)).toEqual(stored);
      expect(recordsOf(seed.side, T)).toMatchObject({ lists: 1, packages: 1 });
      const next = await startSide(repo, repo.main);
      await next.close();
      expect(next.walked()).toEqual([T]);
    },
  );
});

describe("row 025-65 repair 2 interleavings", () => {
  it("a batch naming the touched path arrives while the start's walk runs", SLOW, async () => {
    const repo = packagesRepo();
    const seed = await startSide(repo, repo.main, { runMissing: true });
    await seed.close();
    touchSame(repo.main, SRC);
    let batch: Promise<void> | null = null;
    const b = await startSide(repo, repo.main, {
      during: (path, s) => {
        if (batch === null && path === T) batch = s.fire(SRC);
      },
    });
    expect(batch).not.toBeNull();
    // The batch finds the stat the start stored: no second walk, and the walk's records stand.
    expect(b.walks()).toBe(1);
    await b.close();
    expect(recordsOf(b.side, T)).toMatchObject({ lists: 1, packages: 1 });
    const { side, ...next } = await seen(repo, repo.main);
    drop(side, "test_files");
    const { side: _, ...control } = await seen(repo, repo.main);
    expect(next).toEqual({ ...control, walks: 0 });
  });

  it(
    "another worktree starts after the deletion: it walks the shared file once, then not",
    SLOW,
    async () => {
      const repo = packagesRepo();
      const seed = await startSide(repo, repo.main, { runMissing: true });
      await seed.close();
      const beside = await startSide(repo, repo.other);
      await beside.close();
      expect(beside.walks()).toBe(0);
      touchSame(repo.main, SRC);
      // Main's walk fails: the shared list is gone and none replaced it.
      const failed = await startSide(repo, repo.main, { throwOn: T });
      await failed.close();
      expect(recordsOf(failed.side, T)).toEqual(NO_RECORDS);
      const other = await startSide(repo, repo.other);
      await other.close();
      expect(other.walked()).toEqual([T]);
      const again = await startSide(repo, repo.other);
      await again.close();
      expect(again.walks()).toBe(0);
    },
  );
});

/*
 * As `borrowed-list-deferred.test.ts`'s `mixed` (review 025-w20-r2's B1b
 * reproduction): Vitest at `manual` beside node:test at `edit`, Vitest's
 * walks recorded.
 */
const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "manual" };
const VITEST: readonly CatchUpFile[] = [
  { path: "test/a.test.ts", ms: 10, imports: ["src/core.ts"] },
  { path: "test/b.test.ts", ms: 10, imports: ["src/other.ts"] },
];
const NODE_TEST: CatchUpFile = {
  project: "nt",
  path: "nt/test/d.test.mjs",
  ms: 10,
  imports: ["src/core.ts"],
};

/** `runner` named `name`, as the daemon names its members, its closure calls recorded. */
function member(runner: CatchUpRunner, name: string, walked: string[]): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return name;
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      if (key === "closure") {
        return (ref: { path: string }) => {
          walked.push(ref.path);
          return value.call(target, ref) as unknown;
        };
      }
      return (...args: unknown[]) => value.apply(target, args) as unknown;
    },
  }) as RunnerAdapter;
}

async function mixed(repo: CatchUpRepo) {
  const walked: string[] = [];
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [UNIT, nodeTestGroup("n", "edit", "nt")] }),
  };
  const gate = new RunnerGate(() => policy);
  const slotDir = mkdtempSync(join(tmpdir(), "squeal-025-65-slot-"));
  onTestFinished(() => rmSync(slotDir, { recursive: true, force: true }));
  const side = catchUpSide(repo, repo.main, {
    files: [...VITEST, NODE_TEST],
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner(
        [
          member(new CatchUpRunner(VITEST), "vitest", walked),
          member(new CatchUpRunner([NODE_TEST]), "node-test", []),
        ],
        [],
        gate,
      ),
    scheduler: {
      slow: { slotDir, recheckMs: 50, cpus: () => 1, load: () => [0] },
      runnerGate: gate,
    },
  });
  await side.scheduler.start();
  await side.rest();
  return { side, walked };
}
