import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { SCHEMA_VERSION } from "../../src/core/store/schema.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { PackageImport } from "../../src/core/types/runner.js";
import { git } from "../hash/git-repo.js";
import { writeInstall } from "../keys/install.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  type CatchUpSide,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";

/*
 * Row 025-59 (spec 025 D22, was row 026-69): a stored closure carries the
 * packages of the walk that wrote its list, so a start keys a file whose
 * packages are keyed per test file as its walk would, and its first lookup
 * hits with no recheck walk. A generic fixture: an npm install with a
 * package graph, an environment that imports no package (so each test file
 * keys by its own packages), and a runner whose walk reads each listed
 * source's `import "<name>"` lines as package imports.
 */

const T = "test/a.test.ts";
const SRC = "src/a.ts";
const FILES: CatchUpFile[] = [{ path: T, ms: 1, imports: [SRC] }];

/** The package imports the walk reads from `root`'s `SRC` now. */
function packagesIn(root: string): PackageImport[] {
  const text = readFileSync(join(root, SRC), "utf8");
  return [...text.matchAll(/^import "([^"]+)";$/gm)].map((m) => ({
    from: "src",
    name: m[1] ?? "",
  }));
}

function install(root: string, ext: string, other = "1.0.0"): void {
  writeInstall(root, {
    "node_modules/ext": { version: ext },
    "node_modules/ext2": { version: "1.0.0" },
    "node_modules/other": { version: other },
  });
}

interface Start {
  readonly side: CatchUpSide;
  /** The walks of `T` this start asked for. */
  walks(): number;
  key(): string | null | undefined;
  close(): Promise<void>;
}

/** One daemon start of `root`'s worktree; the walk reads `SRC` as it is when asked. */
async function start(
  repo: CatchUpRepo,
  root: string,
  onWalk: () => void = () => {},
): Promise<Start> {
  let walked = 0;
  const side = catchUpSide(repo, root, {
    files: FILES,
    hostSlots: 1,
    policy: { baseline: { onStart: "lookup-only" } },
    wrapRunner: (runner) => {
      const env = runner.environment.bind(runner);
      runner.environment = async () =>
        (await env()).map((e) => ({ ...e, packages: { imports: [], builtins: [] } }));
      runner.closure = async (testFile) => {
        walked++;
        const imports = packagesIn(root);
        onWalk();
        return { testFile, paths: [T, SRC], packages: { imports, builtins: [] } };
      };
      return runner;
    },
  });
  await side.scheduler.start();
  await side.quiet();
  return {
    side,
    walks: () => walked,
    key: () =>
      side.store.testFileKeys.list(side.worktreeId).find((k) => k.testFile.path === T)?.key,
    close: async () => {
      await side.scheduler.close();
      side.stopBeat();
    },
  };
}

/** A start that runs everything once, so `T` has a result at its key. */
async function fullRun(repo: CatchUpRepo, root: string): Promise<string | null | undefined> {
  const run = await start(repo, root);
  await run.side.scheduler.requestFullSuite();
  await expect.poll(() => run.side.current(T)).toBe(true);
  await run.side.quiet();
  const key = run.key();
  await run.close();
  return key;
}

function setImports(root: string, ...names: string[]): void {
  writeFileSync(join(root, SRC), names.map((n) => `import "${n}";\n`).join(""));
}

/** `repo` with `SRC` importing `ext`, installed in both worktrees, committed. */
function packagesRepo(): CatchUpRepo {
  const repo = catchUpRepo(FILES);
  for (const root of [repo.main, repo.other]) {
    install(root, "1.0.0");
    setImports(root, "ext");
  }
  git(repo.main, ["commit", "-qam", "imports ext"]);
  git(repo.other, ["reset", "-q", "--hard", "main"]);
  return repo;
}

const SLOW = { timeout: 60_000 };

it(
  "a no-change restart keys a per-file-keyed list from the store and walks nothing",
  SLOW,
  async () => {
    const repo = packagesRepo();
    const walked = await fullRun(repo, repo.main);
    expect(walked).toBeTruthy();
    const again = await start(repo, repo.main);
    expect({ walks: again.walks(), key: again.key(), current: again.side.current(T) }).toEqual({
      walks: 0,
      key: walked,
      current: true,
    });
    const row = connectionOf(again.side.store).get(
      `SELECT packages FROM ${LIST_PACKAGES_TABLE} WHERE path = ?`,
      T,
    );
    expect(JSON.parse(String(row?.packages)).imports).toEqual([{ from: "src", name: "ext" }]);
  },
);

