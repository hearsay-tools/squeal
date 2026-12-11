import { type BusyRetry, retryWhileBusy } from "../store/busy.js";

/*
 * Row 011-498 (gh-371 slice 2): the keying's store writes outside a
 * refinement's apply, each tried again while a busy store refuses it (spec
 * 021 D2), with no runner call made again: the runner's answers are read
 * first and kept. Each write must be repeatable: a refused one wrote nothing
 * to the store, and what it changed in memory first is made good by the
 * next try (`WorktreeKeys`' `#observedBefore`, `#unstored`, `#untracked`).
 */

/** How a refused write is tried again: each try waits at most `sliceMs`, told to `waits`. */
export type WriteRetry = Pick<BusyRetry, "sliceMs" | "waits" | "stopped">;

/** Runs `write`, named `what` in the busy note, tried again while a busy store refuses it. */
export type Writes = <T>(what: string, write: () => T | Promise<T>) => Promise<T>;

/** Each write once: a busy store's refusal is thrown as any other error. */
export const WRITE_ONCE: Writes = async (_what, write) => write();

/** `retry`'s writes under `key`'s waits; once each without `retry`. */
export function retriedWrites(retry: WriteRetry | undefined, key: string): Writes {
  if (retry === undefined) return WRITE_ONCE;
  return (what, write) =>
    retryWhileBusy(async () => write(), { ...retry, key: `${key}:${what}`, what });
}
