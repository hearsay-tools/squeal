import { lstatSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import type { RelativePath } from "../../src/core/types/common.js";
import { git } from "../hash/git-repo.js";
import { type CatchUpFile, type CatchUpSide, catchUpRepo } from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";
import { dormantSide, fakeListing, listingOf, UNIT } from "./dormant-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";
import {
  drop,
  EXT_ONLY,
  type StartOptions,
  seeded,
  seen,
  startSide,
  touchSame,
} from "./start-touch-fixture.js";
import { FILES, install, installGraph, packagesRepo, SRC, T } from "./stored-packages-fixture.js";

/*
 * Row 025-65 repair (review 025-w20 B1): a path a start found touched keeps
 * every stored record naming it unproven until a walk of each test file
 * whose list names it succeeds. The stat cache holds the touch: its stored
 * row keeps an unknown stat (the bytes' hash kept) until then, so a failed
 * walk, a dormant start, a normal close and a crash all leave the touch for
 * the next start, which reads it as touched again (`touchedUnchanged`).
 */

/** A start's walks of the files in `opts.files` (default `FILES`), closed again. */
async function walksOf(
  repo: ReturnType<typeof catchUpRepo>,
  opts: StartOptions = {},
): Promise<string[]> {
  const s = await startSide(repo, repo.main, opts);
  await s.close();
  return s.walked().sort();
}

/** `SRC`'s stored stat row. */
const rowOf = (side: CatchUpSide, path: RelativePath = SRC) =>
  side.store.fileHashes.get(side.worktreeId, path);

describe("a failed or missing walk keeps a start's touch (review 025-w20 B1)", () => {
  it("a failed walk, then a normal start: the raced packages prove nothing", SLOW, async () => {
    const { repo } = await seeded();
    installGraph(repo.main, true);
    const raced = await startSide(repo, repo.main, { race: { mid: EXT_ONLY } });
    await raced.close();
    const failed = await startSide(repo, repo.main, { throwFirst: true });
    expect(failed.walks()).toBe(1);
    expect(failed.current()).toBe(false);
    await failed.close();
    const { side, ...next } = await seen(repo, repo.main);
    drop(side, LIST_PACKAGES_TABLE);
    const { side: _, ...control } = await seen(repo, repo.main);
    expect(control.walks).toBe(1);
    expect(control.current).toBe(false);
    expect(next).toEqual(control);
  });

  it("a dormant start closed without a wake, then a normal start", SLOW, async () => {
    const { repo } = await seeded();
    git(repo.main, ["add", SRC]);
    git(repo.main, ["commit", "-qm", "commit seeded imports"]);
    installGraph(repo.main, true);
    const raced = await startSide(repo, repo.main, { race: { mid: EXT_ONLY } });
    await raced.close();
    const listing = fakeListing(async () => {
      const plain = await listingOf(FILES);
      return {
        ...plain,
        environments: plain.environments.map((e) => ({
          ...e,
          packages: { imports: [], builtins: [] },
        })),
      };
    });
    const dormant = await dormantSide({
      repo,
      root: repo.main,
      files: FILES,
      listing: listing.call,
      policy: { ...groupPolicy({ checks: [UNIT] }), baseline: { onStart: "lookup-only" } },
    });
    await dormant.side.scheduler.dormantListingSettled();
    await dormant.side.rest();
    expect(dormant.side.current(T)).toBe(false);
    await dormant.side.scheduler.close();
    const { side, ...next } = await seen(repo, repo.main);
    drop(side, LIST_PACKAGES_TABLE);
    const { side: _, ...control } = await seen(repo, repo.main);
    expect(control.walks).toBe(1);
    expect(control.current).toBe(false);
    expect(next).toEqual(control);
  });

  it("a crash between the start's reconciliation and its walk", SLOW, async () => {
    const repo = packagesRepo();
    expect(await walksOf(repo, { runMissing: true })).toEqual([T]);
    touchSame(repo.main, SRC);
    let reached = (): void => undefined;
    const atWalk = new Promise<void>((resolve) => {
      reached = resolve;
    });
    let release = (): void => undefined;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    let hold = true;
    // The first start stops inside its walk and writes nothing more: a daemon killed there.
    const crashed = startSide(repo, repo.main, {
      during: async () => {
        if (!hold) return;
        hold = false;
        reached();
        await gate;
      },
    });
    await atWalk;
    const next = await walksOf(repo);
    release();
    await (await crashed).close();
    expect(next).toEqual([T]);
  });
});

/*
 * `T` reads the git-ignored `src/gen.ts`; a `runtimeFiles` rule names it
 * for `U`, so the start reconciles it late (`reconcileRuntime`) and walks
 * `T` then (`walkTouchedLate`).
 */
const U = "test/u.test.ts";
const GEN = "src/gen.ts";
const TWO: CatchUpFile[] = [
  { path: T, ms: 1, imports: [SRC] },
  { path: U, ms: 1, imports: ["src/u.ts"] },
];

it("a failed late walk (`walkTouchedLate`) keeps the touch", SLOW, async () => {
  const repo = catchUpRepo(TWO);
  writeFileSync(join(repo.main, ".gitignore"), `node_modules/\n${GEN}\n`);
  writeFileSync(join(repo.main, GEN), "export const gen = 1;\n");
  writeFileSync(join(repo.main, SRC), 'import "./gen";\n');
  install(repo.main, "1.0.0");
  git(repo.main, ["add", ".gitignore", SRC]);
  git(repo.main, ["commit", "-qm", "imports a generated file"]);
  const policy = { runtimeFiles: [{ project: "", tests: [U], paths: [GEN] }] };
  const opts = { files: TWO, policy };
  const ofT = (walked: string[]) => walked.filter((path) => path === T);
  expect(ofT(await walksOf(repo, { ...opts, runMissing: true }))).toEqual([T]);
  touchSame(repo.main, GEN);
  // The late walk of `T` fails: the next start walks it again, then the touch is answered.
  expect(ofT(await walksOf(repo, { ...opts, throwOn: T }))).toEqual([T]);
  expect(ofT(await walksOf(repo, opts))).toEqual([T]);
  expect(ofT(await walksOf(repo, opts))).toEqual([]);
});

/* `A` and `B` both list `src/shared.ts` through their own sources. */
const A = "test/a.test.ts";
const B = "test/b.test.ts";
const SHARED = "src/shared.ts";
const FREE = "src/free.ts";
const SHARING: CatchUpFile[] = [
  { path: A, ms: 1, imports: ["src/a.ts"] },
  { path: B, ms: 1, imports: ["src/b.ts"] },
];

function sharingRepo(files: readonly CatchUpFile[] = SHARING) {
  const repo = catchUpRepo(files, [SHARED, FREE]);
  writeFileSync(join(repo.main, ".gitignore"), "node_modules/\n");
  writeFileSync(join(repo.main, "src/a.ts"), 'import "./shared";\n');
  writeFileSync(join(repo.main, "src/b.ts"), 'import "./shared";\n');
  install(repo.main, "1.0.0");
  git(repo.main, ["add", ".gitignore", "src/a.ts", "src/b.ts"]);
  git(repo.main, ["commit", "-qm", "both import shared"]);
  return repo;
}

describe("one touched path two lists name (review 025-w20 B1)", () => {
  it("only one walk succeeds: the next start walks the other again", SLOW, async () => {
    const repo = sharingRepo();
    const opts = { files: SHARING };
    expect(await walksOf(repo, { ...opts, runMissing: true })).toEqual([A, B]);
    expect(await walksOf(repo, opts)).toEqual([]);
    touchSame(repo.main, SHARED);
    expect(await walksOf(repo, { ...opts, throwOn: B })).toEqual([A, B]);
    // The touch stays on the path until every file naming it walked: both lists are walked again.
    expect(await walksOf(repo, opts)).toEqual([A, B]);
    expect(await walksOf(repo, opts)).toEqual([]);
  });

  it("a held row reads only as a touch: no revision, no other file walked", SLOW, async () => {
    const files = [...SHARING, { path: U, ms: 1, imports: ["src/u.ts"] }];
    const repo = sharingRepo(files);
    const a = await startSide(repo, repo.main, { files, runMissing: true });
    await a.close();
    touchSame(repo.main, SHARED);
    const failed = await startSide(repo, repo.main, { files, throwOn: B });
    await failed.close();
    const held = rowOf(failed.side, SHARED);
    const disk = lstatSync(join(repo.main, SHARED));
    // The stored row keeps the bytes' hash beside an unknown stat (row 011-204's `unknownStat`).
    expect(held).toMatchObject({ mtimeMs: -1, ctimeMs: -1, size: disk.size });
    expect(held?.hash).toBe(git(repo.main, ["hash-object", SHARED]).trim());
    const before = failed.side.store.revisions.latest(failed.side.worktreeId)?.number ?? 0;
    const uKey = failed.key(U);
    const next = await startSide(repo, repo.main, { files });
    await next.close();
    expect(next.walked().sort()).toEqual([A, B]);
    expect(next.side.store.revisions.latest(next.side.worktreeId)?.number ?? 0).toBe(before);
    expect(next.key(U)).toBe(uKey);
    // Answered: the real stat is stored, and a no-change start walks nothing.
    const real = rowOf(next.side, SHARED);
    const now = lstatSync(join(repo.main, SHARED));
    expect(real).toMatchObject({ mtimeMs: now.mtimeMs, ctimeMs: now.ctimeMs, size: now.size });
    expect(await walksOf(repo, { files })).toEqual([]);
  });

  it("a touch no list names walks nothing and stores its real stat at once", SLOW, async () => {
    const repo = sharingRepo();
    const opts = { files: SHARING };
    expect(await walksOf(repo, { ...opts, runMissing: true })).toEqual([A, B]);
    touchSame(repo.main, FREE);
    const s = await startSide(repo, repo.main, opts);
    await s.close();
    expect(s.walks()).toBe(0);
    const now = lstatSync(join(repo.main, FREE));
    expect(rowOf(s.side, FREE)).toMatchObject({ mtimeMs: now.mtimeMs, ctimeMs: now.ctimeMs });
  });
});
