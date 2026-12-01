/*
 * Row 026-85 (spec 026, research/run-placement.md slice 4): the limits of the
 * three "run it there again" rules in one table beside placement. Imports
 * nothing from `runner-host/`.
 */

/** How many times a tier may run there for each cause before the cause stands. */
export const RETRY = { differs: 2, late: 3, dropped: 1 } as const;

/** May a tier run there again for `cause` after `done` tries of it? */
export function again(cause: keyof typeof RETRY, done: number): boolean {
  return done < RETRY[cause];
}
