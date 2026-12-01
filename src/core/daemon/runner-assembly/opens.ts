import type { RecoveringRunner } from "../runner.js";

/**
 * The runners a daemon opens as it starts, all in this process. Task 001-100:
 * while no dependencies are installed nothing loads Vitest, so the first call
 * after the install imports it from the worktree's own `node_modules`. The
 * node:test graphs build here too, off the hook path (review wave 1,
 * inputs). Spec 021 D20.1 (row 021-26): a runner in a local runner host
 * (`host`, and a hosted Vitest passed as `null`) starts on its first call.
 * Spec 026 D1.2 (review 0.1.616 B1): a deferred Vitest (`vitestDeferred`)
 * starts on its first call too, which an explicit request makes.
 */
export async function openedAtStart(
  installing: () => Promise<boolean>,
  vitest: RecoveringRunner | null,
  host: unknown,
  sets: readonly { members(): readonly RecoveringRunner[] }[],
  vitestDeferred = false,
): Promise<Promise<boolean>[]> {
  const later = vitest === null || vitestDeferred || (await installing());
  const opened = later ? [] : [vitest.open()];
  if (host !== undefined) return opened;
  return [...opened, ...sets.flatMap((set) => set.members().map((runner) => runner.open()))];
}
