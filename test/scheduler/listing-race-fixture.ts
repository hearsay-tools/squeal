import { expect } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { PackageImport } from "../../src/core/types/runner.js";
import { aged } from "./aged-dirs.js";
import { type CatchUpRepo, type CatchUpSide, catchUpSide } from "./catch-up-fixture.js";
import { FILES, T } from "./stored-packages-fixture.js";

/*
 * Row 025-58: the race of `listing-race.test.ts` and `listing-components.test.ts`.
 * A seeded pass, a change, a start whose walk runs a callback inside its read,
 * then the next start beside its control (the same start with the package
 * records deleted: what a walk here gives).
 */

export const SLOW = { timeout: 120_000 };

export type Selects = (root: string) => PackageImport[];

export interface Start {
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
export async function start(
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
export async function race(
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
export function matchesControl(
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
