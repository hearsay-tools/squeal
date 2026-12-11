import { mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { PackageImport } from "../../src/core/types/runner.js";
import { aged } from "./aged-dirs.js";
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
 * Row 025-58, rebuilt on row 025-65's rule. Reviews 025-w18 B1 and 025-58-r2
 * B1: a walk reads a listed directory while an entry is in another state,
 * and its packages are published. The snapshot the start read before the
 * walk is what the record names (`StartListings`), and the next start's
 * touch check is what guards it: a moved directory identity at the same
 * view, or a touched entry, deletes the records. Each case's next start
 * must answer as a walk does, as the same start with the package records
 * deleted answers (the control).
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
  /** Runs inside each walk, before it reads what it selects by. */
  readonly beforeRead?: () => void;
  /** Runs inside each walk, after it read what it selects by. */
  readonly afterRead?: () => void;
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
  { beforeRead = () => {}, afterRead = () => {}, run = false, live }: StartOptions = {},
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
        beforeRead();
        const imports = selects(repo.main);
        afterRead();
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
 * walk runs `during` once; returns the next start and the same start with
 * the package records deleted (the control: what a walk here gives). The
 * tree is aged before the seed and after `change`, never after the race.
 */
async function race(
  repo: CatchUpRepo,
  list: readonly string[],
  selects: Selects,
  change: () => void,
  during: Pick<StartOptions, "beforeRead" | "afterRead">,
): Promise<{ old: string | null | undefined; next: Start; walked: Start }> {
  aged(repo.main);
  const old = (await start(repo, list, selects, { run: true })).key;
  // The start that reads the listing, so the racing start reads it before its walk.
  await start(repo, list, selects);
  change();
  aged(repo.main);
  let armed = true;
  const racing = await start(repo, list, selects, {
    beforeRead: () => {
      if (armed) during.beforeRead?.();
    },
    afterRead: () => {
      if (armed) during.afterRead?.();
      armed = false;
    },
  });
  expect(racing.walks, "the racing start walks").toBeGreaterThan(0);
  const { side, ...next } = await start(repo, list, selects);
  connectionOf(side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
  const { side: _, ...walked } = await start(repo, list, selects);
  return { old, next, walked };
}

/** The next start matches its control, which a walk here answers with another key. */
function matchesControl(
  { old, next, walked }: Awaited<ReturnType<typeof race>>,
  stale = true,
): void {
  expect(walked.walks, "control walks").toBe(1);
  if (stale) {
    expect(walked.key, "control: a walk here gives another key").not.toBe(old);
    expect(walked.current, "control: the old pass stale").toBe(false);
  }
  expect(next, "the next start answers as a walk does").toMatchObject({
    walks: 1,
    key: walked.key,
    current: walked.current,
  });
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

const LIST = [T, SRC, "data/"];

it(
  "review 025-w18 B1: an entry's kind changed back during the walk keys as a walk does",
  SLOW,
  async () => {
    const repo = packagesRepo();
    installGraph(repo.main);
    itemAsFile(repo.main);
    const result = await race(
      repo,
      LIST,
      byItemKind,
      () => {
        installGraph(repo.main, true);
        itemAsDirectory(repo.main);
      },
      { afterRead: () => itemAsFile(repo.main) },
    );
    matchesControl(result);
  },
);

/*
 * Review 025-58-r2 B1: equal views before and after the walk, an
 * intermediate state read in between. With `data/item` tracked, the swap
 * touches the entry (rule part 1) and moves the directory's identity (part
 * 2); ignored, the directory's identity alone finds it.
 */
for (const ignored of [false, true]) {
  it(
    `review 025-58-r2 B1: file, empty directory during the walk, file again${ignored ? ", the entry ignored" : ""}`,
    SLOW,
    async () => {
      const repo = packagesRepo();
      if (ignored) writeFileSync(join(repo.main, ".gitignore"), "node_modules/\ndata/item\n");
      installGraph(repo.main);
      itemAsFile(repo.main);
      const result = await race(repo, LIST, byItemKind, () => installGraph(repo.main, true), {
        beforeRead: () => itemAsDirectory(repo.main),
        afterRead: () => itemAsFile(repo.main),
      });
      matchesControl(result);
    },
  );
}

it(
  "control: a walk naming a listing, unchanged, is proven at the start after the one that reads it",
  SLOW,
  async () => {
    const repo = packagesRepo();
    installGraph(repo.main);
    itemAsFile(repo.main);
    aged(repo.main);
    const seeded = (await start(repo, LIST, byItemKind, { run: true })).key;
    expect((await start(repo, LIST, byItemKind)).walks, "the start that reads the listing").toBe(1);
    expect(await start(repo, LIST, byItemKind)).toMatchObject({
      walks: 0,
      key: seeded,
      current: true,
    });
  },
);

/**
 * A refinement's walk (`applyRunnerPart`): an edit of `SRC` on the live
 * daemon re-walks `T`; `during` runs inside that walk, after its read. The
 * next start, and its control, after the daemon closes.
 */
async function refinement(during: (root: string) => void) {
  const repo = packagesRepo();
  installGraph(repo.main);
  itemAsDirectory(repo.main);
  aged(repo.main);
  await start(repo, LIST, byItemKind, { run: true });
  await start(repo, LIST, byItemKind);
  let refining = false;
  const afterRead = () => {
    if (!refining) return;
    refining = false;
    during(repo.main);
  };
  const live = async (side: CatchUpSide) => {
    refining = true;
    await side.edit("watch", SRC);
    await side.quiet();
    expect(refining, "the edit's refinement walked").toBe(false);
  };
  await start(repo, LIST, byItemKind, { afterRead, live });
  const { side, ...next } = await start(repo, LIST, byItemKind);
  connectionOf(side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
  const { side: _, ...walked } = await start(repo, LIST, byItemKind);
  return { next, walked };
}

it(
  "a refinement's walk whose listing changed during it: the next start keys as a walk does",
  SLOW,
  async () => {
    const { next, walked } = await refinement(itemAsFile);
    expect(walked.walks).toBe(1);
    expect(next).toMatchObject({ walks: 1, key: walked.key, current: walked.current });
  },
);

it(
  "a refinement's walk whose entry swapped and back: the next start keys as a walk does",
  SLOW,
  async () => {
    const { next, walked } = await refinement((root) => {
      itemAsFile(root);
      itemAsDirectory(root);
    });
    expect(walked.walks).toBe(1);
    expect(next).toMatchObject({ walks: 1, key: walked.key, current: walked.current });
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
        { afterRead: () => during(repo.main) },
      );
      expect(walked.walks, "control walks").toBe(1);
      expect(next.key, "the stored packages agree with a walk").toBe(walked.key);
      expect(next.current).toBe(walked.current);
    },
  );
}
