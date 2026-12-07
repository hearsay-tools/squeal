import { existsSync } from "node:fs";
import { join } from "node:path";
import type { DatabaseSync } from "node:sqlite";
import { type ExecMarkInfo, readMarks } from "../capacity/marks.js";
import { harnessAlive } from "../delivery/harness-process.js";
import { compare } from "../fs/compare.js";
import { type CommandHoldEntry, readCommandHolds } from "../scheduler/hold-rows.js";
import { storePaths } from "../store/paths.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../types/common.js";
import { type Store, WORKTREE_META_ROWS } from "../types/store.js";
import type { HarnessProcess } from "../types/store-records.js";
import { below, sumCosts } from "./measure.js";
import type { FoundDaemon, HeldCommandModel, ProcessCost, PsPlaces } from "./model.js";
import { names, poolDirs } from "./reads.js";
import type { PsHeldCommand, PsUnknown } from "./shape.js";
import type { LockEntry, ProcessTable, PsSource } from "./source.js";
import { changed, openReadOnly, statIn } from "./work.js";

/*
 * Spec 030 D6.1 (row 030-05): the `squeal exec` and `squeal hold` commands
 * that run now, for `squeal ps`. Each worktree store in view (the daemons'
 * and the current repository's) records its commands' `commandHold` entries
 * with their wrapper and command processes and their placement (D6.2); each
 * local one also keeps a live `pool.mark.exec.*` mark while it holds or waits
 * for a host permit (D5). An entry whose processes are all gone, or whose
 * bound passed, holds nothing and is left out. Placement is the entry's as
 * recorded at its start; a mark is written only by a local command, so a
 * mark without an entry (a hold with no store) is `local`. A missing mark
 * never makes a command remote. Each store is read once, read-only, as
 * `work.ts` reads it.
 */

const COMMAND_HOLD = WORKTREE_META_ROWS.commandHold.prefix;
/** Exclusive upper bound (`:` + 1 = `;`) for scanning all `commandHold` meta keys. */
const AFTER_COMMAND_HOLD = `${COMMAND_HOLD.slice(0, -1)};`;
const POOL_PERMIT = /^pool\.(\d+)\.lock$/;

export interface HeldReading {
  readonly held: readonly HeldCommandModel[];
  readonly unknown: readonly PsUnknown[];
}

/** The active held commands at `now`, over the first sample's `table`; their permits come with `withPermits`. */
export function readHeldCommands(
  source: PsSource,
  places: PsPlaces,
  table: ProcessTable,
  daemons: readonly FoundDaemon[],
  now: EpochMs,
): HeldReading {
  const unknown: PsUnknown[] = [];
  const roots = new Map<WorktreeId, { root: AbsolutePath; commonDir: AbsolutePath }>();
  const held: HeldCommandModel[] = [];
  const alive = aliveIn(table, source.pidNamespace());
  for (const commonDir of commonDirsOf(places, daemons)) {
    const read = readStore(commonDir);
    if (typeof read === "string") {
      unknown.push({ what: `held commands of ${commonDir}`, why: read });
      continue;
    }
    for (const [id, root] of read.roots) roots.set(id, { root, commonDir });
    for (const { worktreeId, entry } of read.entries) {
      const live = livePids(entry, alive, now);
      if (live === null) continue;
      held.push({
        root: read.roots.get(worktreeId) ?? null,
        worktreeId,
        commonDir,
        command: entry.command,
        placement: entry.placement ?? null,
        remoteMachineId: entry.remoteMachineId ?? null,
        wrapperPid: entry.wrapper?.pid ?? null,
        childPid: entry.child?.pid ?? null,
        until: entry.until,
        permitIndex: null,
        pids: below(table, live),
      });
    }
  }
  for (const exec of execMarks(places, now)) addMark(held, exec, roots, table);
  held.sort((a, b) => byRoot(a.root, b.root) || pidOf(a) - pidOf(b));
  return { held, unknown };
}

type Alive = (p: HarnessProcess | null) => boolean | null;

/** Whether a recorded process lives, as a harness process is judged (C8); `null` when unknown or none. */
function aliveIn(table: ProcessTable, namespace: string | null): Alive {
  return (p) => (p === null ? null : harnessAlive(p, namespace, statIn(table)));
}

