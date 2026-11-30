import type { CommitReadResponse } from "../../core/types/commit-ask.js";
import type { RelativePath } from "../../core/types/common.js";

/*
 * Row 023-102 (spec 023, card 3, `research/commit-side.md` decision 6): the
 * four loops that poll a commit daemon (`wakeCommit`, `readUntilQueued`,
 * `serveWait`, `readyTree`) as four rows of one table beside `REQUEST_LOOPS`
 * (`table.ts`) and `STATUS_WAITS` (`status-table.ts`).
 */

/** How often `wake`, `asks` and `setup` read the commit daemon's snapshot. */
export const COMMIT_POLL_MS = 250;
/** How often `serve` probes a spawned commit daemon's socket. */
export const COMMIT_SERVE_POLL_MS = 100;
/** At most this long `serve` waits for a spawned commit daemon to answer, even with a bare `--wait`. */
export const COMMIT_SERVE_CAP_MS = 60_000;
/** Shortest and longest per-turn socket probe timeouts for `serve`. */
export const COMMIT_PROBE_MIN_MS = 50;
export const COMMIT_PROBE_MAX_MS = 1_000;

/** The four commit-daemon polling loops by name. */
export type CommitLoopName = "wake" | "asks" | "serve" | "setup";

/** One commit-daemon polling loop's row: its pause, cap, read kind, read bound and keep-alive rule. */
export interface CommitLoopRow<L extends CommitLoopName = CommitLoopName> {
  readonly loop: L;
  /** Pause between turns, capped at the time left before the loop's deadline. */
  readonly pauseMs: number;
  /** Max elapsed wait from loop start (`null`: bounded by the caller's deadline alone). */
  readonly capMs: number | null;
  /** What each turn reads: a `commit-read` snapshot or a `ping` probe plus process liveness. */
  readonly reads: "snapshot" | "probe";
  /** Which deadline bounds each turn's read. */
  readonly readBound: "deadline" | "askBy" | "until";
  /** Whether each read and each pause is held inside `keptAlive`. */
  readonly keepAlive: boolean;
}

/** The four commit-daemon polling loops' rows. */
export const COMMIT_LOOPS: { readonly [L in CommitLoopName]: CommitLoopRow<L> } = {
  wake: {
    loop: "wake",
    pauseMs: COMMIT_POLL_MS,
    capMs: null,
    reads: "snapshot",
    readBound: "deadline",
    keepAlive: false,
  },
  asks: {
    loop: "asks",
    pauseMs: COMMIT_POLL_MS,
    capMs: null,
    reads: "snapshot",
    readBound: "askBy",
    keepAlive: false,
  },
  serve: {
    loop: "serve",
    pauseMs: COMMIT_SERVE_POLL_MS,
    capMs: COMMIT_SERVE_CAP_MS,
    reads: "probe",
    readBound: "until",
    keepAlive: false,
  },
  setup: {
    loop: "setup",
    pauseMs: COMMIT_POLL_MS,
    capMs: null,
    reads: "snapshot",
    readBound: "deadline",
    keepAlive: true,
  },
};

/** What one turn of each loop read, plus deadline flags once the read leaves the loop open. */
export interface CommitRecordOf {
  readonly wake: {
    readonly read: CommitReadResponse | string;
    readonly wake: number;
    readonly late?: boolean;
  };
  readonly asks: {
    readonly read: CommitReadResponse | string;
    readonly late?: boolean;
  };
  readonly serve: {
    readonly alive: boolean;
    readonly lives: boolean;
    readonly late?: boolean;
    readonly pastBound?: boolean;
  };
  readonly setup: {
    readonly read: CommitReadResponse | string;
    readonly late?: boolean;
  };
}

export type CommitRecord = CommitRecordOf[CommitLoopName];

/** Each loop's closed set of outcomes; the caller words each as before. */
export interface CommitOutcomeOf {
  readonly wake:
    | { readonly kind: "woken" }
    | { readonly kind: "read failed"; readonly detail: string }
    | { readonly kind: "deadline" };
  readonly asks:
    | { readonly kind: "settled"; readonly snapshot: CommitReadResponse }
    | { readonly kind: "setup"; readonly snapshot: CommitReadResponse }
    | { readonly kind: "deadline"; readonly snapshot: CommitReadResponse }
    | { readonly kind: "read failed"; readonly detail: string };
  readonly serve:
    | { readonly kind: "alive" }
    | { readonly kind: "exited" }
    | { readonly kind: "bound" }
    | { readonly kind: "capped" };
  readonly setup:
    | { readonly kind: "ready" }
    | { readonly kind: "failed"; readonly text: string }
    | { readonly kind: "changed"; readonly path: RelativePath; readonly by: "git" | "install" }
    | { readonly kind: "read failed"; readonly detail: string }
    | { readonly kind: "deadline" };
}

export type CommitOutcome<L extends CommitLoopName = CommitLoopName> = CommitOutcomeOf[L];

/** What a commit loop does after one turn: read the clock, read again after its pause, or end. */
export type CommitStep<L extends CommitLoopName = CommitLoopName> =
  | { readonly kind: "read late" }
  | { readonly kind: "again" }
  | { readonly kind: "end"; readonly outcome: CommitOutcomeOf[L] };
