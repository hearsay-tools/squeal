import { RemoteRefusal } from "./connect.js";

/*
 * Row 026-59 (#330; spec 026 D11): a slow disk's refusal is not kept for
 * the machine's whole incarnation. It holds until `DISK_RECHECK_MS` after
 * its measurement; the next connect then measures the disk again, so a disk
 * that recovered is accepted. A machine that sleeps on idle is replaced at
 * most once per check and at most `REPLACEMENT_BUDGET.count` times in any
 * `REPLACEMENT_BUDGET.windowMs` (`replacementBudget`).
 */

/** How long a slow disk's refusal holds before the next connect measures the disk again. */
export const DISK_RECHECK_MS = 5 * 60_000;

/** The most machines replaced for a slow disk in any window, one per check. */
export const REPLACEMENT_BUDGET = { count: 2, windowMs: 60 * 60_000 } as const;

/** A slow disk refused the machine; `recheckAt`: when the next connect measures it again. */
export class DiskRefusal extends RemoteRefusal {
  constructor(
    text: string,
    readonly recheckAt: number,
  ) {
    super(text);
  }
}

/** The replacements a share spent for slow disks, and whether one more may start. */
export interface ReplacementBudget {
  /** `null` when a replacement may start at `at`; else why the machine is kept. */
  refusal(at: number): string | null;
  /** A replacement started at `at`, whether its removal succeeds or not. */
  spend(at: number): void;
}

/**
 * Row 026-59: at most `budget.count` replacements in any `budget.windowMs`,
 * and none within `checkMs` of the last, so each check replaces at most one
 * machine: the fresh machine a replacement brings is measured, and kept
 * when slow too, until its own recheck.
 */
export function replacementBudget(
  budget: { readonly count: number; readonly windowMs: number } = REPLACEMENT_BUDGET,
  checkMs = DISK_RECHECK_MS,
): ReplacementBudget {
  let spent: number[] = [];
  return {
    refusal(at) {
      spent = spent.filter((t) => at - t < budget.windowMs);
      const last = spent[spent.length - 1];
      if (last !== undefined && at - last < checkMs)
        return "it replaced a slow machine at this check";
      if (spent.length < budget.count) return null;
      return `${spent.length} of ${budget.count} replacements for a slow disk in the last ${windowText(budget.windowMs)} spent`;
    },
    spend(at) {
      spent.push(at);
    },
  };
}

/** `hour`, `2 hours`, `30 min`. */
function windowText(ms: number): string {
  const minutes = ms / 60_000;
  if (minutes % 60 !== 0) return `${minutes} min`;
  return minutes === 60 ? "hour" : `${minutes / 60} hours`;
}
