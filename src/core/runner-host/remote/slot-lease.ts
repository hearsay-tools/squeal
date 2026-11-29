import type { AbsolutePath, EpochMs, WorktreeId } from "../../types/common.js";
import {
  clockOf,
  type LeaseClock,
  type LeaseOptions,
  type LeaseOwner,
  leaseExpired,
  ownedBy,
  ownerOf,
} from "./lease.js";
import { changeMachinesSoon } from "./machines-store.js";
import { type MachineRecord, SLOT_PROVIDER } from "./provider.js";

export { SLOT_PROVIDER };

/*
 * Spec 026 D19.1 to D19.6 (row 026-50): the leases of a capped pool
 * (`maxLeases`), one slot record each, in `remote-machines.json` beside
 * the machines, under its lock, at `v: 1`. A slot record is stored under
 * the reserved provider kind `SLOT_PROVIDER` whatever the pool's kind, so
 * no machine reader of 0.1.670 or of today claims, evicts or renews it as
 * a machine (`shareable` is false for it, and no lane has provider
 * `"slot"`), and it passes 0.1.670's record check, so that daemon's
 * whole-file rewrite keeps it (D19.1, D19.9). A slot is keyed by
 * `(SLOT_PROVIDER, slotId(pool, slotIndex))`.
 *
 * A claim is one edit, before any provider call (D19.3): the pool's
 * expired slots dropped, the cap read live inside the edit, then refused
 * at the cap or written with the lowest free `slotIndex`. Expiry is the
 * machine lease's (`leaseExpired`, D19.4). The heartbeat and the release
 * of a slot alone are here; with a machine lease they ride on
 * `renewLease` and `releaseLease` (D19.5, D19.6).
 */

/** Whether `record` is a slot record, never a machine. */
export function isSlot(record: Pick<MachineRecord, "provider">): boolean {
  return record.provider === SLOT_PROVIDER;
}

/** D19.2: a slot record's id, `slot:<pool>:<slotIndex>`. */
export function slotId(pool: string, slotIndex: number): string {
  return `${SLOT_PROVIDER}:${pool}:${slotIndex}`;
}

/** A slot record's key, as `renewLease` and `releaseLease` take it. */
export type SlotKey = Pick<MachineRecord, "provider" | "id">;

/** A worktree's daemon asking for a lease of capped pool `pool`. */
export interface SlotClaimant {
  readonly pool: string;
  readonly repositoryKey: string;
  readonly worktreeId: WorktreeId;
  readonly worktreeRoot: AbsolutePath;
  /** Default `machineScope()`. */
  readonly scope?: string;
}

export interface SlotOptions extends LeaseOptions {
  /**
   * D18.6: the pool's `maxLeases` as the file stands now, called inside
   * the registry edit; `undefined`: the pool has no cap.
   */
  readonly maxLeases: () => number | undefined;
}

/**
 * What a claim answers: `held`, the claimant's slot record (kept, or
 * written now); `full`, refused at the cap with the counts (`leased`
 * unexpired slots of the pool, the cap read); `uncapped`, the pool has no
 * `maxLeases` now, so no slot is needed and none is written (D19.2).
 */
export type SlotClaim =
  | { readonly kind: "held"; readonly slot: MachineRecord }
  | { readonly kind: "full"; readonly leased: number; readonly maxLeases: number }
  | { readonly kind: "uncapped" };

/** D19.3: the unexpired slot records of `pool`, by `slotIndex`. */
export function slotsOf(
  machines: readonly MachineRecord[],
  pool: string,
  clock: LeaseClock,
): MachineRecord[] {
  return machines
    .filter((m) => isSlot(m) && m.pool === pool && !slotExpired(m, clock))
    .sort((a, b) => (a.slotIndex ?? 0) - (b.slotIndex ?? 0));
}

/**
 * D19.3: claims a lease of `claimant.pool`, in one edit under the
 * registry lock. The pool's expired slots are dropped first; an
 * unexpired slot the claimant holds in its scope is kept, its index
 * unchanged and its heartbeat written, even past a lowered cap. Review
 * 0.1.671 S1: once the pool has no cap, the claimant's own slot is removed
 * and the answer is `uncapped`.
 * Rejects as `changeMachinesSoon` does; nothing is written then.
 */
