import { mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { PackageImport } from "../../src/core/types/runner.js";
import { type CatchUpRepo, type CatchUpSide, catchUpSide } from "./catch-up-fixture.js";
import {
  FILES,
  installGraph,
  packagesRepo,
  SRC,
  setImports,
  T,
} from "./stored-packages-fixture.js";

/*
 * Row 025-58, second repair (review 025-w18 B1): a walk's packages are
 * published with a view only where the view before the walk equals the view
 * after it, for the list the walk returned (`unchangedView`, `walk-view.ts`).
 * Each case edits what the walk reads inside the runner's awaited closure
 * callback, after the walk read it: the next start must answer as a walk
 * does, as the same start with the package records deleted answers.
 *
 * The install is review 025-w17 B1's: `ext@1` depends on `ext2@1`, both
 * direct, so importing `ext` alone or `ext` and `ext2` keys alike until only
 * the direct `ext2` moves to v2.
 */

type Selects = (root: string) => PackageImport[];

interface Start {
  readonly walks: number;
  readonly key: string | null | undefined;
  readonly current: boolean;
}

interface StartOptions {
  /** Runs inside each walk, after it read what it selects by. */
  readonly onWalk?: () => void;
  /** Runs every check once after the start, so `T` has a pass at its key. */
  readonly run?: boolean;
  /** Runs on the live daemon before it closes. */
  readonly live?: (side: CatchUpSide) => Promise<void>;
}

/** One lookup-only daemon start; `list` and `selects` are the walk. */
async function start(
  repo: CatchUpRepo,
  list: readonly string[],
  selects: Selects,
  { onWalk = () => {}, run = false, live }: StartOptions = {},
): Promise<Start & { side: CatchUpSide }> {
  let walks = 0;
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 1,
    policy: { baseline: { onStart: "lookup-only" } },
    wrapRunner: (runner) => {
      const environment = runner.environment.bind(runner);
      runner.environment = async () =>
        (await environment()).map((e) => ({ ...e, packages: { imports: [], builtins: [] } }));
      runner.closure = async (testFile) => {
        walks++;
        const imports = selects(repo.main);
        onWalk();
        return { testFile, paths: [...list], packages: { imports, builtins: [] } };
      };
      return runner;
    },
  });
  await side.scheduler.start();
  await side.quiet();
  if (run) {
    await side.scheduler.requestFullSuite();
    await expect.poll(() => side.current(T)).toBe(true);
    await side.quiet();
  }
  await live?.(side);
  const key = side.store.testFileKeys.list(side.worktreeId).find((k) => k.testFile.path === T)?.key;
  const answer = { walks, key, current: side.current(T), side };
  await side.scheduler.close();
  side.stopBeat();
  return answer;
}

/**
 * The race: a seeded pass at the old key, then `change` and a start whose
 * walk runs `during`; returns the next start and the same start with the
 * package records deleted (the control: what a walk here gives).
 */
