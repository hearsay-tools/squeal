import { recordedDaemonLiveness } from "../core/daemon/ensure.js";
import {
  groupOf,
  heldBy,
  inGroup,
  type LeaseClock,
  unleasedSince,
} from "../core/runner-host/remote/lease.js";
import type { Machines } from "../core/runner-host/remote/machines-store.js";
import {
  isLocalPool,
  type LanePool,
  laneOfRecord,
  machineLaneOf,
} from "../core/runner-host/remote/pools.js";
import { machineScope, worktreePresence } from "../core/runner-host/remote/presence.js";
import { type MachineRecord, shareable } from "../core/runner-host/remote/provider.js";
import { slotExpired } from "../core/runner-host/remote/prune-registry.js";
import { detachedSince, durationText } from "../core/runner-host/remote/prune-unused.js";
import { keepHoursOf, keepOf, type RemoteSettings } from "../core/runner-host/remote/settings.js";
import { isSlot } from "../core/runner-host/remote/slot-lease.js";
import type { CliIo } from "./main.js";

/*
 * Spec 026 D12.3 (row 026-10), D17.2 (row 026-45), D23.2 (row 026-53):
 * `squeal pools list` (D30.2, row 026-103). Records with no pool are listed first, one line
 * each, as before pools. Then each pool of `pools.json`, and each pool
 * name a record carries that `pools.json` no longer has (orphaned): its
 * provider, `leased <n> / <maxLeases>` (its slot records; for an uncapped
 * pool its machines' held leases), each slot's index, worktree, scope and
 * heartbeat age, then its machines. `--json` is additive: `machines` holds
 * machines only (each with its `pool`), `slots` the slot records, `pools`
 * each pool's `provider`, `maxLeases`, `leased`, `keep`, `kept` and
 * `orphaned`, by name.
 */

/** D23.2: what `--json` names of one pool. */
export interface PoolListing {
  /** `null`: the pool is orphaned, so its provider is not known. */
  readonly provider: string | null;
  readonly maxLeases: number | null;
  /** Unexpired slot records; for an uncapped pool, its machines whose lease holds. */
  readonly leased: number;
  /** The pool's `keep`; `null` for the local pool or an orphaned one. */
  readonly keep: number | null;
  /** Its unleased shareable machines, none `deleting`. */
  readonly kept: number;
  /** `pools.json` no longer has the pool. */
  readonly orphaned: boolean;
}

export function listMachines(
  io: CliIo,
  read: Machines,
  settings: RemoteSettings,
  json: boolean,
): number {
  const at = Date.now();
  const clock: LeaseClock = {
    now: at,
    here: machineScope(),
    daemonLive: (root) => recordedDaemonLiveness(root),
  };
  const machines = read.machines.filter((m) => !isSlot(m));
  const presence = new Map(machines.map((m) => [m, worktreePresence(m.worktreeRoot)]));
  const rows = machines.map((m) => ({
    ...m,
    worktreeExists: presence.get(m) === "present",
    ...(m.status === "detached" ? { noDaemonForMs: Math.max(0, at - detachedSince(m)) } : {}),
    ...(m.pool !== undefined && laneOfRecord(settings, m) === null ? { orphaned: true } : {}),
    ...sharing(m, machines, machineLaneOf(settings, m), clock),
  }));
  const slots = read.machines.filter(isSlot).map((s) => ({
    ...s,
    leaseHeld: !slotExpired(s, clock),
    ...(s.lease == null ? {} : { heartbeatAgeMs: at - s.lease.leaseSeenAt }),
  }));
  const pools = poolsOf(settings, machines, read.machines.filter(isSlot), clock);
  if (json) {
    io.stdout(`${JSON.stringify({ path: read.path, machines: rows, slots, pools }, null, 2)}\n`);
    return 0;
  }
  if (rows.length === 0 && slots.length === 0 && Object.keys(pools).length === 0) {
    io.stdout(`No pools or remote machines tracked (${read.path}).\n`);
    return 0;
  }
  const line = (m: (typeof rows)[number]) =>
    `  ${m.id}  ${m.provider}  ${m.status}  ${m.worktreeRoot}${m.worktreeExists ? "" : " (worktree removed)"}  last used ${new Date(m.lastUsedAt).toISOString()}${m.noDaemonForMs === undefined ? "" : `  no daemon for ${durationText(m.noDaemonForMs)}`}${m.orphaned === true && Object.hasOwn(settings.pools, m.pool ?? "") ? "  orphaned: its pool is of another provider now" : ""}${sharingText(m)}\n`;
  const out = rows.filter((m) => m.pool === undefined).map(line);
  for (const [name, pool] of Object.entries(pools)) {
    out.push(poolHead(name, pool));
    for (const s of slots.filter((r) => r.pool === name)) out.push(slotLine(s));
    for (const m of rows.filter((r) => r.pool === name)) out.push(line(m));
  }
  // Row 026-37 (#301): machines of removed worktrees bill until released.
  // Review 0.1.658 B2: only a path confirmed missing counts, as the prune counts it.
  const orphans = machines.filter((m) => presence.get(m) === "gone" && !shareable(m)).length;
  const tail =
    orphans === 0
      ? ""
      : `${orphans} machine${orphans === 1 ? "" : "s"} of removed worktrees; \`squeal pools prune\` releases ${orphans === 1 ? "it" : "them"}.\n`;
  io.stdout(`Pools and machines (${read.path}):\n${out.join("")}${tail}`);
  return 0;
}

