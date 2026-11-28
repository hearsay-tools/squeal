import { recordedDaemonLiveness } from "../../daemon/ensure.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../types/common.js";
import { changeMachinesSoon } from "./machines-store.js";
import { machineScope, worktreePresence } from "./presence.js";
import { type MachineLease, type MachineRecord, shareable } from "./provider.js";
import type { Liveness } from "./prune-unused.js";

/*
 * Spec 026 D15 (row 026-45): worktrees of one repository share its
 * shareable machines (`shareable`) by lease. A daemon claims a machine
 * before any provider call, in one edit under the registry lock: its own
 * lease first, then an unleased machine of the same provider, repository
 * and template, the one its worktree held last first, then the newest
 * (D15.3). It renews the lease every `HEARTBEAT_MS`; a lease unrenewed
 * for `LEASE_TTL_MS` is expired in any scope, and in the holder's own
 * scope at once when its worktree's daemon is confirmed absent (D15.4).
 * Releasing writes the machine `sleeping` or `detached`, unleased, and in
 * the same edit claims `deleting` each machine the keep cap evicts
 * (D15.7). A machine is keyed here by `(provider, id)`, never by worktree.
 *
 * Review 0.1.670 B1: a lease's owner is its worktree in its scope
 * (`LeaseOwner`): a worktree ID hashes only the path, so equal paths on two
 * hosts or mount namespaces share one. A claim prefers its own lease only
 * when both match, and a renewal or release from another scope is refused.
 */

export const HEARTBEAT_MS = 60_000;
export const LEASE_TTL_MS = 10 * 60_000;
const HOUR_MS = 3_600_000;

/** Which machines may stand in for each other (D15.3). */
export interface MachineGroup {
  readonly provider: string;
  readonly repositoryKey: string;
  readonly template: string;
}

/** A worktree's daemon asking for a machine of `MachineGroup`. */
export interface Claimant extends MachineGroup {
  readonly worktreeId: WorktreeId;
  readonly worktreeRoot: AbsolutePath;
  /** Default `machineScope()`. */
  readonly scope?: string;
}

/** Review 0.1.670 B1: who holds a lease: a worktree, in the scope its daemon runs in. */
export interface LeaseOwner {
  readonly worktreeId: WorktreeId;
  /** `machineScope()` of the holder; `""`: not known (an older record), which no owner matches. */
  readonly scope: string;
}

/** B1: whether `lease` is `owner`'s: its worktree and its scope both. */
export function ownedBy(
  lease: MachineLease | null | undefined,
  owner: LeaseOwner,
): lease is MachineLease {
  return (
    lease != null &&
    lease.scope !== "" &&
    lease.worktreeId === owner.worktreeId &&
    lease.scope === owner.scope
  );
}

/** B1: the owner `claimant` claims as, in its scope (default `machineScope()`). */
export function ownerOf(claimant: Pick<Claimant, "worktreeId" | "scope">): LeaseOwner {
  return { worktreeId: claimant.worktreeId, scope: claimant.scope ?? machineScope() };
}

/** What judges a lease: the time, the judge's scope, and its worktrees' daemons. */
export interface LeaseClock {
  readonly now: EpochMs;
  readonly here: string;
  readonly daemonLive: (root: AbsolutePath) => Liveness;
}

/** D15.7: the lane's keep cap. */
export interface KeepCap {
  readonly keep: number;
  /** `0`: never by age. */
  readonly keepHours: number;
}

/** A machine the keep cap evicts: over `keep`, or unleased past `keepHours`. */
export interface Eviction {
  readonly record: MachineRecord;
  readonly why: "keep" | "age";
  /** How long it has been unleased (`unleasedSince`). */
  readonly idleMs: number;
  /** Its last worktree is confirmed gone, in this scope. */
  readonly gone: boolean;
}

export interface LeaseOptions {
  readonly env: NodeJS.ProcessEnv;
  readonly at: EpochMs;
  readonly signal?: AbortSignal;
  /** Default `recordedDaemonLiveness`. */
  readonly daemonLive?: (root: AbsolutePath) => Liveness;
}

type Key = Pick<MachineRecord, "provider" | "id">;

