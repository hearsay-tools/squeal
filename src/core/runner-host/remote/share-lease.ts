import type { AbsolutePath, EpochMs } from "../../types/common.js";
import {
  type Claimant,
  claimLease,
  type KeepCap,
  type LeaseOwner,
  ownedBy,
  ownerOf,
  type Renewal,
  releaseLease,
  renewLease,
} from "./lease.js";
import { changeMachinesSoon, forgettingClaim } from "./machines-store.js";
import { type MachineRecord, type RemoteMachineProvider, shareable } from "./provider.js";
import type { Liveness } from "./prune-unused.js";
import type { SlotKey } from "./slot-lease.js";
import type { SshTarget } from "./ssh.js";

/*
 * Spec 026 D15.3 to D15.6 (row 026-46): the lease side of a worktree's
 * machine share (`machine-share.ts`) on a shareable machine. The share
 * claims before any provider call and passes the record claimed to
 * `acquire` (`MachineRequest.claimed`); while it holds the lease, an
 * unref'd timer renews it every `HEARTBEAT_MS`, and a renewal the registry
 * refuses (the lease was taken) tells the share, whose next reach claims
 * again. The share lets the lease go at its idle sleep (`sleeping`) and at
 * the daemon's exit (`detached`); each such release claims `deleting` the
 * machines the keep cap evicts, which are then released `unused` and
 * forgotten. At the exit those releases are bounded to `EXIT_EVICT_MS` in
 * total; one not finished stays `deleting` for the next prune.
 *
 * Spec 026 D19.5, D19.6 (row 026-52): a capped pool's slot rides on the
 * machine lease (`CarriedSlot`): while the share holds a lease, each
 * heartbeat renews both in one edit, and the idle sleep's and the exit's
 * release remove the slot in the lease's edit. A renewal that finds the
 * slot gone forgets it and says so (`slotLost`); the share claims again.
 */

/**
 * D19.5, D19.6: a capped pool's slot as a machine share sees it. The pool
 * router holds it (`pool-router.ts`); the share's lease carries its
 * heartbeat and its release while a machine lease is held.
 */
export interface CarriedSlot {
  /** The slot record held now; `null`: none. */
  held(): SlotKey | null;
  /**
   * D20.8: claims the slot when none is held, before any provider call;
   * false when the pool is full now. Rejects as the registry edit does.
   */
  claim(signal?: AbortSignal): Promise<boolean>;
  /** The registry no longer holds it for this worktree: a lease's edit removed it, or it was gone. */
  forget(): void;
  /** Whether a machine lease renews it now: true from a hold until the lease is dropped. */
  carry(on: boolean): void;
}

/** D15.6: how long the daemon's exit waits for the releases of the machines the keep cap evicted. */
export const EXIT_EVICT_MS = 20_000;

type Edit = (machines: readonly MachineRecord[]) => readonly MachineRecord[];
type Key = Pick<MachineRecord, "provider" | "id">;

export interface ShareLeaseOptions {
  readonly claimant: Claimant;
  readonly env: NodeJS.ProcessEnv;
  readonly cap: KeepCap;
  readonly heartbeatMs: number;
  readonly now: () => number;
  readonly log: (line: string) => void;
  /** A renewal found the lease of machine `id` no longer this worktree's. */
  readonly lost: (id: string) => void;
  /** A worktree's daemon, as a lease's holder; absent, `recordedDaemonLiveness`. For tests. */
  readonly daemonLive?: (root: AbsolutePath) => Liveness;
  /** D19.5: the capped pool's slot the lease carries; absent, no cap. */
  readonly slot?: CarriedSlot;
  /** D19.5: a renewal found the slot gone (forgotten already); the share claims again. */
  readonly slotLost?: () => void;
}

/** One worktree's lease on a shareable machine, as its share holds it. */
export interface ShareLease {
  /** D15.3: claims a machine; its record, held from now, or `null` when none was free. */
  claim(signal?: AbortSignal): Promise<MachineRecord | null>;
  /** The lease on machine `id` is held from now (a new machine's record was written leased). */
  hold(id: string): void;
  /** Whether this share holds the lease on machine `id`, as far as it knows. */
  holds(id: string): boolean;
  /**
   * Review 0.1.670 B2: `holds(id)`, and the registry confirmed it (a claim,
   * the record written, or a renewal) within the heartbeat's period on the
   * share's clock. False after a longer pause, such as a suspended host,
   * whatever renewal is still pending: the share then claims again.
   */
  confirmed(id: string): boolean;
  /** The machine whose lease it holds; `null`: none. */
  held(): string | null;
  /** The heartbeat stopped and the lease forgotten here, the registry left as it is. */
  drop(): void;
  /**
   * Review 0.1.676 B1: `key`'s machine claimed `deleting` in one edit,
   * only while it is still this worktree's: leased to it, or unleased with
   * it as the last worktree. The record claimed, which the caller releases
   * and forgets (`forgettingClaim`); `null` when another worktree took it.
   */
  claimRemoval(key: Key): Promise<MachineRecord | null>;
  /**
   * D15.5, D15.6: the held lease let go as `status` (none held: only the
   * keep cap of `key`'s group runs); the records the keep cap claimed
   * `deleting`, which the caller releases (`releaseEvicted`).
   */
  release(key: Key, status: "sleeping" | "detached"): Promise<readonly MachineRecord[]>;
}

