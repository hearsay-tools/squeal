import { mkdirSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { aged } from "./aged-dirs.js";
import type { CatchUpSide } from "./catch-up-fixture.js";
import { type CatchUpFile, type CatchUpRepo, catchUpRepo } from "./catch-up-fixture.js";
import {
  matchesControl,
  race,
  start as raceStart,
  type Selects,
  SLOW,
} from "./listing-race-fixture.js";
import { type StartOptions, startListing } from "./listing-touch-fixture.js";
import { installGraph, packagesRepo, SRC, T } from "./stored-packages-fixture.js";

/*
 * Row 025-58 repair, review 025-58-r3 B1: a listing depends on every
 * directory its path resolves through. During the walk, a component above
 * the listed `a/b/data/` is moved aside, a replacement (a plain directory or
 * a symlink) stands in while the walk reads, and the original is restored.
 * The listed directory's own identity never moves; its parent's does, and so
 * does every component's parent up to the worktree root. The next start must
 * answer as a walk does (its control: the same start with the package
 * records deleted).
 *
 * `a/` is ignored, so no cached file under it offers another touch.
 */

const LISTED = "a/b/data/";
const ITEM = "a/b/data/item";

/** `ext` and `ext2` where the item is a file, `ext` alone where it is a directory. */
const byItemKind: Selects = (root) =>
  (statSync(join(root, ITEM)).isFile() ? ["ext", "ext2"] : ["ext"]).map((name) => ({
    from: "src",
    name,
  }));

/** The component swapped: `a/b` (review 025-58-r3 B1), or `a` (one level higher, under `./`). */
const COMPONENTS = { "a/b": "a/park", a: "park" } as const;

for (const [component, aside] of Object.entries(COMPONENTS)) {
  for (const mode of ["directory", "symlink"] as const) {
    it(
      `review 025-58-r3 B1: ${component} replaced by a ${mode} during the walk and restored keys as a walk does`,
      SLOW,
      async () => {
        const repo = packagesRepo();
        const root = repo.main;
        writeFileSync(join(root, ".gitignore"), "node_modules/\na/\nother/\n");
        installGraph(root);
        mkdirSync(join(root, "a/b/data"), { recursive: true });
        writeFileSync(join(root, ITEM), "file\n");
        // The symlink's target: the same path below it, the item a directory.
        const below = ITEM.slice(component.length + 1);
        mkdirSync(join(root, "other", below), { recursive: true });
        const result = await race(
          repo,
          [T, SRC, LISTED],
          byItemKind,
          () => installGraph(root, true),
          {
            beforeRead: () => {
              renameSync(join(root, component), join(root, aside));
              if (mode === "symlink") {
                symlinkSync(join(root, "other"), join(root, component));
              } else {
                mkdirSync(join(root, ITEM), { recursive: true });
              }
            },
            afterRead: () => {
              rmSync(join(root, component), { recursive: true, force: true });
              renameSync(join(root, aside), join(root, component));
            },
          },
        );
        matchesControl(result);
      },
    );
  }
}

it(
  "a refinement's walk through a/b replaced and restored: the next start keys as a walk does",
  SLOW,
  async () => {
    const repo = packagesRepo();
    const root = repo.main;
    const list = [T, SRC, LISTED];
    writeFileSync(join(root, ".gitignore"), "node_modules/\na/\n");
    installGraph(root);
    mkdirSync(join(root, "a/b/data"), { recursive: true });
    writeFileSync(join(root, ITEM), "file\n");
    aged(root);
    await raceStart(repo, list, byItemKind, { run: true });
    await raceStart(repo, list, byItemKind);
    // An edit on the live daemon re-walks `T`; that walk reads through a replaced `a/b`.
    let refining = false;
    const beforeRead = () => {
      if (!refining) return;
      renameSync(join(root, "a/b"), join(root, "a/park"));
      mkdirSync(join(root, ITEM), { recursive: true });
    };
    const afterRead = () => {
      if (!refining) return;
      refining = false;
      rmSync(join(root, "a/b"), { recursive: true, force: true });
      renameSync(join(root, "a/park"), join(root, "a/b"));
    };
    const live = async (side: CatchUpSide) => {
      refining = true;
      await side.edit("watch", SRC);
      await side.quiet();
      expect(refining, "the edit's refinement walked").toBe(false);
    };
    await raceStart(repo, list, byItemKind, { beforeRead, afterRead, live });
    const { side, ...next } = await raceStart(repo, list, byItemKind);
    connectionOf(side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
    const { side: _, ...walked } = await raceStart(repo, list, byItemKind);
    expect(walked.walks, "control walks").toBe(1);
    expect(next).toMatchObject({ walks: 1, key: walked.key, current: walked.current });
  },
);

/*
 * The same rule between starts, the daemon down. `A` lists `data/` and an
 * absent resolution candidate (only its own walk proves it, row 025-49), `C`
 * lists `deep/y/x/` alone (row 011-487's rule proves it), `B` names no
 * listing. `deep/` and `deep/y/` are components of `C`'s listing only; the
 * root is one of both.
 */

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const C = "test/c.test.ts";
const SRC_B = "src/b.ts";
const FILES: CatchUpFile[] = [
  { path: A, ms: 1, imports: [] },
  { path: B, ms: 1, imports: [SRC_B] },
  { path: C, ms: 1, imports: [] },
];
const LISTS = {
  [A]: [A, "src/gone.ts", "data/"],
  [B]: [B, SRC_B],
  [C]: [C, "deep/y/x/"],
};

const start = (repo: CatchUpRepo, opts: Omit<StartOptions, "files" | "lists"> = {}) =>
  startListing(repo, repo.main, { files: FILES, lists: LISTS, ...opts });

/** Lists written, listings and their components read, and a third start that walks none. */
async function steady(): Promise<CatchUpRepo> {
  const repo = catchUpRepo(FILES, [SRC_B, "data/one.txt", "deep/y/x/one.txt", "notes.txt"]);
  aged(repo.main);
  expect((await start(repo, { policy: RUN_MISSING })).walked).toEqual([A, B, C]);
  expect((await start(repo)).walked, "A's own walk is recorded").toEqual([A]);
  expect((await start(repo)).walked, "proven, every list").toEqual([]);
  return repo;
}

describe("a component of a listing between starts (row 025-58, review 025-58-r3 B1)", SLOW, () => {
  it("renamed aside and restored while down walks exactly the lists below it", async () => {
    const repo = await steady();
    // `deep/y/x` itself stays as it was; `deep/` moves.
    renameSync(join(repo.main, "deep/y"), join(repo.main, "deep/park"));
    renameSync(join(repo.main, "deep/park"), join(repo.main, "deep/y"));
    aged(repo.main);
    const next = await start(repo);
    expect(next.walked, "deep/ moved; data/ resolves elsewhere").toEqual([C]);
    for (const path of [A, B, C]) expect(next.current(path), path).toBe(true);
    expect((await start(repo)).walked, "then none").toEqual([]);
  });

  it("an atomic save at the root walks every listed list once, then none", async () => {
    const repo = await steady();
    writeFileSync(join(repo.main, "notes.txt.tmp"), "// notes.txt\n");
    renameSync(join(repo.main, "notes.txt.tmp"), join(repo.main, "notes.txt"));
    aged(repo.main);
    const next = await start(repo);
    expect(next.walked, "the root moved: every listing resolves through it").toEqual([A, C]);
    for (const path of [A, B, C]) expect(next.current(path), path).toBe(true);
    expect(
      (await start(repo)).walked,
      "the walk was A's first since the deletion (its own walk proves it a start later)",
    ).toEqual([A]);
    expect((await start(repo)).walked).toEqual([]);
  });

  it("control: an entry of a listed directory leaves a listing beside it alone", async () => {
    const repo = await steady();
    writeFileSync(join(repo.main, "data/tmp.txt"), "x\n");
    rmSync(join(repo.main, "data/tmp.txt"));
    aged(repo.main);
    expect((await start(repo)).walked).toEqual([A]);
  });
});