/** D23.2: each pool of `settings`, then each pool name a record carries that `settings` lacks. */
function poolsOf(
  settings: RemoteSettings,
  machines: readonly MachineRecord[],
  slots: readonly MachineRecord[],
  clock: LeaseClock,
): Record<string, PoolListing> {
  const pools: Record<string, PoolListing> = {};
  const names = [
    ...Object.keys(settings.pools),
    ...[...slots, ...machines].flatMap((r) => (r.pool === undefined ? [] : [r.pool])),
  ];
  for (const name of names) {
    if (Object.hasOwn(pools, name)) continue;
    const pool = Object.hasOwn(settings.pools, name) ? settings.pools[name] : undefined;
    const own = machines.filter((m) => m.pool === name);
    const held = slots.filter((s) => s.pool === name && !slotExpired(s, clock)).length;
    const lane = pool === undefined || isLocalPool(pool) ? undefined : (pool as LanePool);
    pools[name] = {
      provider: pool?.provider ?? null,
      maxLeases: pool?.maxLeases ?? null,
      leased:
        pool?.maxLeases === undefined ? own.filter((m) => heldBy(m, clock) !== null).length : held,
      keep: lane === undefined ? null : keepOf(lane),
      kept: own.filter((m) => shareable(m) && m.status !== "deleting" && heldBy(m, clock) === null)
        .length,
      orphaned: pool === undefined,
    };
  }
  return pools;
}

/** `pool lan (ssh): leased 1 / 2`, `pool gone: orphaned, pools.json has no such pool`. */
function poolHead(name: string, pool: PoolListing): string {
  if (pool.orphaned) return `pool ${name}: orphaned, pools.json has no such pool\n`;
  const cap = pool.maxLeases === null ? "no maxLeases" : String(pool.maxLeases);
  return `pool ${name} (${pool.provider}): leased ${pool.leased} / ${cap}\n`;
}

/** `  slot 0  /w/a (scope)  heartbeat 12 s ago`, or `expired` when its lease no longer holds. */
function slotLine(s: MachineRecord & { leaseHeld: boolean; heartbeatAgeMs?: number }): string {
  const lease = s.lease;
  const scope = lease == null || lease.scope === "" ? "" : ` (${lease.scope})`;
  const age = s.heartbeatAgeMs === undefined ? "" : `, heartbeat ${ageText(s.heartbeatAgeMs)} ago`;
  const state = s.leaseHeld ? "" : "  expired, `squeal pools prune` removes it";
  return `  slot ${s.slotIndex ?? "?"}  ${lease?.worktreeRoot ?? s.worktreeRoot}${scope}${age}${state}\n`;
}

/** D17.2: what `list` adds for a shareable machine. */
interface Sharing {
  readonly shareable: true;
  /** The lease holds now: not absent, not expired. */
  readonly leaseHeld: boolean;
  readonly heartbeatAgeMs?: number;
  /** The lane's cap; `null` when the record has no lane (`laneOfRecord`). */
  readonly keep: number | null;
  readonly keepHours: number | null;
  /** Unleased: the unleased machines of its group, itself included. */
  readonly kept?: number;
  /** Unleased: the time left under `keepHours`; `null` when kept with no age limit. */
  readonly keepHoursLeftMs?: number | null;
}

function sharing(
  m: MachineRecord,
  machines: readonly MachineRecord[],
  lane: LanePool | undefined,
  clock: LeaseClock,
): Sharing | Record<string, never> {
  if (!shareable(m)) return {};
  const cap = {
    keep: lane === undefined ? null : keepOf(lane),
    keepHours: lane === undefined ? null : keepHoursOf(lane),
  };
  const lease = heldBy(m, clock);
  if (lease !== null) {
    return {
      shareable: true,
      leaseHeld: true,
      heartbeatAgeMs: clock.now - lease.leaseSeenAt,
      ...cap,
    };
  }
  if (m.status === "deleting") return { shareable: true, leaseHeld: false, ...cap };
  const group = groupOf(m);
  const kept = machines.filter(
    (o) =>
      shareable(o) && o.status !== "deleting" && inGroup(o, group) && heldBy(o, clock) === null,
  ).length;
  const left =
    cap.keepHours === null || cap.keepHours === 0
      ? null
      : Math.max(0, unleasedSince(m) + cap.keepHours * 3_600_000 - clock.now);
  return { shareable: true, leaseHeld: false, ...cap, kept, keepHoursLeftMs: left };
}

/** `  template eu/vm  leased by /w (host), heartbeat 12 s ago`, or `  unleased, kept 1 of keep 1, ...`. */
function sharingText(m: MachineRecord & Partial<Sharing>): string {
  if (m.shareable !== true) return "";
  const head = `  template ${m.template === "" ? "unknown" : m.template}`;
  if (m.leaseHeld === true) {
    const lease = m.lease as NonNullable<MachineRecord["lease"]>;
    const scope = lease.scope === "" ? "" : ` (${lease.scope})`;
    return `${head}  leased by ${lease.worktreeRoot}${scope}, heartbeat ${ageText(m.heartbeatAgeMs ?? 0)} ago`;
  }
  if (m.status === "deleting" || m.kept === undefined || m.keep === null)
    return `${head}  unleased`;
  const left =
    m.keepHoursLeftMs == null
      ? "no keepHours limit"
      : `${durationText(m.keepHoursLeftMs)} left of keepHours ${m.keepHours}`;
  return `${head}  unleased, kept ${m.kept} of keep ${m.keep}, ${left}`;
}

/** `12 s` under a minute, else as `durationText`. */
function ageText(ms: number): string {
  return ms < 60_000 ? `${Math.max(0, Math.floor(ms / 1000))} s` : durationText(ms);
}
