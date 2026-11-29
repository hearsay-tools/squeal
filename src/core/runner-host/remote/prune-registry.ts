import { type LeaseClock, leaseExpired } from "./lease.js";
import type { MachineRecord } from "./provider.js";

/*
 * The prune's registry edits, made in its one edit before any release.
 * N1 and row 026-45: `claiming` writes the automatic prune's scope into
 * records of none and drops expired machine leases.
 *
 * Spec 026 D19.4, D23.3 (row 026-53): the prune's part in slot records. A
 * slot record (`isSlot`) is never a machine: it is never reattached,
 * released or claimed `deleting`, and no provider is called for it. The
 * prune removes one whose lease expired as `slotsOf` judges it (a slot
 * with no lease counts as expired; in its own scope a holder confirmed
 * absent, such as the daemon of a removed worktree, ends it at once), and
 * keeps a held one. It is removed in the prune's one registry edit, only
 * while it is as read: a slot claimed again or heartbeated meanwhile stays.
 */

/** Whether the slot record `slot` no longer holds (D19.4). */
export function slotExpired(slot: MachineRecord, clock: LeaseClock): boolean {
  return slot.lease == null || leaseExpired(slot.lease, clock);
}

/**
 * The edit that drops each of `expired` still as read: the same id and
 * pool, and the same lease (holder, scope, heartbeat) or still none. Each
 * dropped is added to `removed`.
 */
export function droppingSlots(
  expired: readonly MachineRecord[],
  removed: MachineRecord[],
): (machines: readonly MachineRecord[]) => readonly MachineRecord[] {
  return (machines) =>
    machines.filter((m) => {
      const read = expired.find((r) => asRead(m, r));
      if (read !== undefined) removed.push(m);
      return read === undefined;
    });
}

function asRead(now: MachineRecord, read: MachineRecord): boolean {
  if (now.provider !== read.provider || now.id !== read.id || now.pool !== read.pool) return false;
  const a = now.lease ?? null;
  const b = read.lease ?? null;
  if (a === null || b === null) return a === b;
  return a.worktreeId === b.worktreeId && a.scope === b.scope && a.leaseSeenAt === b.leaseSeenAt;
}

/**
 * N1: the edit writing `scope` into each of `records` still without one.
 * Row 026-45 (D15.8): and dropping each `expired` lease still as read.
 */
export function claiming(
  records: readonly MachineRecord[],
  scope: string | undefined,
  expired: readonly MachineRecord[],
): (machines: readonly MachineRecord[]) => readonly MachineRecord[] {
  const ids = new Set(records.map((r) => `${r.provider}\0${r.worktreeId}\0${r.id}`));
  const stale = new Map(expired.map((r) => [`${r.provider}\0${r.id}`, r.lease]));
  return (machines) =>
    machines.map((m) => {
      const seen = stale.get(`${m.provider}\0${m.id}`);
      const unleased =
        seen != null &&
        m.lease?.worktreeId === seen.worktreeId &&
        m.lease.scope === seen.scope &&
        m.lease.leaseSeenAt === seen.leaseSeenAt
          ? { ...m, lease: null }
          : m;
      return scope !== undefined &&
        unleased.scope === undefined &&
        ids.has(`${m.provider}\0${m.worktreeId}\0${m.id}`)
        ? { ...unleased, scope }
        : unleased;
    });
}
