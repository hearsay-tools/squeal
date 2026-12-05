import type { Policy } from "../types/policy.js";

/*
 * Row 018-70 (gh-261, `research/issue-261-ci-import.md` Q2, Q5 option 1):
 * CI publishes the export of a main commit about 1 to 2 min after main
 * moves, and a fast follower moves its start point before that. While the
 * start point's own export is not listed, the reader lists again every
 * `shared.lookAgain.everySeconds`, for up to `forSeconds` after its first
 * look, and stops when the start point moves or the reader closes.
 *
 * Its option 2, the second import once the revision's closure lists were
 * stored, read the same shared lists again; row 018-79 replaced it: a file
 * whose list here changes after the import re-keys from the kept export
 * (`rekey-here.ts`).
 */

/** Starts `fire` after `ms`; the function it returns cancels it. */
export type Timer = (ms: number, fire: () => void) => () => void;

/** A timer that keeps no process alive. */
export const unrefTimer: Timer = (ms, fire) => {
  const timer = setTimeout(fire, ms);
  timer.unref();
  return () => clearTimeout(timer);
};

/**
 * Review 0.1.588 B1: how late a look may start and still count as within
 * its window. A timer never fires early, so the last look, due at the
 * window's end, starts a little after it; a look later than this lists
 * nothing.
 */
export const LATE_LOOK_MS = 1_000;

/** What a missing export of the start point leads to. */
export type Missed = "once" | "again" | "gave up";

/** The looks again at one start point, by its key (`shared.ref` and the start point). */
export class LookAgain {
  #key: string | null = null;
  #until = 0;
  #due = false;
  #cancel: (() => void) | null = null;

  constructor(
    private readonly timer: Timer,
    private readonly fire: () => void,
  ) {}

  /** Whether the timer fired for `key`; a pass for another key ends that wait. */
  takeDue(key: string): boolean {
    const due = this.#due && this.#key === key;
    this.#due = false;
    return due;
  }

  /**
   * Review 0.1.588 B1: whether `key`'s window ended before `now`, a look's
   * lateness (`LATE_LOOK_MS`) allowed. The reader asks before any listing of
   * a look again: when the timer fired late, and again after its local git
   * steps. An ended window stops here, and the caller gives its one note.
   */
  expired(key: string, now: number): boolean {
    if (this.#key !== key || now <= this.#until + LATE_LOOK_MS) return false;
    this.stop();
    return true;
  }

  /**
   * `key`'s own export was not listed at `now`: the first look (`first`)
   * opens the window, a later one keeps it. Schedules the next look while
   * the window lasts; the last one is at its end.
   */
  missed(key: string, now: number, first: boolean, policy: Policy["shared"]["lookAgain"]): Missed {
    if (first) {
      this.stop();
      if (policy.forSeconds === 0) return "once";
      this.#key = key;
      this.#until = now + policy.forSeconds * 1_000;
    } else if (this.#key !== key) return "once";
    const left = this.#until - now;
    if (left <= 0) {
      this.stop();
      return "gave up";
    }
    this.#cancel = this.timer(Math.min(policy.everySeconds * 1_000, left), () => {
      this.#cancel = null;
      this.#due = true;
      this.fire();
    });
    return "again";
  }

  /** No look again is due: the start point moved, its export came, or the reader closed. */
  stop(): void {
    this.#cancel?.();
    this.#cancel = null;
    this.#key = null;
    this.#due = false;
  }
}

/** The status note when the window ends with no export of the start point. */
export function gaveUpNote(ref: string, remote: string, forSeconds: number): string {
  const window = forSeconds % 60 === 0 ? `${forSeconds / 60} min` : `${forSeconds} s`;
  return `CI results: ${remote} had no ${ref} after ${window}; tests run here as before`;
}
