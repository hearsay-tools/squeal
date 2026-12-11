import {
  mkdirSync,
  readdirSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";
import { OWN_WALKS_TABLE } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { Policy } from "../../src/core/types/policy.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { writeInstall } from "../keys/install.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";

/*
 * Row 025-58 (spec 025 D21): a test file whose list names a directory
 * (`data/`, a listing path) and a resolution candidate absent here
 * (`src/gone.ts`), with no writing walk stored: row 011-487's rule leaves it
 * unproven at every start, as the 13 files of `research/restart-profile-after.md`
 * were. Before this row its own walk was never recorded, since the stat
 * cache lists no directory; now the second unchanged start walks it no more.
 * Real store, keying and scheduler; a runner whose walk returns that list.
 */

const T = "test/a.test.ts";
const GONE = "src/gone.ts";
const DIR = "data";
const FILES: CatchUpFile[] = [{ path: T, ms: 1, imports: [] }];
const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };

interface Started {
  /** The walks the start asked the runner for. */
  readonly walks: number;
  /** This repository's own-walk records after the start. */
  readonly records: number;
}

/**
 * Ages every directory under `root` (`.git` aside) changed in the last few
 * seconds, as a directory edited well before a start is: a start that reads
 * a listed directory changed within `RACY_WINDOW_MS` cannot tell a later
 * same-tick change from none, so the next start walks its lists (row 025-58,
 * `listing-snapshot.test.ts`). Setting the times moves the identity too, so
 * a test edits, then ages, then starts.
 */
export function aged(root: string): void {
  const past = new Date(Date.now() - 60_000);
  const visit = (dir: string) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.isDirectory() && !entry.isSymbolicLink() && entry.name !== ".git") {
        visit(join(dir, entry.name));
      }
    }
    if (Date.now() - statSync(dir).mtimeMs < 5_000) utimesSync(dir, past, past);
  };
  visit(root);
}

/** A start of `root` to its quiet point, then its close; `during` runs inside each walk. */
async function start(
  repo: CatchUpRepo,
  root: string,
  policy: Partial<Policy>,
  during?: () => void,
): Promise<Started> {
  aged(root);
  let walks = 0;
  const side = catchUpSide(repo, root, {
    files: FILES,
    hostSlots: 1,
    policy,
    wrapRunner: (runner) => {
      runner.closure = async (testFile) => {
        walks++;
        during?.();
        return { testFile, paths: [T, GONE, `${DIR}/`] };
      };
      return runner;
    },
  });
  await side.scheduler.start();
  await side.quiet();
  await side.scheduler.close();
  side.stopBeat();
  const conn = connectionOf(side.store);
  const table = conn.get("SELECT 1 AS found FROM sqlite_master WHERE name = ?", OWN_WALKS_TABLE);
  const records = table === null ? 0 : conn.all(`SELECT 1 FROM ${OWN_WALKS_TABLE}`).length;
  return { walks, records };
}

/** A repository whose `data/` holds two committed names, run once, then one start that records. */
async function recorded() {
  const repo = catchUpRepo(FILES, [`${DIR}/one.txt`, `${DIR}/two.txt`]);
  expect((await start(repo, repo.main, RUN_MISSING)).walks, "no stored list").toBe(1);
  const second = await start(repo, repo.main, LOOKUP_ONLY);
  expect(second.walks, "unproven by row 011-487's rule: walked, the list unchanged").toBe(1);
  expect(second.records, "the walk is recorded: the list has a view").toBe(1);
  return repo;
}

const at = (root: string, name: string) => join(root, DIR, name);