export function shareLease(options: ShareLeaseOptions): ShareLease {
  const { env } = options;
  // Review 0.1.670 B1: claimed, renewed and released as one owner, its scope fixed now.
  const owner: LeaseOwner = ownerOf(options.claimant);
  const claimant = { ...options.claimant, scope: owner.scope };
  const live = options.daemonLive === undefined ? {} : { daemonLive: options.daemonLive };
  let held: string | null = null;
  /** B2: when the registry last confirmed the lease held, on the share's clock. */
  let confirmedAt = Number.NEGATIVE_INFINITY;
  let timer: NodeJS.Timeout | null = null;
  /** Each hold or drop; a renewal answered after another began says nothing. */
  let generation = 0;

  const stop = () => {
    if (timer !== null) clearInterval(timer);
    timer = null;
    options.slot?.carry(false);
  };
  /** D19.5: one edit renews the machine lease and the slot it carries; `slot` true with none held. */
  const renewed = async (id: string, at: EpochMs): Promise<Renewal> => {
    const key = { provider: claimant.provider, id };
    const slot = options.slot?.held() ?? null;
    if (slot === null) return { machine: await renewLease(key, owner, { env, at }), slot: true };
    return renewLease(key, owner, { env, at, slot });
  };
  /** The lease on `id` held, as the registry confirmed it `seen` (the time its edit wrote). */
  const hold = (id: string, seen = options.now()) => {
    stop();
    held = id;
    confirmedAt = seen;
    const at = ++generation;
    let renewing = false;
    timer = setInterval(() => {
      if (renewing) return;
      renewing = true;
      const renewedAt = options.now();
      renewed(id, renewedAt as EpochMs)
        .then(({ machine: still, slot }) => {
          if (generation !== at) return;
          if (!slot) {
            options.slot?.forget();
            options.slotLost?.();
          }
          if (still) {
            confirmedAt = renewedAt;
            return;
          }
          stop();
          held = null;
          generation++;
          options.lost(id);
        })
        .catch((error: unknown) => {
          options.log(`remote machine ${id}: lease not renewed: ${String(error)}`);
        })
        .finally(() => {
          renewing = false;
        });
    }, options.heartbeatMs);
    timer.unref();
    options.slot?.carry(true);
  };
  const drop = () => {
    stop();
    held = null;
    generation++;
  };

  return {
    async claim(signal) {
      const at = options.now();
      const claimed = await claimLease(claimant, {
        env,
        at: at as EpochMs,
        ...live,
        ...(signal === undefined ? {} : { signal }),
      });
      if (claimed === null) drop();
      else hold(claimed.id, at);
      return claimed;
    },
    hold: (id) => hold(id),
    holds: (id) => held === id,
    confirmed: (id) => held === id && options.now() - confirmedAt <= options.heartbeatMs,
    held: () => held,
    drop,
    async claimRemoval(key) {
      drop();
      let claimed: MachineRecord | null = null;
      await changeMachinesSoon(env, (machines) =>
        machines.map((m) => {
          if (m.provider !== key.provider || m.id !== key.id || !removable(m, owner)) return m;
          claimed = { ...m, status: "deleting", lease: null };
          return claimed;
        }),
      );
      return claimed;
    },
    async release(key, status) {
      drop();
      // D19.6: the slot goes in the lease's edit.
      const slot = options.slot?.held() ?? null;
      const { evicted } = await releaseLease(key, owner, {
        env,
        at: options.now() as EpochMs,
        status,
        cap: options.cap,
        ...live,
        ...(slot === null ? {} : { slot }),
      });
      if (slot !== null) options.slot?.forget();
      return evicted;
    },
  };
}

/**
 * The edit that writes `record`, a machine acquired just now and leased to
 * its worktree, by `(provider, id)`: it replaces the record of that machine
 * (keeping its `createdAt`), and a non-shareable one replaces the
 * non-shareable record of its worktree as `recordMachine` did. `stale`, a
 * claimed record the provider did not reuse, is dropped while still leased
 * to this worktree.
 */