/**
 * The entry's processes that live, its wrapper's then its command's; `null`
 * when it holds nothing: every process it recorded is gone, or its bound
 * passed (the daemon ends it at its next heartbeat).
 */
function livePids(entry: CommandHoldEntry, alive: Alive, now: EpochMs): number[] | null {
  if (entry.until <= now) return null;
  const recorded = [entry.wrapper, entry.child].filter((p) => p !== null);
  const states = recorded.map(alive);
  if (states.length > 0 && states.every((a) => a === false)) return null;
  return recorded.filter((_, i) => states[i] === true).map((p) => p.pid);
}

/** A live exec mark: its holder's entry gains its permit, or it stands alone, a hold with no store. */
function addMark(
  held: HeldCommandModel[],
  exec: ExecMarkInfo,
  roots: ReadonlyMap<WorktreeId, { root: AbsolutePath; commonDir: AbsolutePath }>,
  table: ProcessTable,
): void {
  const at = held.findIndex((h) => h.wrapperPid === exec.pid);
  const entry = held[at];
  if (entry !== undefined) {
    held[at] = { ...entry, permitIndex: exec.permitIndex };
    return;
  }
  const worktreeId = exec.worktreeId as WorktreeId;
  const known = roots.get(worktreeId);
  held.push({
    root: known?.root ?? null,
    worktreeId,
    commonDir: known?.commonDir ?? null,
    command: exec.command,
    // D5: only a local command takes a host permit and writes a mark.
    placement: "local",
    remoteMachineId: null,
    wrapperPid: exec.pid,
    childPid: null,
    until: null,
    permitIndex: exec.permitIndex,
    pids: table.has(exec.pid) ? below(table, [exec.pid]) : [],
  });
}

/** Path order; an unknown root comes last. */
function byRoot(a: AbsolutePath | null, b: AbsolutePath | null): number {
  if (a === null || b === null) return Number(a === null) - Number(b === null);
  return compare(a, b);
}

/**
 * `held` with the `pool.<i>.lock` each holds in the window's `/proc/locks`
 * readings (spec 014 D6): a held lock either reading shows. Without a
 * holder in them, the mark's index stands.
 */
export function withPermits(
  held: readonly HeldCommandModel[],
  source: PsSource,
  places: PsPlaces,
  readings: readonly (readonly LockEntry[] | null)[],
): HeldCommandModel[] {
  if (held.length === 0) return [];
  const holders = new Map<string, Set<number>>();
  for (const locks of readings)
    for (const lock of locks ?? []) {
      if (lock.blocked || lock.access !== "write" || lock.pid === null) continue;
      holders.set(lock.file, (holders.get(lock.file) ?? new Set()).add(lock.pid));
    }
  const permitOf = new Map<number, number>();
  for (const dir of poolDirs(places))
    for (const name of names(dir)) {
      const index = POOL_PERMIT.exec(name)?.[1];
      const key = index === undefined ? null : source.fileKey(join(dir, name));
      for (const pid of (key === null ? undefined : holders.get(key)) ?? [])
        permitOf.set(pid, Number(index));
    }
  return held.map((h) => {
    const index = h.pids.map((pid) => permitOf.get(pid)).find((i) => i !== undefined);
    return index === undefined ? h : { ...h, permitIndex: index };
  });
}

/** The pids no leftover flag may name (D6.1): every held command's processes, and each mark's holder. */
export function heldPids(held: readonly HeldCommandModel[]): ReadonlySet<number> {
  return new Set(held.flatMap((h) => h.pids));
}

function pidOf(h: HeldCommandModel): number {
  return h.childPid ?? h.wrapperPid ?? 0;
}

/** The repositories whose stores are in view: the daemons', then the current one. */
function commonDirsOf(places: PsPlaces, daemons: readonly FoundDaemon[]): AbsolutePath[] {
  const dirs = daemons.map((d) => d.commonDir).filter((d) => d !== null);
  if (places.commonDir !== null) dirs.push(places.commonDir);
  return [...new Set(dirs)];
}

interface StoreHolds {
  readonly roots: ReadonlyMap<WorktreeId, AbsolutePath>;
  readonly entries: readonly {
    readonly worktreeId: WorktreeId;
    readonly entry: CommandHoldEntry;
  }[];
}