describe("a list naming a directory the stat cache has not listed (row 025-58)", SLOW, () => {
  it("is proven at the second no-change start, and after", async () => {
    const repo = await recorded();
    for (const round of [3, 4]) {
      expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, `start ${round}`).toBe(0);
    }
  });

  it("an entry added or removed forces a walk, even where a result at the key it returns to stands", async () => {
    const repo = await recorded();
    writeFileSync(at(repo.main, "three.txt"), "x\n");
    // Run with three names: a pass now stands at both keys, and the walk is recorded at three names.
    expect((await start(repo, repo.main, RUN_MISSING)).walks, "added").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "recorded at three").toBe(0);
    rmSync(at(repo.main, "three.txt"));
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "removed: two names' key hits").toBe(
      1,
    );
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "recorded at two again").toBe(0);
    writeFileSync(at(repo.main, "three.txt"), "x\n");
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "added back: three's key hits").toBe(
      1,
    );
  });

  it("the directory deleted, or a file at its path, forces a walk", async () => {
    const repo = await recorded();
    rmSync(join(repo.main, DIR), { recursive: true });
    // Run here, so the next start's lookup hits at the new key: a miss is walked by its recheck.
    expect((await start(repo, repo.main, RUN_MISSING)).walks, "deleted").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "recorded absent").toBe(0);
    writeFileSync(join(repo.main, DIR), "a file\n");
    // Aged as `aged` ages a directory: the start reads its identity, not racy.
    utimesSync(join(repo.main, DIR), new Date(Date.now() - 60_000), new Date(Date.now() - 60_000));
    // The key lists a file there as absent; the view reads its kind (review 025-w17 B2).
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "a file there").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "recorded a file").toBe(0);
  });

  it("an entry added while the recording walk runs: the next start walks, and the record proves nothing", async () => {
    const repo = catchUpRepo(FILES, [`${DIR}/one.txt`, `${DIR}/two.txt`]);
    await start(repo, repo.main, RUN_MISSING);
    let once = true;
    const during = await start(repo, repo.main, LOOKUP_ONLY, () => {
      if (once) writeFileSync(at(repo.main, "three.txt"), "x\n");
      once = false;
    });
    expect(during.walks).toBeGreaterThan(0);
    // Row 025-58 rebuilt: the record names the view the start read before the walk, which no
    // longer stands; no before/after comparison, the next start's view is what declines it.
    expect(during.records, "stamped with the view before the walk").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "the view moved").toBe(1);
    // Removed again: the names the record was stamped with, at a moved identity: touched.
    rmSync(at(repo.main, "three.txt"));
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "back to the stamped names").toBe(1);
  });

  it("another worktree's write, its directory holding other names, is walked here", async () => {
    const repo = await recorded();
    mkdirSync(join(repo.other, DIR), { recursive: true });
    writeFileSync(at(repo.other, "other.txt"), "x\n");
    expect((await start(repo, repo.other, RUN_MISSING)).walks, "the other worktree").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "its write of the row").toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "this worktree's own again").toBe(0);
  });

  it("another branch's commit of a name, checked out here, is walked", async () => {
    const repo = await recorded();
    git(repo.other, ["checkout", "-qb", "b"]);
    writeFileSync(at(repo.other, "branch.txt"), "x\n");
    git(repo.other, ["add", "-A"]);
    git(repo.other, ["commit", "-qm", "b: a name in data"]);
    expect((await start(repo, repo.other, RUN_MISSING)).walks).toBe(1);
    git(repo.main, ["merge", "-q", "--ff-only", "b"]);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "the branch's name here").toBe(1);
  });

  it("a package change forces a walk (review 0.1.785 B1)", async () => {
    const repo = catchUpRepo(FILES, [`${DIR}/one.txt`, `${DIR}/two.txt`]);
    writeInstall(repo.main, { "node_modules/ext": { version: "1.0.0" } });
    await start(repo, repo.main, RUN_MISSING);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).records).toBe(1);
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "unchanged").toBe(0);
    writeInstall(repo.main, { "node_modules/ext": { version: "2.0.0" } });
    expect((await start(repo, repo.main, LOOKUP_ONLY)).walks, "another install").toBe(1);
  });
});

/*
 * Review 025-w17 B2: a view of names alone let a walk that selects entries by
 * kind go unwalked. `data/item.ts` starts as an empty directory; the walk
 * lists `data/` and adds `data/item.ts` only when it reads as a regular file.
 * `src/gone.ts` is absent here, so row 011-487's rule alone never proves the
 * list. Reviews 025-w17-r2 B2 and B3: walks that resolve a symlink to its
 * real path. Each reviewer's probe is kept with its control, which deletes
 * only the own-walk records and so walks.
 */