export function recordingAcquired(record: MachineRecord, stale: MachineRecord | null): Edit {
  const mine = (m: MachineRecord) =>
    m.provider === record.provider &&
    (m.id === record.id ||
      (!shareable(m) && !shareable(record) && m.worktreeId === record.worktreeId) ||
      (stale !== null &&
        m.id === stale.id &&
        record.lease != null &&
        ownedBy(m.lease, record.lease)));
  return (machines) => {
    const before = machines.find((m) => m.provider === record.provider && m.id === record.id);
    return [
      ...machines.filter((m) => !mine(m)),
      before === undefined ? record : { ...record, createdAt: before.createdAt },
    ];
  };
}

/**
 * B1: whether `m` is still `owner`'s to remove: not claimed `deleting`,
 * and leased to it, or unleased with its worktree the last to hold it.
 * A machine another worktree claimed since is that worktree's.
 */
function removable(m: MachineRecord, owner: LeaseOwner): boolean {
  if (m.status === "deleting") return false;
  if (m.lease != null) return ownedBy(m.lease, owner);
  return (m.lastWorktreeId ?? m.worktreeId) === owner.worktreeId;
}

/**
 * Spec 029 D3.2: the edit that records `ssh` as the target of `key`'s
 * machine, which its wake moved there: its `destination` and `sshArgs`,
 * whoever holds it now, so `squeal ps` and `squeal remote list` name the
 * address it answers at.
 */
export function retargeting(key: Key, ssh: SshTarget): Edit {
  return (machines) =>
    machines.map((m) =>
      m.provider === key.provider && m.id === key.id
        ? { ...m, destination: ssh.destination, sshArgs: ssh.args ?? [] }
        : m,
    );
}

/** Spec 029 D3.2: whether `a` and `b` reach the same address with the same flags. */
export function sameTarget(a: SshTarget, b: SshTarget): boolean {
  const as = a.args ?? [];
  const bs = b.args ?? [];
  return (
    a.destination === b.destination && as.length === bs.length && as.every((x, i) => x === bs[i])
  );
}

/** The edit that drops the record of `key`'s machine. */
export function forgettingMachine(key: Key): Edit {
  return (machines) => machines.filter((m) => m.provider !== key.provider || m.id !== key.id);
}

export interface EvictedRelease {
  readonly provider: RemoteMachineProvider;
  readonly config: Readonly<Record<string, unknown>>;
  readonly env: NodeJS.ProcessEnv;
  readonly log: (line: string) => void;
  readonly signal?: AbortSignal;
}

/**
 * D15.7: each machine the keep cap claimed `deleting`, released `unused`
 * and its claim forgotten, all at once. One whose release fails or is
 * aborted stays `deleting`: the next prune releases it. Never rejects.
 */
export async function releaseEvicted(
  evicted: readonly MachineRecord[],
  options: EvictedRelease,
): Promise<void> {
  const { env, signal } = options;
  await Promise.all(
    evicted.map(async (record) => {
      try {
        await options.provider.reattach(record, options.config, env).release("unused", signal);
        await changeMachinesSoon(env, forgettingClaim(record), signal);
        options.log(`remote machine ${record.id} released: over the lane's keep cap`);
      } catch (error) {
        options.log(
          `remote machine ${record.id} not released, left deleting for the next prune: ${String(error)}`,
        );
      }
    }),
  );
}

/**
 * D15.6: `releaseEvicted` at the daemon's exit, bounded to `ms` in total:
 * the releases are aborted then, each not finished is named in the log,
 * and the exit goes on without them.
 */
export async function releaseEvictedAtExit(
  evicted: readonly MachineRecord[],
  options: Omit<EvictedRelease, "signal">,
  ms = EXIT_EVICT_MS,
): Promise<void> {
  if (evicted.length === 0) return;
  const bound = new AbortController();
  const open = new Set(evicted.map((record) => record.id));
  let timer: NodeJS.Timeout | undefined;
  const deadline = new Promise<void>((resolve) => {
    timer = setTimeout(() => {
      bound.abort(new Error(`not released within ${ms / 1000} s of the daemon's exit`));
      for (const id of open) {
        options.log(
          `remote machine ${id} not released within ${ms / 1000} s of the daemon's exit, left deleting for the next prune`,
        );
      }
      resolve();
    }, ms);
  });
  const each = evicted.map((record) =>
    releaseEvicted([record], { ...options, signal: bound.signal }).finally(() =>
      open.delete(record.id),
    ),
  );
  await Promise.race([Promise.all(each), deadline]);
  clearTimeout(timer);
}