async function race(
  repo: CatchUpRepo,
  list: readonly string[],
  selects: Selects,
  change: () => void,
  during: () => void,
): Promise<{ old: string | null | undefined; next: Start; walked: Start }> {
  const old = (await start(repo, list, selects, { run: true })).key;
  change();
  let once = false;
  const onWalk = () => {
    if (once) return;
    once = true;
    during();
  };
  const racing = await start(repo, list, selects, { onWalk });
  expect(racing.walks, "the racing start walks").toBeGreaterThan(0);
  const { side, ...next } = await start(repo, list, selects);
  connectionOf(side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
  const { side: _, ...walked } = await start(repo, list, selects);
  return { old, next, walked };
}

const SLOW = { timeout: 120_000 };
const ITEM = "data/item";

function itemAsFile(root: string): void {
  rmSync(join(root, ITEM), { recursive: true, force: true });
  mkdirSync(join(root, "data"), { recursive: true });
  writeFileSync(join(root, ITEM), "unused bytes\n");
}

function itemAsDirectory(root: string): void {
  rmSync(join(root, ITEM), { recursive: true, force: true });
  mkdirSync(join(root, ITEM), { recursive: true });
}

/** Review 025-w18 B1's walk: `ext` and `ext2` where `data/item` is a file, `ext` alone otherwise. */
const byItemKind: Selects = (root) =>
  (statSync(join(root, ITEM)).isFile() ? ["ext", "ext2"] : ["ext"]).map((name) => ({
    from: "src",
    name,
  }));

it(
  "B1: a directory entry's kind changed during the walk certifies no packages at the new view",
  SLOW,
  async () => {
    const repo = packagesRepo();
    installGraph(repo.main);
    itemAsFile(repo.main);
    const { old, next, walked } = await race(
      repo,
      [T, SRC, "data/"],
      byItemKind,
      () => {
        installGraph(repo.main, true);
        itemAsDirectory(repo.main);
      },
      () => itemAsFile(repo.main),
    );
    expect(walked, "control: a walk here gives another key, the old pass stale").toMatchObject({
      walks: 1,
      current: false,
    });
    expect(walked.key).not.toBe(old);
    expect(next, "never the old pass current at another walk's key").toMatchObject({
      walks: 1,
      key: walked.key,
      current: false,
    });
  },
);

it(
  "B1 control: a walk naming a listing, unchanged, is certified at the start after its first",
  SLOW,
  async () => {
    const repo = packagesRepo();
    installGraph(repo.main);
    itemAsFile(repo.main);
    const list = [T, SRC, "data/"];
    const seeded = (await start(repo, list, byItemKind, { run: true })).key;
    expect(
      (await start(repo, list, byItemKind)).walks,
      "the start that certifies the listing",
    ).toBe(1);
    expect(await start(repo, list, byItemKind)).toMatchObject({
      walks: 0,
      key: seeded,
      current: true,
    });
  },
);

/** The package view `T`'s list holds in the store; `null` where none does. */
function packageView(side: CatchUpSide): unknown {
  const row = connectionOf(side.store).get(
    `SELECT view FROM ${LIST_PACKAGES_TABLE} WHERE path = ?`,
    T,
  );
  return row?.view ?? null;
}

/**
 * A refinement's walk (`applyRunnerPart`): an edit of `SRC` on the live
 * daemon re-walks `T`; `during` runs inside that walk. Returns the package
 * view stored once the refinement settled.
 */
async function refinementView(during: (root: string) => void): Promise<unknown> {
  const repo = packagesRepo();
  installGraph(repo.main);
  itemAsDirectory(repo.main);
  const list = [T, SRC, "data/"];
  await start(repo, list, byItemKind, { run: true });
  await start(repo, list, byItemKind);
  let refining = false;
  let stored: unknown;
  const onWalk = () => {
    if (!refining) return;
    refining = false;
    during(repo.main);
  };
  const live = async (side: CatchUpSide) => {
    expect(packageView(side), "certified before the edit").not.toBeNull();
    refining = true;
    await side.edit("watch", SRC);
    await side.quiet();
    expect(refining, "the edit's refinement walked").toBe(false);
    stored = packageView(side);
  };
  await start(repo, list, byItemKind, { onWalk, live });
  return stored;
}

it("a refinement's walk whose listing changed during it leaves no package view", SLOW, async () => {
  expect(await refinementView(itemAsFile)).toBeNull();
});

it(
  "control: a refinement's walk with nothing changed during it stores its packages' view",
  SLOW,
  async () => {
    expect(await refinementView(() => {})).not.toBeNull();
  },
);

/** The packages the walk reads from `SRC`; none where it is no file. */
const bySource: Selects = (root) => {
  let text: string;
  try {
    text = readFileSync(join(root, SRC), "utf8");
  } catch {
    return [];
  }
  return [...text.matchAll(/^import "([^"]+)";$/gm)].map((m) => ({
    from: "src",
    name: m[1] ?? "",
  }));
};

const EDITS = {
  edit: (root: string) => setImports(root, "ext", "ext2"),
  "atomic replace": (root: string) => {
    const replacement = join(root, `${SRC}.replacement`);
    writeFileSync(replacement, 'import "ext";\nimport "ext2";\n');
    renameSync(replacement, join(root, SRC));
  },
  delete: (root: string) => rmSync(join(root, SRC)),
  directory: (root: string) => {
    rmSync(join(root, SRC));
    mkdirSync(join(root, SRC));
  },
  "absent to file": (root: string) => setImports(root, "ext", "ext2"),
} as const;

for (const [name, during] of Object.entries(EDITS)) {
  it(
    `the listed file: ${name} during the walk keys as a walk does (review 025-w18 scope check)`,
    SLOW,
    async () => {
      const repo = packagesRepo();
      installGraph(repo.main);
      const absent = name === "absent to file";
      if (absent) rmSync(join(repo.main, SRC));
      else setImports(repo.main, "ext", "ext2");
      const { next, walked } = await race(
        repo,
        [T, SRC],
        bySource,
        () => {
          installGraph(repo.main, true);
          if (!absent) setImports(repo.main, "ext");
        },
        () => during(repo.main),
      );
      expect(walked.walks, "control walks").toBe(1);
      expect(next.key, "the stored packages agree with a walk").toBe(walked.key);
      expect(next.current).toBe(walked.current);
    },
  );
}