const ITEM = `${DIR}/item.ts`;

/** The paths a walk of `T` at `root` returns. */
type Walk = (root: string) => readonly string[];

const byKind: Walk = (root) => {
  const file = statSync(join(root, ITEM), { throwIfNoEntry: false })?.isFile() === true;
  return [T, GONE, `${DIR}/`, ...(file ? [ITEM] : [])];
};

interface Kinded {
  readonly walks: number;
  /** The test file's key in this worktree after the start. */
  readonly key: string | null | undefined;
  /** Whether its checks read current. */
  readonly current: boolean;
  /** Deletes every own-walk record in the store: the control's start then walks. */
  readonly forget: () => void;
}

/** A lookup-only start of `root` whose runner walks as `walk`; `run` runs the test once. */
async function startWith(
  repo: CatchUpRepo,
  root: string,
  walk: Walk,
  run = false,
): Promise<Kinded> {
  aged(root);
  let walks = 0;
  const side = catchUpSide(repo, root, {
    files: FILES,
    hostSlots: 1,
    policy: LOOKUP_ONLY,
    wrapRunner: (runner) => {
      runner.closure = async (testFile) => {
        walks++;
        return { testFile, paths: [...walk(root)] };
      };
      // A failing run, if any ran, would show an old pass replaced.
      if (!run) runner.failing.add(T);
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
  const key = side.store.testFileKeys.list(side.worktreeId).find((k) => k.testFile.path === T)?.key;
  const current = side.current(T);
  await side.scheduler.close();
  side.stopBeat();
  const forget = () => {
    const conn = connectionOf(side.store);
    // A list a symlink is about records nothing, so the table may never have been made.
    if (conn.get("SELECT 1 FROM sqlite_master WHERE name = ?", OWN_WALKS_TABLE) !== null)
      conn.run(`DELETE FROM ${OWN_WALKS_TABLE}`);
  };
  return { walks, key, current, forget };
}

/** A pass at the first state, its unchanged walk recorded and proven; returns the pass's key. */
async function provenAt(repo: CatchUpRepo, walk: Walk): Promise<string | null | undefined> {
  const { key } = await startWith(repo, repo.main, walk, true);
  expect((await startWith(repo, repo.main, walk)).walks, "the start that records").toBe(1);
  const steady = await startWith(repo, repo.main, walk);
  expect(steady.walks, "proven").toBe(0);
  expect(steady.current, "the pass stands").toBe(true);
  expect(steady.key).toBe(key);
  return key;
}

/** A pass at the first state whose list a symlink is about: walked at every start, never proven. */
async function walkedAt(repo: CatchUpRepo, walk: Walk): Promise<string | null | undefined> {
  const { key } = await startWith(repo, repo.main, walk, true);
  for (const round of [2, 3]) {
    const steady = await startWith(repo, repo.main, walk);
    expect(steady.walks, `start ${round}: a symlink gives no view, walked`).toBe(1);
    expect(steady.current, "the pass stands").toBe(true);
    expect(steady.key).toBe(key);
  }
  return key;
}

/** After the change: a start, then a control start with no own-walk record; both walk to a new key. */
async function afterChange(repo: CatchUpRepo, walk: Walk, old: string | null | undefined) {
  const changed = await startWith(repo, repo.main, walk);
  changed.forget();
  const control = await startWith(repo, repo.main, walk);
  expect(control.walks, "control: no record, walked").toBe(1);
  expect(control.key, "control: the walk returns another list").not.toBe(old);
  expect(control.current, "control: the old pass is stale").toBe(false);
  expect(changed.walks, "walked").toBe(1);
  expect(changed.key).toBe(control.key);
  expect(changed.current, "never the old pass current at another walk's key").toBe(false);
}

describe("an entry's kind is part of a listing's view (review 025-w17 B2)", SLOW, () => {
  it("an empty directory replaced by a file of its name forces a walk", async () => {
    const repo = catchUpRepo(FILES);
    mkdirSync(join(repo.main, ITEM), { recursive: true });
    const old = await provenAt(repo, byKind);
    rmSync(join(repo.main, ITEM), { recursive: true });
    writeFileSync(join(repo.main, ITEM), "export const value = 2;\n");
    await afterChange(repo, byKind, old);
  });

  it("control: the same names and kinds, made again, walk once at the same key", async () => {
    const repo = catchUpRepo(FILES);
    mkdirSync(join(repo.main, ITEM), { recursive: true });
    const old = await provenAt(repo, byKind);
    // Emptied and made again: equal names, equal kinds, the directory's identity moved (row
    // 025-58 rebuilt: touched, its records deleted), so walked once; the walk keys as before.
    rmSync(join(repo.main, ITEM), { recursive: true });
    mkdirSync(join(repo.main, ITEM));
    const again = await startWith(repo, repo.main, byKind);
    expect(again.walks).toBe(1);
    expect(again.key).toBe(old);
    expect(again.current).toBe(true);
  });

  it("a symlink entry is walked at every start; retargeted from a directory to a file, walked", async () => {
    const repo = catchUpRepo(FILES, ["src/real.ts"]);
    mkdirSync(join(repo.main, "src/real-dir"), { recursive: true });
    mkdirSync(join(repo.main, DIR), { recursive: true });
    symlinkSync("../src/real-dir", join(repo.main, ITEM));
    const old = await walkedAt(repo, byKind);
    rmSync(join(repo.main, ITEM));
    symlinkSync("../src/real.ts", join(repo.main, ITEM));
    await afterChange(repo, byKind, old);
  });
});

/** The path under `root` that `path` resolves to, as a walk resolving canonical files names it. */
const canonical = (root: string, path: string) =>
  relative(realpathSync(root), realpathSync(join(root, path)));

describe("a symlink partway along a listed path (review 025-w17-r2 B2)", SLOW, () => {
  // The walk lists `link/subdir/` lexically and its file by the canonical path.
  const throughLink: Walk = (root) => [
    T,
    GONE,
    "link/subdir/",
    canonical(root, "link/subdir/dep.ts"),
  ];

  it("retargeted between directories of equal entries, the walk is not skipped", async () => {
    const repo = catchUpRepo(FILES, ["a/subdir/dep.ts", "b/subdir/dep.ts"]);
    symlinkSync("a", join(repo.main, "link"));
    const old = await walkedAt(repo, throughLink);
    rmSync(join(repo.main, "link"));
    symlinkSync("b", join(repo.main, "link"));
    await afterChange(repo, throughLink, old);
  });

  it("control: the same walk over plain directories is proven", async () => {
    const repo = catchUpRepo(FILES, ["a/subdir/dep.ts"]);
    await provenAt(repo, () => [T, GONE, "a/subdir/", "a/subdir/dep.ts"]);
  });
});

describe("newline-bearing names and symlink targets (review 025-w17-r2 B3)", SLOW, () => {
  // `data/a` is a symlink to a file; the walk lists `data/` and the file it resolves to.
  const throughEntry: Walk = (root) => [T, GONE, `${DIR}/`, canonical(root, `${DIR}/a`)];
  const LONG = "foo\nbar";

  it("state C's pass is not read current at state B, whose old encoding equalled state A's", async () => {
    const repo = catchUpRepo(FILES, ["foo", LONG]);
    const link = (target: string) => {
      rmSync(at(repo.main, "a"), { force: true });
      symlinkSync(`../${target}`, at(repo.main, "a"));
    };
    mkdirSync(join(repo.main, DIR), { recursive: true });
    // State C: `a` -> `foo\nbar`, beside `bar\nz`.
    link(LONG);
    writeFileSync(at(repo.main, "bar\nz"), "x\n");
    const old = await walkedAt(repo, throughEntry);
    // State A: `bar\nz` renamed `z`; one start walks it.
    renameSync(at(repo.main, "bar\nz"), at(repo.main, "z"));
    expect((await startWith(repo, repo.main, throughEntry)).walks, "state A").toBe(1);
    // State B: `a` -> `foo`, `z` renamed `bar\nz` again.
    link("foo");
    renameSync(at(repo.main, "z"), at(repo.main, "bar\nz"));
    await afterChange(repo, throughEntry, old);
  });
});
