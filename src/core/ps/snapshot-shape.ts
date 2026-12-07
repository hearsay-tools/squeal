import { basename } from "node:path";
import { socketWorktreeId } from "../daemon/paths.js";
import { compare } from "../fs/compare.js";
import { readMachinesAt } from "../runner-host/remote/machines-store.js";
import { type MachineRecord, SLOT_PROVIDER } from "../runner-host/remote/provider.js";
import { lockFileWorktreeId, storePaths } from "../store/paths.js";
import type { AbsolutePath, EpochMs } from "../types/common.js";
import { phaseOn } from "./discover.js";
import { heldShape, measuredPids } from "./held-commands.js";
import { cpuShare, memoryShare } from "./host.js";
import { sumCosts } from "./measure.js";
import type {
  DaemonWork,
  FlagFindings,
  FoundDaemon,
  ProcessCost,
  PsModel,
  TestProcessModel,
} from "./model.js";
import { names } from "./reads.js";
import {
  PS_SHAPE_VERSION,
  type PsDaemon,
  type PsHost,
  type PsRepository,
  type PsRunnerHost,
  type PsSnapshot,
  type PsTestProcess,
  type PsUnknown,
  type PsWork,
} from "./shape.js";
import { unknownOf } from "./snapshot-unknown.js";
import { ticksToMs } from "./source.js";

/*
 * Spec 014 D1, D8 (task 014-11): the shape of one snapshot, from what its
 * window read and the flags found. The display is the first reading's: its
 * work, its test processes and its phase at the snapshot's clock; the CPU
 * is over the window and the memory is read after it. The current
 * repository comes first, the others by path; a repository's daemons by
 * worktree, then pid. The order holds from one snapshot to the next, so
 * `watch squeal ps` keeps each line in its place. `--repo` keeps the
 * current one's daemons, processes, flags and socket files.
 */

/** What the window read, beside the model the flags take. */
export interface WindowRead {
  readonly model: PsModel;
  readonly host: PsHost;
  readonly costs: ReadonlyMap<number, ProcessCost>;
  readonly bootTime: EpochMs | null;
  readonly unknown: readonly PsUnknown[];
}

/** `--full` and `--repo` (D1). */
export interface ShapeOptions {
  readonly full: boolean;
  readonly repo: boolean;
}