/** `T`'s key as a walk here gives it: the stored packages dropped, so the start's recheck walks. */
async function walkedKeyOf(repo: CatchUpRepo, root: string): Promise<string | null | undefined> {
  const probe = await start(repo, root);
  await probe.close();
  connectionOf(probe.side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
  const walked = await start(repo, root);
  expect(walked.walks()).toBe(1);
  const key = walked.key();
  await walked.close();
  return key;
}

it(
  "another worktree's walk of the same commit gives this worktree its key with no walk",
  SLOW,
  async () => {
    const repo = packagesRepo();
    const theirs = await fullRun(repo, repo.other);
    const ours = await start(repo, repo.main);
    expect({ walks: ours.walks(), key: ours.key(), current: ours.side.current(T) }).toEqual({
      walks: 0,
      key: theirs,
      current: true,
    });
    await ours.close();
    expect(await walkedKeyOf(repo, repo.main)).toBe(theirs);
  },
);

it("another branch's list and packages key nothing here they would not walk to", SLOW, async () => {
  const repo = packagesRepo();
  const ours = await fullRun(repo, repo.main);
  // The other branch imports `ext2`: same list, other packages, written last.
  setImports(repo.other, "ext2");
  git(repo.other, ["commit", "-qam", "imports ext2"]);
  const theirs = await fullRun(repo, repo.other);
  expect(theirs).not.toBe(ours);
  const back = await start(repo, repo.main);
  expect({ walks: back.walks(), key: back.key(), current: back.side.current(T) }).toEqual({
    walks: 1,
    key: ours,
    current: true,
  });
  await back.close();
  // And the other way: its row is ours again, and its own walk's key is its result's.
  const there = await start(repo, repo.other);
  expect({ walks: there.walks(), key: there.key(), current: there.side.current(T) }).toEqual({
    walks: 1,
    key: theirs,
    current: true,
  });
  await there.close();
});

it(
  "a change of the file's own package re-keys it; another package's keeps its key",
  SLOW,
  async () => {
    const repo = packagesRepo();
    const first = await fullRun(repo, repo.main);
    install(repo.main, "1.0.0", "2.0.0");
    const unrelated = await start(repo, repo.main);
    expect({
      walks: unrelated.walks(),
      key: unrelated.key(),
      current: unrelated.side.current(T),
    }).toEqual({
      walks: 0,
      key: first,
      current: true,
    });
    await unrelated.close();
    install(repo.main, "2.0.0", "2.0.0");
    const own = await start(repo, repo.main);
    const key = own.key();
    expect(key).toBeTruthy();
    expect(key).not.toBe(first);
    expect(own.side.current(T)).toBe(false);
    await own.close();
    expect(await walkedKeyOf(repo, repo.main)).toBe(key);
  },
);

it(
  "an edit while the start walks leaves no packages that key the edited bytes as a walk would not",
  SLOW,
  async () => {
    const repo = packagesRepo();
    const withExt = await fullRun(repo, repo.main);
    setImports(repo.main, "ext2");
    const withExt2 = await fullRun(repo, repo.main);
    expect(withExt2).not.toBe(withExt);
    // Back to `ext` with no daemon; the start's walk reads it, then the file moves to `ext2` again.
    setImports(repo.main, "ext");
    let edited = false;
    const racing = await start(repo, repo.main, () => {
      if (edited) return;
      edited = true;
      setImports(repo.main, "ext2");
    });
    expect(racing.walks()).toBeGreaterThan(0);
    await racing.close();
    const next = await start(repo, repo.main);
    expect({ key: next.key(), current: next.side.current(T) }).toEqual({
      key: withExt2,
      current: true,
    });
    await next.close();
    expect(await walkedKeyOf(repo, repo.main)).toBe(withExt2);
  },
);

it("a later write of the row by a release that keeps no packages ends them", SLOW, async () => {
  const repo = packagesRepo();
  const walked = await fullRun(repo, repo.main);
  const probe = await start(repo, repo.main);
  await probe.close();
  const conn = connectionOf(probe.side.store);
  // As an earlier release writes it: the same list, its own time, no packages.
  conn.run("UPDATE test_files SET updated_at = updated_at + 1 WHERE project = '' AND path = ?", T);
  expect(probe.side.store.schemaVersion).toBe(SCHEMA_VERSION);
  const after = await start(repo, repo.main);
  expect({ walks: after.walks(), key: after.key(), current: after.side.current(T) }).toEqual({
    walks: 1,
    key: walked,
    current: true,
  });
  await after.close();
});
