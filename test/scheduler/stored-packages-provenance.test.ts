import { expect, it } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import { type CatchUpRepo, type CatchUpSide, catchUpSide } from "./catch-up-fixture.js";
import {
  FILES,
  installGraph,
  packagesIn,
  packagesRepo,
  SRC,
  setImports,
  T,
} from "./stored-packages-fixture.js";

/*
 * Review 025-w17 B1 (row 025-59 repair R2): stored packages are a walk's
 * output, a function of the listed files' bytes, the environment and the
 * install. Another worktree's list can hold here because its paths exist,
 * while its source bytes import other packages. Two import sets can resolve
 * to one dependency closure until an install moves a package only one of
 * them imports. The packages are attached only where this worktree's view
 * of the list (`walk-view.ts`) equals the view they were walked with.
 *
 * The reviewer's fixture: a pnpm install where `ext@1` depends on
 * `ext2@1` and both are direct. Main imports `ext` and `ext2`, the other
 * worktree only `ext`, so both resolve to `{ext@1, ext2@1}`. Then main's
 * direct `ext2` moves to v2 while `ext` keeps `ext2@1`.
 */

interface Start {
  readonly side: CatchUpSide;
  walks(): number;
  key(): string | null | undefined;
  close(): Promise<void>;
  run(): Promise<void>;
}

async function start(repo: CatchUpRepo, root: string, fail = false): Promise<Start> {
  let walks = 0;
  const side = catchUpSide(repo, root, {
    files: FILES,
    hostSlots: 1,
    policy: { baseline: { onStart: "lookup-only" } },
    wrapRunner: (runner) => {
      const env = runner.environment.bind(runner);
      runner.environment = async () =>
        (await env()).map((e) => ({ ...e, packages: { imports: [], builtins: [] } }));
      runner.closure = async (testFile) => {
        walks++;
        return {
          testFile,
          paths: [T, SRC],
          packages: { imports: packagesIn(root), builtins: [] },
        };
      };
      if (fail) runner.failing.add(T);
      return runner;
    },
  });
  await side.scheduler.start();
  await side.quiet();
  return {
    side,
    walks: () => walks,
    key: () =>
      side.store.testFileKeys.list(side.worktreeId).find((k) => k.testFile.path === T)?.key,
    close: async () => {
      await side.scheduler.close();
      side.stopBeat();
    },
    run: async () => {
      await side.scheduler.requestFullSuite();
      await expect.poll(() => side.current(T)).toBe(true);
      await side.quiet();
    },
  };
}

interface Seen {
  readonly walks: number;
  readonly key: string | null | undefined;
  readonly current: boolean;
}

/** A start where `T` now fails: a pass read current is one a walk here did not key. */
async function seen(repo: CatchUpRepo, root: string): Promise<Seen & { side: CatchUpSide }> {
  const s = await start(repo, root, true);
  const out = { walks: s.walks(), key: s.key(), current: s.side.current(T) };
  await s.close();
  return { ...out, side: s.side };
}

/** Main ran with `ext` and `ext2`; the other worktree's walk of `ext` alone wrote the list last. */
async function borrowedImports(): Promise<{ repo: CatchUpRepo; old: string | null | undefined }> {
  const repo = packagesRepo();
  for (const root of [repo.main, repo.other]) installGraph(root);
  setImports(repo.main, "ext", "ext2");
  const first = await start(repo, repo.main);
  await first.run();
  const old = first.key();
  await first.close();
  setImports(repo.other, "ext");
  const other = await start(repo, repo.other);
  await other.run();
  await other.close();
  return { repo, old };
}

const SLOW = { timeout: 120_000 };

it(
  "B1: another worktree's packages for other bytes key nothing here a walk would not",
  SLOW,
  async () => {
    const { repo, old } = await borrowedImports();
    // The other worktree's packages are for its bytes, not main's: main walks to its own.
    const back = await start(repo, repo.main);
    expect({ walks: back.walks(), key: back.key(), current: back.side.current(T) }).toEqual({
      walks: 1,
      key: old,
      current: true,
    });
    await back.close();
    installGraph(repo.main, true);
    const { side, ...after } = await seen(repo, repo.main);
    // The reviewer's control: no package records, so the start walks to the key a walk gives here.
    connectionOf(side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
    const { side: _, ...control } = await seen(repo, repo.main);
    expect(control.walks).toBe(1);
    expect(control.key).not.toBe(old);
    expect(control.current).toBe(false);
    expect(after).toEqual({ walks: 1, key: control.key, current: false });
  },
);

it(
  "B1 control: the same install move without the other worktree's write walks and reads stale",
  SLOW,
  async () => {
    const repo = packagesRepo();
    installGraph(repo.main);
    setImports(repo.main, "ext", "ext2");
    const first = await start(repo, repo.main);
    await first.run();
    const old = first.key();
    await first.close();
    installGraph(repo.main, true);
    const after = await seen(repo, repo.main);
    expect({ walks: after.walks, current: after.current }).toEqual({ walks: 1, current: false });
    expect(after.key).not.toBe(old);
  },
);
