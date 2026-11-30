import { createHash } from "node:crypto";
import type { EpochMs } from "../../types/common.js";
import type { MetaRepo } from "../../types/store.js";
import { isLocalPool, type LanePool, type RemoteStack } from "./pools.js";
import type { MachineCore } from "./remote-key.js";
import type { RemoteLane } from "./settings.js";

/*
 * Spec 026 D26 (row 026-65): the last remote machine a connect verified
 * under `"remote-key"`, recorded where it is known (the lane's passing
 * check) and read by every worktree of the clone with no connect: the
 * dormant listing (D28.2) and the status line (D29.3). One `meta` row of
 * the clone's store per pool, shared by its worktrees (not one of
 * `WORKTREE_META_ROWS`), keyed by the pool's name (a legacy entry: its
 * `remote.json` key) and a hash of the settings that decide the machine.
 * A change to any of them reads no record (D26.2).
 */

/** The settings of a pool that decide which machine it reaches (D26.2). */
export type MachineSettings = Pick<RemoteLane, "provider" | "target" | "node" | "providerConfig">;

/** A remote pool as its record is keyed: its name (a legacy entry: its `remote.json` key) and settings. */
export interface VerifiedPool extends MachineSettings {
  readonly name: string;
}

/** What a stack reads: the pool whose record it took, the machine and the time of its check. */
export interface VerifiedMachine {
  readonly pool: string;
  readonly machine: MachineCore;
  readonly at: EpochMs;
}

/** `pool` of the repository entry `entryKey` as its record is keyed: a named pool by its name. */
export function verifiedPool(entryKey: string, pool: LanePool): VerifiedPool {
  const { provider, target, node, providerConfig } = pool;
  return {
    name: pool.name ?? entryKey,
    provider,
    ...(target === undefined ? {} : { target }),
    node,
    providerConfig,
  };
}

/** The shared `meta` row of `pool`'s record: its name and the hash of its machine settings. */
export function machineRecordMetaKey(pool: VerifiedPool): string {
  const { provider, target, node, providerConfig } = pool;
  const settings = sortedJson({ provider, target: target ?? null, node, providerConfig });
  const hash = createHash("sha256").update(settings).digest("hex").slice(0, 16);
  return `remote-machine:${hash}:${pool.name}`;
}

/** D26.1: `machine` verified for `pool` at `at`; a newer check replaces the last. */
export function recordVerifiedMachine(
  store: { readonly meta: MetaRepo },
  pool: VerifiedPool,
  machine: MachineCore,
  at: EpochMs,
): void {
  const { nodeVersion, platform, arch } = machine;
  store.meta.set(machineRecordMetaKey(pool), JSON.stringify({ nodeVersion, platform, arch, at }));
}

/**
 * D26.3: the record of the first remote pool of `found.stack`, in stack
 * order, that has one; `null` when none has. `found` is `stackFor`'s answer:
 * its `key` names a legacy entry's pool.
 */
export function verifiedMachine(
  store: { readonly meta: MetaRepo },
  found: { readonly key: string; readonly stack: RemoteStack },
): VerifiedMachine | null {
  for (const pool of found.stack.pools) {
    if (isLocalPool(pool)) continue;
    const named = verifiedPool(found.key, pool);
    const record = parsed(store.meta.get(machineRecordMetaKey(named)));
    if (record !== null) return { pool: named.name, ...record };
  }
  return null;
}

/** A stored record, or `null` for a missing or unreadable row. */
function parsed(text: string | null): Omit<VerifiedMachine, "pool"> | null {
  if (text === null) return null;
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (typeof value !== "object" || value === null) return null;
  const { nodeVersion, platform, arch, at } = value as Record<string, unknown>;
  if (typeof nodeVersion !== "string" || typeof platform !== "string") return null;
  if (typeof arch !== "string" || typeof at !== "number") return null;
  return { machine: { nodeVersion, platform, arch }, at };
}

/** `value` as JSON with every object's keys sorted, so equal settings hash equal. */
function sortedJson(value: unknown): string {
  return JSON.stringify(value, (_key, inner: unknown) =>
    inner !== null && typeof inner === "object" && !Array.isArray(inner)
      ? Object.fromEntries(Object.entries(inner).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : inner,
  );
}
