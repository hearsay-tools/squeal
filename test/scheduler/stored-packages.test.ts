import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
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