/** One store's command holds and worktree roots; none without a store, why it is unknown when unreadable. */
function readStore(commonDir: AbsolutePath): StoreHolds | string {
  const path = storePaths(commonDir).database;
  if (!existsSync(path)) return { roots: new Map(), entries: [] };
  const store = openReadOnly(path);
  if (typeof store === "string") return store;
  const { db, file } = store;
  let read: StoreHolds;
  try {
    db.exec("BEGIN");
    read = { roots: rootsOf(db), entries: entriesOf(db) };
    db.exec("COMMIT");
  } catch (error) {
    return `its store ${path} cannot be read: ${error instanceof Error ? error.message : String(error)}`;
  } finally {
    db.close();
  }
  if (file !== null && changed(path, file))
    return `its store ${path} changed while it was read without its WAL`;
  return read;
}

function rootsOf(db: DatabaseSync): Map<WorktreeId, AbsolutePath> {
  const roots = new Map<WorktreeId, AbsolutePath>();
  for (const row of db.prepare("SELECT id, root FROM worktrees").all())
    if (typeof row.id === "string" && typeof row.root === "string")
      roots.set(row.id as WorktreeId, row.root);
  return roots;
}

function entriesOf(db: DatabaseSync): StoreHolds["entries"] {
  const rows = db
    .prepare("SELECT key, value FROM meta WHERE key > ? AND key < ? ORDER BY key")
    .all(COMMAND_HOLD, AFTER_COMMAND_HOLD);
  return rows.flatMap((row) => {
    const { key, value } = row;
    if (typeof key !== "string" || typeof value !== "string") return [];
    const worktreeId = key.slice(COMMAND_HOLD.length) as WorktreeId;
    return readCommandHolds(metaOnly(key, value), worktreeId).map((entry) => ({
      worktreeId,
      entry,
    }));
  });
}

/**
 * The one meta row `readCommandHolds` reads, as a store: it reads nothing
 * but `meta.get`, so the row's own parser judges what `ps` read.
 */
function metaOnly(key: string, value: string): Store {
  const meta = { get: (k: string) => (k === key ? value : null) };
  // A read-only stand-in: `readCommandHolds` calls `meta.get` alone.
  return { meta } as unknown as Store;
}

/** The live external commands' marks of the pool's directories (D5), one per holder. */
function execMarks(places: PsPlaces, now: EpochMs): ExecMarkInfo[] {
  const byPid = new Map<number, ExecMarkInfo>();
  for (const dir of poolDirs(places))
    for (const mark of readMarks(dir, "", now))
      if (mark.exec !== undefined && !byPid.has(mark.exec.pid)) byPid.set(mark.exec.pid, mark.exec);
  return [...byPid.values()];
}

/** What a held command's shape reads of the window: each process's cost. */
type CostOf = (pid: number) => ProcessCost | undefined;

/**
 * The local processes a held command's costs sum (D6.1): none for a remote
 * one, whose compute is the remote machine's.
 */
export function measuredPids(held: readonly HeldCommandModel[]): number[] {
  return [...new Set(held.filter((h) => h.placement !== "remote").flatMap((h) => h.pids))];
}

/** The shape of `held` at `now`: its costs over the window, `null` for a remote one. */
export function heldShape(held: HeldCommandModel, costOf: CostOf, now: EpochMs): PsHeldCommand {
  const costs = held.placement === "remote" ? [] : held.pids.flatMap((pid) => costOf(pid) ?? []);
  // No cost read is unknown, never 0 (spec 014 D8).
  const sum = costs.length === 0 ? null : sumCosts(costs);
  return {
    root: held.root,
    worktreeId: held.worktreeId,
    command: held.command,
    placement: held.placement,
    remoteMachineId: held.remoteMachineId,
    pid: held.childPid ?? held.wrapperPid,
    wrapperPid: held.wrapperPid,
    cpuPct: sum?.cpuPct ?? null,
    privateBytes: sum?.privateBytes ?? null,
    swapBytes: sum?.swapBytes ?? null,
    permitIndex: held.permitIndex,
    until: held.until,
    remainingMs: held.until === null ? null : Math.max(0, held.until - now),
  };
}