export async function claimSlot(claimant: SlotClaimant, options: SlotOptions): Promise<SlotClaim> {
  const owner = ownerOf(claimant);
  const clock = clockOf(options, owner.scope);
  const { pool } = claimant;
  let answer: SlotClaim = { kind: "uncapped" };
  await changeMachinesSoon(
    options.env,
    (machines) => {
      const ofPool = (m: MachineRecord) => isSlot(m) && m.pool === pool;
      const kept = machines.filter((m) => !ofPool(m) || !slotExpired(m, clock));
      const own = kept.find((m) => ofPool(m) && ownedBy(m.lease, owner));
      // Review 0.1.671 S1: the cap is read at every claim, the holder's too.
      const maxLeases = options.maxLeases();
      if (maxLeases === undefined) {
        // A pool with no cap has no slot records: the claimant's own goes.
        answer = { kind: "uncapped" };
        return kept.filter((m) => m !== own);
      }
      if (own !== undefined) {
        const slot = slotRecord(claimant, owner, own.slotIndex ?? 0, options.at, own);
        answer = { kind: "held", slot };
        return kept.map((m) => (m === own ? slot : m));
      }
      const held = kept.filter(ofPool);
      if (held.length >= maxLeases) {
        answer = { kind: "full", leased: held.length, maxLeases };
        return kept;
      }
      const taken = new Set(held.map((m) => m.slotIndex));
      let index = 0;
      while (taken.has(index)) index++;
      const slot = slotRecord(claimant, owner, index, options.at);
      answer = { kind: "held", slot };
      return [...kept, slot];
    },
    options.signal,
  );
  return answer;
}

/**
 * D19.5: the heartbeat of a slot held alone (a `local` or `ssh` pool):
 * rewrites its `leaseSeenAt` while `holder` holds it; false when it no
 * longer does (expired and dropped by another's claim), and the daemon
 * claims again.
 */
export async function renewSlot(
  slot: SlotKey,
  holder: LeaseOwner,
  options: Omit<LeaseOptions, "daemonLive">,
): Promise<boolean> {
  let held = false;
  await changeMachinesSoon(
    options.env,
    (machines) =>
      machines.map((m) => {
        if (!isSlotKey(m, slot) || !ownedBy(m.lease, holder)) return m;
        held = true;
        return { ...m, lease: { ...m.lease, leaseSeenAt: options.at } };
      }),
    options.signal,
  );
  return held;
}

/**
 * D19.6: removes `slot` while `holder` holds it (at the daemon's exit, or
 * when a bind attempt on its pool failed); true when it was removed.
 */
export async function releaseSlot(
  slot: SlotKey,
  holder: LeaseOwner,
  options: Omit<LeaseOptions, "daemonLive">,
): Promise<boolean> {
  let released = false;
  await changeMachinesSoon(
    options.env,
    (machines) =>
      machines.filter((m) => {
        const mine = isSlotKey(m, slot) && ownedBy(m.lease, holder);
        if (mine) released = true;
        return !mine;
      }),
    options.signal,
  );
  return released;
}

/** D19.4: a slot whose lease expired, or that has none (malformed). */
function slotExpired(record: MachineRecord, clock: LeaseClock): boolean {
  return record.lease == null || leaseExpired(record.lease, clock);
}

function isSlotKey(m: MachineRecord, key: SlotKey): boolean {
  return isSlot(m) && m.provider === key.provider && m.id === key.id;
}

/** D19.2: the slot record of `claimant`, seen `at`; `before`, the one it held, keeps its `createdAt`. */
function slotRecord(
  claimant: SlotClaimant,
  owner: LeaseOwner,
  slotIndex: number,
  at: EpochMs,
  before?: MachineRecord,
): MachineRecord {
  return {
    provider: SLOT_PROVIDER,
    id: slotId(claimant.pool, slotIndex),
    pool: claimant.pool,
    slotIndex,
    worktreeId: claimant.worktreeId,
    worktreeRoot: claimant.worktreeRoot,
    repositoryKey: claimant.repositoryKey,
    scope: owner.scope,
    status: "awake",
    createdAt: before?.createdAt ?? at,
    lastUsedAt: at,
    lease: {
      worktreeId: claimant.worktreeId,
      worktreeRoot: claimant.worktreeRoot,
      scope: owner.scope,
      leaseSeenAt: at,
    },
    destination: "",
    sshArgs: [],
    places: { node: "", cache: "" },
    capabilities: { hasGitRepository: false, sleepOnIdle: false, ephemeralHostKey: false },
    template: "",
    lastWorktreeId: claimant.worktreeId,
  };
}
