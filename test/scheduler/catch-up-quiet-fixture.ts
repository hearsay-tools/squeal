import { expect } from "vitest";
import { publishedWaits } from "../../src/core/scheduler/quiet.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import type { CatchUpFile, CatchUpRun, CatchUpSide } from "./catch-up-fixture.js";
import { FOUR_SHORT, importers, transitive } from "./edit-cut-fixture.js";

/*
 * Row 011-495: `catch-up-quiet.test.ts`'s edit-cut fixture, shared by the
 * live tests of the leaf edit and of the commit. `src/a.ts`, its namesake,
 * six direct importers of which the cut keeps four, and twelve files that
 * reach it through `src/hub.ts`: an edit of `src/a.ts` makes the two slow
 * importers and the twelve catch-up, and starts the lane's wait.
 */

export const A = "src/a.ts";
export const OWN: CatchUpFile = { path: "src/a.test.ts", ms: 900, imports: [A] };
const DIRECT = importers("d", A, FOUR_SHORT);
/** The two slow direct importers: only catch-up runs them, never an edit's tier. */
export const DEMOTED = DIRECT.slice(4);
export const FILES = [OWN, ...DIRECT, ...transitive("t", A, 12)];

/** The runs after `before` on the backlog's route: the pool's grant. */
export const catchUpRuns = (side: CatchUpSide, before: number): CatchUpRun[] =>
  side.runner.runs.slice(before).filter((run) => run.workers !== undefined);

export const allCurrent = (side: CatchUpSide) => FILES.every((f) => side.current(f.path));

/** The end of the one lane's wait before catch-up as published; `undefined` with none. */
export function catchUpEnd(side: CatchUpSide): number | undefined {
  const waits = publishedWaits(side.store, side.worktreeId as WorktreeId, 0, side.now());
  const ends = [...waits.catchUp.values()];
  expect(ends.length).toBeLessThanOrEqual(1);
  return ends[0];
}

/** A held runner part: its first runner call (`invalidate`) waits for `release`. */
export interface HeldRunnerPart {
  /** Resolves once the runner part called `invalidate` and waits. */
  readonly entered: Promise<void>;
  release(): void;
}

/**
 * Review 0.1.772 B1: holds the next runner part at its first runner call,
 * so a pass can report a commit while the part is in flight. One part only:
 * the call after `release` is the runner's own.
 */
export function holdRunnerPart(side: CatchUpSide): HeldRunnerPart {
  const { runner } = side;
  const invalidate = runner.invalidate;
  let entered = () => {};
  let release = () => {};
  const reached = new Promise<void>((resolve) => {
    entered = resolve;
  });
  const open = new Promise<void>((resolve) => {
    release = resolve;
  });
  runner.invalidate = async (...args) => {
    runner.invalidate = invalidate;
    entered();
    await open;
    return invalidate(...args);
  };
  return { entered: reached, release };
}
