/*
 * Row 026-72 (spec 026, research/not-run-reasons.md): the closed set of
 * reasons why a background run, or a runner call that plans one, did not
 * happen (GLOSSARY.md, "Not-run reason"). Types only, so `types/runner.ts`
 * can name `NotRunReason` without importing runtime code.
 */

/** A bound pool that cannot take a run now because its lease cap is full (`pool-router.ts`). */
export interface PoolFull {
  readonly pool: string;
  /** Leased and cap as `"2/2"` when the slot claim reported them; absent otherwise. */
  readonly counts?: string;
  /** The stack's `whenFull` as it stood at the reach; under `"local"` the lane runs the files here and writes no reason. */
  readonly whenFull: "wait" | "local" | "not-run";
}

/** Why a remote lane cannot take a planning call under `whenLost: "not-run"`. */
export type NotPlannedCause =
  | { readonly state: "not connected" | "refused"; readonly why: string }
  | { readonly state: "unreachable"; readonly why: string; readonly since: string };

/** The closed set of reasons why a run or a planning call did not happen. */
export type NotRunReason =
  | {
      readonly kind: "remote-unreachable";
      readonly remote: string;
    }
  | {
      readonly kind: "remote-lost";
      readonly remote: string;
      readonly files: number;
      readonly why: string;
      readonly whenLost: "not-run" | "local";
    }
  | {
      readonly kind: "remote-refused";
      readonly remote: string;
      readonly why: string;
    }
  | ({
      readonly kind: "pool-full";
      readonly remote: string;
    } & PoolFull)
  | {
      readonly kind: "unbound";
      /** The stack's summary line (`stackSummaryLine`). */
      readonly summary: string;
      /** Whether the stack is waiting for a lease (`state.kind === "waiting"`). */
      readonly waitsForLease: boolean;
      /** Whether a run or a planning call met the unbound router. */
      readonly call: "run" | "plan";
    }
  | {
      readonly kind: "not-planned";
      readonly remote: string;
      readonly state: "not connected" | "refused";
      readonly why: string;
    }
  | {
      readonly kind: "not-planned";
      readonly remote: string;
      readonly state: "unreachable";
      readonly why: string;
      readonly since: string;
    }
  | {
      readonly kind: "lane-closed";
      readonly remote: string;
    }
  | {
      readonly kind: "container";
      readonly note: string;
    }
  | {
      readonly kind: "cancelled";
    };

/** The state of a remote outage holding files under `whenLost: "not-run"`. */
export type OutageState = "unreachable" | "refused" | "not connected";

/** The remote outage a not-run reason records under `whenLost: "not-run"`. */
export interface Outage {
  readonly remote: string;
  readonly state: OutageState;
  readonly why: string | null;
  readonly since: string | null;
}