/**
 * D15.4: whether `lease` no longer holds. Its own scope's holder confirmed
 * absent: expired; confirmed live: held, however old (row 026-45's choice:
 * a live daemon is never raced for its machine). Else after `LEASE_TTL_MS`.
 */
export function leaseExpired(lease: MachineLease, clock: LeaseClock): boolean {
  if (lease.scope !== "" && lease.scope === clock.here) {
    const live = clock.daemonLive(lease.worktreeRoot);
    if (live === "absent") return true;
    if (live === "alive") return false;
  }
  return clock.now - lease.leaseSeenAt > LEASE_TTL_MS;
}

/** The lease holding `record` now; `null` when there is none or it expired. */
export function heldBy(record: MachineRecord, clock: LeaseClock): MachineLease | null {
  const lease = record.lease ?? null;
  return lease === null || leaseExpired(lease, clock) ? null : lease;
}

/** When `record` was last used: its latest detach, use or heartbeat. */
export function lastActive(record: MachineRecord): EpochMs {
  return Math.max(record.detachedAt ?? 0, record.lastUsedAt, record.lease?.leaseSeenAt ?? 0);
}

/**
 * D15.7: since when `record` has been unleased: its `detachedAt` once a
 * release wrote it (as 026-43's `detachedSince`), else its last use.
 */
export function unleasedSince(record: MachineRecord): EpochMs {
  return record.lease == null && record.detachedAt !== undefined
    ? record.detachedAt
    : lastActive(record);
}

export function inGroup(record: MachineRecord, group: MachineGroup): boolean {
  return (
    record.provider === group.provider &&
    record.repositoryKey === group.repositoryKey &&
    (record.template ?? "") === group.template
  );
}

/**
 * D15.3: the machine `claimant` takes, or `undefined` when none may be: a
 * new one is made. B1: its own lease is one of its worktree in its scope
 * (default `clock.here`); one of its worktree ID in another scope is
 * judged as any other's.
 */
export function pickForClaim(
  machines: readonly MachineRecord[],
  claimant: Claimant,
  clock: LeaseClock,
): MachineRecord | undefined {
  const group = machines.filter(
    (m) => shareable(m) && m.status !== "deleting" && inGroup(m, claimant),
  );
  const self = { worktreeId: claimant.worktreeId, scope: claimant.scope ?? clock.here };
  const own = group.find((m) => ownedBy(m.lease, self));
  if (own !== undefined) return own;
  const affinity = (m: MachineRecord) => (m.lastWorktreeId === claimant.worktreeId ? 1 : 0);
  return group
    .filter((m) => heldBy(m, clock) === null)
    .sort((a, b) => affinity(b) - affinity(a) || lastActive(b) - lastActive(a))[0];
}

/**
 * D15.3: claims and leases a machine for `claimant`, in one edit under the
 * registry lock: the record as claimed (`awake`, leased, used `at`), or
 * `null` when none may be taken. Rejects as `changeMachinesSoon` does.
 */
export async function claimLease(
  claimant: Claimant,
  options: LeaseOptions,
): Promise<MachineRecord | null> {
  const { scope } = ownerOf(claimant);
  const clock = clockOf(options, scope);
  let claimed: MachineRecord | null = null;
  await changeMachinesSoon(
    options.env,
    (machines) => {
      const pick = pickForClaim(machines, { ...claimant, scope }, clock);
      if (pick === undefined) return machines;
      claimed = {
        ...pick,
        worktreeId: claimant.worktreeId,
        worktreeRoot: claimant.worktreeRoot,
        scope,
        lastWorktreeId: claimant.worktreeId,
        status: "awake",
        lastUsedAt: options.at,
        lease: {
          worktreeId: claimant.worktreeId,
          worktreeRoot: claimant.worktreeRoot,
          scope,
          leaseSeenAt: options.at,
        },
      };
      return machines.map((m) => (isKey(m, pick) ? (claimed as MachineRecord) : m));
    },
    options.signal,
  );
  return claimed;
}

