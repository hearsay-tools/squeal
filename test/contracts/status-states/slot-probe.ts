import { loadUserConfig } from "../../../src/core/daemon/user-config.js";
import { heldPermits, slowSlotDir } from "../../../src/core/slow/slot.js";
import { slotFiles } from "../../../src/core/slow/slot-files.js";
import { pidRuns } from "../../../src/core/status/slot-holders.js";
import { SLOW_GROUP } from "../../../src/core/types/scheduler.js";

/*
 * Row 032-13: what `slowSlotOf` read outside the store, recorded as the
 * golden's probes: the slow slot's permits as `heldPermits` gives them, from
 * the directory `slowSlotDirOf` names, and which holder pids `pidRuns` finds.
 */

/** The slot directory `slowSlotDirOf` names for a worktree of `commonDir`. */
export function slowSlotDirFor(commonDir: string): string {
  const scope = loadUserConfig({ env: process.env }).config.capacity.groupSlotScope;
  const base = slowSlotDir();
  return scope === "user" ? base : slotFiles(SLOW_GROUP, scope).dir(base, commonDir);
}

export interface SlotProbes {
  readonly pidsRunning: readonly number[];
  readonly slowSlotPermits: {
    readonly permits: number;
    readonly held: readonly { readonly record: unknown; readonly unknown: boolean }[];
  };
}

/** The probes of a read whose `slowSlot` is `slot`, of the worktree at `commonDir`. */
export function slotProbes(commonDir: string, slot: { readonly permits: number }): SlotProbes {
  const held = heldPermits({
    dir: slowSlotDirFor(commonDir),
    permits: slot.permits,
    group: SLOW_GROUP,
  });
  const pids = held.flatMap(({ record }) => (record.kind === "holder" ? [record.pid] : []));
  return {
    pidsRunning: [...new Set(pids)].filter(pidRuns).sort((a, b) => a - b),
    slowSlotPermits: {
      permits: slot.permits,
      held: held.map(({ record, unknown }) => ({ record, unknown: unknown === true })),
    },
  };
}