export function shapeOf(r: WindowRead, findings: FlagFindings, o: ShapeOptions): PsSnapshot {
  const { model, costs } = r;
  const { first, second } = model;
  const ticks = model.source.clockTicks();
  const startOf = (startTicks: number): EpochMs | null =>
    r.bootTime === null ? null : r.bootTime + ticksToMs(startTicks, ticks);
  const phase = phaseOn(model.source);
  const table = first.sample.table;
  // Spec 026 D12.2: read once, and only when a remote host is there to name.
  let tracked: readonly MachineRecord[] | null = null;
  const machines = () => {
    const path = model.places.remoteMachines;
    tracked ??= path === undefined ? [] : readMachinesAt(path).machines;
    return tracked;
  };

  const processOf = (p: TestProcessModel): PsTestProcess => {
    const row = table.get(p.pid);
    const sum = sumCosts(p.descendants.flatMap((pid) => costs.get(pid) ?? []));
    return {
      pid: p.pid,
      lane: p.lane,
      runner: p.runner,
      runId: p.runId,
      files: p.files,
      escaped: p.escaped,
      ...costOf(costs.get(p.pid)),
      // `attribute` takes its processes from this table.
      nice: row?.nice ?? 0,
      startedAt: row === undefined ? null : startOf(row.startTicks),
      descendants: {
        count: p.descendants.length,
        ...sum,
        list: !o.full
          ? null
          : p.descendants.map((pid) => ({
              pid,
              comm: table.get(pid)?.comm ?? "",
              ...costOf(costs.get(pid)),
            })),
      },
      flags: findings.processes.get(p.pid) ?? [],
    };
  };

  const daemonOf = (d: FoundDaemon): PsDaemon => {
    const pid = d.row.pid;
    // A lock the first `/proc/locks` reading missed has its store read at the second (`lessons.md` P9).
    const work = first.work.get(pid) ?? second.work.get(pid) ?? null;
    const own = phase(d, work, model.now);
    const state = findings.states.get(pid) ?? own;
    return {
      pid,
      phase: own,
      state,
      worktreeId: d.worktreeId,
      root: d.root,
      // A checkout's `dist` names no version; its store row's own record does (D2).
      version: d.version ?? work?.record?.squealVersion ?? null,
      harness: d.harness,
      startedAt: startOf(d.row.startTicks),
      ...costOf(costs.get(pid)),
      permits: model.pool.pool.held === null ? null : (model.pool.permits.get(pid) ?? 0),
      work: workOf(work, findings.drainLeftMs.get(pid) ?? null),
      consumers: (work?.consumers ?? []).map((c) => ({
        harnessPid: c.harness?.pid ?? null,
        alive: c.alive,
        version: c.version,
      })),
      processes: first.attribution.processes.filter((p) => p.daemonPid === pid).map(processOf),
      flags: findings.daemons.get(pid) ?? [],
      ...hostsOf(pid, d.worktreeId),
    };
  };

  /** Spec 021 D17: the daemon's runner hosts, only when it has one. */
  const hostsOf = (pid: number, worktreeId: string | null): { hosts?: PsRunnerHost[] } => {
    const hosts = (first.attribution.hosts ?? []).filter((h) => h.daemonPid === pid);
    if (hosts.length === 0) return {};
    return {
      hosts: hosts.map((h) => {
        const row = table.get(h.pid);
        return {
          pid: h.pid,
          runner: h.runner,
          target: h.target,
          ...machineOf(machines(), h.target, worktreeId),
          startedAt: row === undefined ? null : startOf(row.startTicks),
          ...costOf(costs.get(h.pid)),
        };
      }),
    };
  };

  // The daemons, their test processes and those processes' descendants: what a total sums.
  const below = new Map(first.attribution.processes.map((p) => [p.pid, p.descendants]));
  const pidsOf = (daemons: readonly PsDaemon[]): number[] => [
    ...daemons.map((d) => d.pid),
    ...daemons.flatMap((d) => d.processes).flatMap((p) => [p.pid, ...(below.get(p.pid) ?? [])]),
    ...daemons.flatMap((d) => d.hosts ?? []).map((h) => h.pid),
  ];
  const totalOf = (daemons: readonly PsDaemon[]) =>
    sumCosts(pidsOf(daemons).flatMap((pid) => costs.get(pid) ?? []));

  const current = model.places.commonDir;
  const blocks = new Map<AbsolutePath | null, PsDaemon[]>();
  for (const d of model.discovery.daemons) {
    const group = blocks.get(d.commonDir) ?? [];
    blocks.set(d.commonDir, [...group, daemonOf(d)]);
  }
  const repositories = [...blocks]
    .map(([commonDir, daemons]): PsRepository => {
      const { cpuPct, privateBytes, swapBytes, skipped } = totalOf(daemons);
      return {
        commonDir,
        current: commonDir !== null && commonDir === current,
        cpuPct,
        privateBytes,
        swapBytes,
        skipped,
        daemons: daemons.sort((a, b) => byPath(a.root, b.root) || a.pid - b.pid),
      };
    })
    .filter((repository) => !o.repo || repository.current)
    .sort((a, b) => Number(b.current) - Number(a.current) || byPath(a.commonDir, b.commonDir));

  const daemons = repositories.flatMap((repository) => repository.daemons);
  const processes = daemons.flatMap((d) => d.processes);
  const ids = !o.repo ? null : current === null ? new Set<string>() : worktreeIdsOf(current);
  // Spec 030 D6.1: `--repo` keeps the current repository's held commands.
  const held = (model.heldCommands ?? []).filter(
    (h) =>
      ids === null ||
      (current !== null && h.commonDir === current) ||
      (h.worktreeId !== null && ids.has(h.worktreeId)),
  );
  // The local held commands' processes count in Squeal's totals, each pid once.
  const pids = [...new Set([...pidsOf(daemons), ...measuredPids(held)])];
  const total = sumCosts(pids.flatMap((pid) => costs.get(pid) ?? []));
  const files =
    ids === null ? findings.files : findings.files.filter((f) => ids.has(socketIdOf(f.path)));
  const orphans = o.repo ? [] : findings.orphans;
  const kept = new Set(daemons.flatMap((d) => [d.pid, ...d.processes.map((p) => p.pid)]));
  const shape: Omit<PsSnapshot, "unknown"> = {
    v: PS_SHAPE_VERSION,
    at: model.now,
    sampleMs: Math.round(second.sample.atMs - first.sample.atMs),
    platform: model.source.platform,
    memory: model.source.memoryKind,
    host: r.host,
    squeal: {
      daemons: daemons.length,
      testProcesses: processes.length,
      cpuPct: total.cpuPct,
      cpuShare: cpuShare(total.cpuPct, first.sample, second.sample, ticks),
      privateBytes: total.privateBytes,
      memoryShare: memoryShare(total.privateBytes, r.host),
      swapBytes: total.swapBytes,
      skipped: total.skipped,
      pool: model.pool.pool,
    },
    repositories,
    heldCommands: held.map((h) => heldShape(h, (pid) => costs.get(pid), model.now)),
    orphans,
    files,
    unflaggedFiles: o.full ? findings.unflagged : null,
    flags:
      daemons.reduce((n, d) => n + d.flags.length, 0) +
      processes.reduce((n, p) => n + p.flags.length, 0) +
      orphans.reduce((n, p) => n + p.flags.length, 0) +
      files.length,
  };
  const named = [...r.unknown, ...findings.unknown].filter((u) => !o.repo || ofKept(u.what, kept));
  const covered = new Map(pids.map((pid) => [pid, costs.get(pid) ?? null]));
  return { ...shape, unknown: unknownOf({ shape, named, costs: covered }) };
}