/**
 * D15.4: the heartbeat. Rewrites `leaseSeenAt` of `key`'s lease while
 * `holder` holds it; false when it no longer does (taken, released, the
 * machine `deleting` or gone, or B1 the lease of its worktree ID in
 * another scope): the daemon claims again before its next use.
 */
export async function renewLease(
  key: Key,
  holder: LeaseOwner,
  options: Omit<LeaseOptions, "daemonLive">,
): Promise<boolean> {
  let held = false;
  await changeMachinesSoon(
    options.env,
    (machines) =>
      machines.map((m) => {
        if (!isKey(m, key) || m.status === "deleting" || !ownedBy(m.lease, holder)) return m;
        held = true;
        return { ...m, lease: { ...m.lease, leaseSeenAt: options.at } };
      }),
    options.signal,
  );
  return held;
}

/**
 * D15.5, D15.6: `holder` lets `key`'s machine go, in one edit: written
 * `status` (`sleeping` at idle, `detached` at exit), unleased, detached
 * `at`; then the keep cap of its group claims `deleting` each machine it
 * evicts. Resolves the record released (`null` when `holder` no longer
 * held it, B1 also when another scope holds it) and those claimed
 * `deleting`, which the caller releases (`unused`) and forgets
 * (`forgettingClaim`).
 */
export async function releaseLease(
  key: Key,
  holder: LeaseOwner,
  options: LeaseOptions & { readonly status: "sleeping" | "detached"; readonly cap: KeepCap },
): Promise<{ released: MachineRecord | null; evicted: readonly MachineRecord[] }> {
  const clock = clockOf(options, holder.scope);
  let released: MachineRecord | null = null;
  let evicted: MachineRecord[] = [];
  await changeMachinesSoon(
    options.env,
    (machines) => {
      const freed = machines.map((m) => {
        if (!isKey(m, key) || m.status === "deleting" || !ownedBy(m.lease, holder)) return m;
        released = { ...m, status: options.status, lease: null, detachedAt: options.at };
        return released;
      });
      const record = released ?? freed.find((m) => isKey(m, key));
      if (record === undefined || !shareable(record)) return freed;
      const group = {
        provider: record.provider,
        repositoryKey: record.repositoryKey,
        template: record.template ?? "",
      };
      const doomed = evictions(freed, group, options.cap, clock);
      evicted = doomed.map(({ record: r }) => ({ ...r, status: "deleting" }));
      return freed.map((m) => evicted.find((e) => isKey(e, m)) ?? m);
    },
    options.signal,
  );
  return { released, evicted };
}

/**
 * D15.7: the unleased machines of `group` the cap evicts: each unused past
 * `keepHours`, then of the rest all but `keep`, those whose last worktree
 * is gone first, then the least recently used.
 */
export function evictions(
  machines: readonly MachineRecord[],
  group: MachineGroup,
  cap: KeepCap,
  clock: LeaseClock,
): Eviction[] {
  const of = (record: MachineRecord, why: Eviction["why"]): Eviction => ({
    record,
    why,
    idleMs: Math.max(0, clock.now - unleasedSince(record)),
    gone: record.scope === clock.here && worktreePresence(record.worktreeRoot) === "gone",
  });
  const free = machines.filter(
    (m) =>
      shareable(m) && m.status !== "deleting" && inGroup(m, group) && heldBy(m, clock) === null,
  );
  const aged =
    cap.keepHours > 0
      ? free.filter((m) => clock.now - unleasedSince(m) >= cap.keepHours * HOUR_MS)
      : [];
  const rest = free
    .filter((m) => !aged.includes(m))
    .map((m) => of(m, "keep"))
    .sort(
      (a, b) =>
        Number(b.gone) - Number(a.gone) || unleasedSince(a.record) - unleasedSince(b.record),
    );
  return [
    ...aged.map((m) => of(m, "age")),
    ...rest.slice(0, Math.max(0, rest.length - Math.max(0, cap.keep))),
  ];
}

function isKey(m: Key, key: Key): boolean {
  return m.provider === key.provider && m.id === key.id;
}

function clockOf(options: LeaseOptions, here: string): LeaseClock {
  return {
    now: options.at,
    here,
    daemonLive: options.daemonLive ?? ((root) => recordedDaemonLiveness(root)),
  };
}