/** The values of a cost the shape keeps. */
type Cost = Pick<ProcessCost, "cpuPct" | "cpuMs" | "privateBytes" | "swapBytes">;

function costOf(cost: ProcessCost | undefined): Cost | Record<keyof Cost, null> {
  if (cost === undefined) return { cpuPct: null, cpuMs: null, privateBytes: null, swapBytes: null };
  const { cpuPct, cpuMs, privateBytes, swapBytes } = cost;
  return { cpuPct, cpuMs, privateBytes, swapBytes };
}

/** `drainLeftMs`: the drain the flags found (D7), never read from the state word. */
function workOf(work: DaemonWork | null, drainLeftMs: number | null): PsWork {
  return {
    pending: work?.pending ?? null,
    running: work?.running ?? null,
    tiers: work?.tiers ?? [],
    checkpoints: work?.checkpoints ?? [],
    departedAt: work?.departedAt ?? null,
    drainLeftMs,
    lastUsedAt: work?.lastUse?.usedAt ?? null,
  };
}

/** Path order; an unknown path comes last. */
function byPath(a: AbsolutePath | null, b: AbsolutePath | null): number {
  if (a === null || b === null) return Number(a === null) - Number(b === null);
  return compare(a, b);
}

/** The worktree ids of the repository at `commonDir`: one lock file each (011 C1); none when no daemon of it ever ran. */
function worktreeIdsOf(commonDir: AbsolutePath): ReadonlySet<string> {
  const locks = names(storePaths(commonDir).locksDir);
  return new Set(locks.flatMap((n) => lockFileWorktreeId(n) ?? []));
}

function socketIdOf(path: AbsolutePath): string {
  return socketWorktreeId(basename(path)) ?? "";
}

/** An unknown that names a daemon or process `--repo` dropped is not the current repository's. */
function ofKept(what: string, kept: ReadonlySet<number>): boolean {
  const pid = /^(?:daemon|process) (\d+)\b/.exec(what)?.[1];
  return pid === undefined || kept.has(Number(pid));
}

/**
 * Spec 026 D12.2 (row 026-20): the tracked machine a remote host's `ssh`
 * reaches: the record of that destination, of the daemon's worktree when
 * one has it. None for a local host or a destination no record names.
 * A slot record (spec 026 D19.2) is never one.
 */
export function machineOf(
  records: readonly MachineRecord[],
  target: string | null,
  worktreeId: string | null,
): Pick<PsRunnerHost, "machine"> {
  if (target === null) return {};
  // Row 026-53 (D23.3): a slot record (provider `SLOT_PROVIDER`, `slot-lease.ts`, not
  // imported: it reaches the daemon's store) is a lease, never the machine a host runs on.
  const reached = records.filter((m) => m.provider !== SLOT_PROVIDER && m.destination === target);
  const record = reached.find((m) => m.worktreeId === worktreeId) ?? reached[0];
  if (record === undefined) return {};
  return { machine: { provider: record.provider, id: record.id, state: record.status } };
}
