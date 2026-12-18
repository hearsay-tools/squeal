import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import { discover, lockedAgain, phaseOn } from "../../../src/core/ps/discover.js";
import {
  heldPids,
  heldShape,
  measuredPids,
  readHeldCommands,
  withPermits,
} from "../../../src/core/ps/held-commands.js";
import { readPool } from "../../../src/core/ps/host.js";
import { readLocks, renderLocks } from "../../../src/core/ps/locks.js";
import type {
  DaemonWork,
  ProcessCost,
  ProcessOwner,
  PsPlaces,
} from "../../../src/core/ps/model.js";
import { createProcSource } from "../../../src/core/ps/proc.js";
import { attribute } from "../../../src/core/ps/processes.js";
import type { PsSource } from "../../../src/core/ps/source.js";
import { readWork } from "../../../src/core/ps/work.js";
import { makeHost, withoutLocks } from "../../ps/fixture-stores.js";
import { type Entry, removeTree } from "../ps-source/tree.js";
import { dumpRows } from "../store/row-dump.js";
import { readTree } from "./tree.js";

/*
 * Row 032-20: one host case. `build` writes a fixture host under a temp
 * directory (the `/proc` tree of `test/ps/fixture.ts`, repositories, stores
 * written through `openStore`, sockets, pool permits, configs) and names
 * its `/proc/locks` lines, `ss -xle` text and repositories. Lines name a
 * file's lock key `{key:<path under the host>}` and a socket's inode
 * `{ino:<path>}`; this file resolves them, writes `/proc/locks`, runs every
 * stage over the host and records the case. In the recorded case the host
 * directory is `$FIXTURE`, this user's uid in a path `$UID` (`"self"` as the
 * uid; `"other"`, that uid plus one, for a case that reads the host as
 * another user, review wave-3b N2), and the worktree id of a repository root `$ID(<root under the
 * host>)`, so the file does not depend on the run.
 */

export interface HostBuilt {
  /** `/proc/locks` lines of the window's first reading; `null`: no file. */
  readonly locks: readonly string[] | null;
  /** The second reading's; absent: the same as the first. */
  readonly locksAgain?: readonly string[] | null;
  readonly ss?: string | null;
  /** The roots under the host whose worktree id may appear. */
  readonly roots: readonly string[];
  /** Create this file last on replay, even when its name sorts first. */
  readonly replayLast?: string;
  /** Files whose mtime a stage reads, under the host, with that mtime (epoch ms). */
  readonly mtimes?: Readonly<Record<string, number>>;
  /** D10: a source without fds, locks or `ss`. */
  readonly withoutLocks?: boolean;
  /** D10: a source that reads no marks, as macOS's. */
  readonly withoutMarks?: boolean;
  readonly now: number;
  readonly places?: Partial<PsPlaces>;
}

export interface HostCase {
  readonly name: string;
  readonly build: (base: string, places: PsPlaces) => HostBuilt;
}

/** A held command's process costs (`heldShape`): an even pid has one, an odd pid none. */
export function costOf(pid: number): ProcessCost | undefined {
  if (pid % 2 !== 0) return undefined;
  return {
    cpuPct: pid % 4 === 0 ? null : pid / 100,
    cpuMs: pid,
    privateBytes: pid * 1_000,
    swapBytes: pid % 8 === 0 ? null : pid,
    reapedBy: null,
    reaperUnknown: pid % 3 === 0,
    left: false,
    childCpuUnread: false,
  };
}

/** Where `squeal ps --locks` ran, as `renderLocks` names it. */
export const LOCKS_CWD = "/work/elsewhere";

/** The host's CPUs, never the machine's. */
export const CPUS = 8;

const SQLITE_HEADER = Buffer.from("SQLite format 3\0").toString("hex");

function resolve(text: string, base: string, source: PsSource): string {
  return text
    .replaceAll(/\{key:([^}]+)\}/g, (_, rel: string) => {
      const key = source.fileKey(join(base, rel));
      if (key === null) throw new Error(`no key for ${rel}`);
      return key;
    })
    .replaceAll(/\{ino:([^}]+)\}/g, (_, rel: string) => String(statSync(join(base, rel)).ino));
}

function writeLocksFile(base: string, lines: readonly string[] | null, source: PsSource): void {
  const path = join(base, "proc", "locks");
  if (lines === null) rmSync(path, { force: true });
  else writeFileSync(path, lines.map((l) => `${resolve(l, base, source)}\n`).join(""));
}

/** `JSON.stringify` with maps as entry lists, non-JSON numbers tagged and this run's uid `"self"`. */
export function stringify(value: unknown): string {
  const uid = process.getuid?.() ?? null;
  return JSON.stringify(value, (key, v: unknown) => {
    // This run's uid, in a process row or a place, does not hang on the machine.
    if (key === "uid" && v === uid) return "self";
    if (v instanceof Map) return { $map: [...v.entries()] };
    if (v instanceof Set) return { $set: [...v.values()] };
    if (typeof v === "number" && (!Number.isFinite(v) || Object.is(v, -0)))
      return { $number: Object.is(v, -0) ? "-0" : String(v) };
    return v;
  });
}

/** `places.uid` as the golden writes it: `"self"`, or `"other"` for this run's uid plus one. */
function placeUid(uid: number): "self" | "other" {
  const self = process.getuid?.() ?? 1000;
  if (uid === self) return "self";
  if (uid === self + 1) return "other";
  throw new Error(`places.uid ${uid}: neither this run's uid nor the next`);
}

/** `text` with the host, the uid and the worktree ids written as placeholders. */
function placeheld(text: string, base: string, roots: readonly string[]): string {
  const uid = process.getuid?.() ?? 1000;
  // Only the host temp dir's user directory, as a path, a tree path or a lock key's: fixture
  // texts name a `/tmp/squeal-1000` of their own.
  let out = text.replaceAll(base, "$FIXTURE");
  for (const at of ["$FIXTURE/", '"', "{key:"])
    out = out.replaceAll(`${at}tmp/squeal-${uid}`, `${at}tmp/squeal-$UID`);
  for (const root of roots) out = out.replaceAll(worktreeIdFor(join(base, root)), `$ID(${root})`);
  return out;
}

function hasTables(path: string): boolean {
  const db = new DatabaseSync(path, { readOnly: true });
  try {
    const names = db
      .prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('meta', 'worktrees')",
      )
      .all();
    return names.length === 2;
  } finally {
    db.close();
  }
}

/** The `store.sqlite` files under `base` that are whole databases with no `-wal`, as rows. */
function storesOf(base: string, entries: readonly Entry[]): Record<string, unknown[]> {
  const stores: Record<string, unknown[]> = {};
  const paths = new Set(entries.map((e) => e.path));
  for (const e of entries) {
    if (e.type !== "file" || !/(^|\/)store\.sqlite$/.test(e.path)) continue;
    if (
      paths.has(`${e.path}-wal`) ||
      !(e.hex ?? Buffer.from(e.text ?? "").toString("hex")).startsWith(SQLITE_HEADER)
    )
      continue;
    // A copy: opening the store would leave its `-shm` and `-wal` beside it for the stages.
    const scratch = mkdtempSync(join(tmpdir(), "squeal-ps-dump-"));
    try {
      const copy = join(scratch, "store.sqlite");
      copyFileSync(join(base, e.path), copy);
      // Rust rebuilds a store from `schema.sql`: one without its tables stays a file of bytes.
      if (!hasTables(copy)) continue;
      stores[e.path] = dumpRows("store.sqlite", copy, new Set()).map((line) => {
        const { table, row } = JSON.parse(line) as { table: string; row: unknown };
        return { table, row };
      });
    } finally {
      rmSync(scratch, { recursive: true, force: true });
    }
  }
  return stores;
}

interface HostLine {
  readonly input: { tree: { path: string }[]; stores: Record<string, { table: string }[]> };
}

const byText = (a: unknown, b: unknown): number => {
  const [x, y] = [JSON.stringify(a), JSON.stringify(b)];
  return x < y ? -1 : x > y ? 1 : 0;
};

/**
 * `line` in an order that does not hang on the host directory: a worktree
 * id is a hash of its path, so the tree and each table's rows sort by text
 * once the ids are placeholders (a parent's path still sorts first).
 */
function settled(line: HostLine, replayLast?: string): HostLine {
  line.input.tree.sort(
    (a, b) =>
      Number(a.path === replayLast) - Number(b.path === replayLast) || byText(a.path, b.path),
  );
  for (const [path, rows] of Object.entries(line.input.stores)) {
    const tables = [...new Set(rows.map((r) => r.table))];
    line.input.stores[path] = tables.flatMap((t) => rows.filter((r) => r.table === t).sort(byText));
  }
  return line;
}

/** The golden line of `c`. */
/** `source` as a platform that reads no marks sees it (D10); the rest is read through. */
function withoutMarks(source: PsSource): PsSource {
  return {
    platform: source.platform,
    memoryKind: source.memoryKind,
    readsMarks: false,
    clockTicks: () => source.clockTicks(),
    bootTime: () => source.bootTime(),
    processTable: (pids, since) => source.processTable(pids, since),
    cmdline: (pid) => source.cmdline(pid),
    markOf: () => null,
    memory: (pid) => source.memory(pid),
    fds: (pid) => source.fds(pid),
    locks: () => source.locks(),
    fileKey: (path) => source.fileKey(path),
    unixListeners: () => source.unixListeners(),
    pidNamespace: () => source.pidNamespace(),
    host: () => source.host(),
  };
}

export function hostLine(c: HostCase): object {
  const host = makeHost();
  const base = host.base;
  try {
    const places: PsPlaces = { ...host.places };
    const built = c.build(base, places);
    const all = { ...places, ...built.places };
    for (const [rel, ms] of Object.entries(built.mtimes ?? {}))
      utimesSync(join(base, rel), new Date(ms), new Date(ms));
    const ss = built.ss ?? null;
    const proc = createProcSource({
      root: base,
      availableParallelism: () => CPUS,
      run: (command) => (command === "ss" && ss !== null ? resolve(ss, base, proc) : null),
    });
    const locked = built.withoutLocks === true ? withoutLocks(proc) : proc;
    const source = built.withoutMarks === true ? withoutMarks(locked) : locked;
    writeLocksFile(base, built.locks, proc);
    const allEntries = readTree(base);
    const stores = storesOf(base, allEntries);
    const entries = allEntries.filter((e) => e.path !== "proc/locks" && !(e.path in stores));

    const table = source.processTable();
    const locks = source.locks();
    const discovery = discover(source, table, all, locks);
    const work = readWork(source, table, discovery.daemons);
    const phase = phaseOn(source);
    const phases = discovery.daemons.map((d) => [
      d.row.pid,
      phase(d, work.work.get(d.row.pid) ?? null, built.now),
    ]);
    const owners: ProcessOwner[] = discovery.daemons.map((d) => {
      const own: DaemonWork | undefined = work.work.get(d.row.pid);
      return { pid: d.row.pid, token: own?.token ?? null, tiers: own?.tiers ?? [] };
    });
    const attribution = attribute(source, table, owners);
    const heldRead = readHeldCommands(source, all, table, discovery.daemons, built.now);
    const readLocksAll = readLocks(source, all, false);
    const storeLocks = {
      all: readLocksAll,
      repo: readLocks(source, all, true),
      text: renderLocks(readLocksAll, LOCKS_CWD),
    };
    if (built.locksAgain !== undefined) writeLocksFile(base, built.locksAgain, proc);
    const second = source.locks();
    const again = lockedAgain(source, discovery, [locks, second]);
    const permits = withPermits(heldRead.held, source, all, [locks, second]);
    const held = {
      reading: heldRead,
      withPermits: permits,
      heldPids: heldPids(permits),
      measuredPids: measuredPids(permits),
      shapes: permits.map((h) => heldShape(h, costOf, built.now)),
    };
    const daemonPids = new Set(again.daemons.map((d) => d.row.pid));
    const pool = readPool(source, all, daemonPids, [locks, second], source.host().cpus);
    const input = {
      now: built.now,
      places: { ...all, uid: placeUid(all.uid) },
      tree: entries,
      stores,
      locks: built.locks,
      ...(built.locksAgain === undefined ? {} : { locksAgain: built.locksAgain }),
      ss,
      mtimes: built.mtimes ?? {},
      withoutLocks: built.withoutLocks === true,
      withoutMarks: built.withoutMarks === true,
      roots: built.roots,
    };
    const output = {
      discovery,
      work,
      phases,
      attribution,
      lockedAgain: again,
      pool,
      storeLocks,
      held,
    };
    const line = stringify({ kind: "host", name: c.name, input, output });
    return settled(JSON.parse(placeheld(line, base, built.roots)) as HostLine, built.replayLast);
  } finally {
    removeTree(base);
  }
}

/** A file at `path` under `base`, its directories made. */
export function put(base: string, path: string, text = ""): string {
  const full = join(base, path);
  mkdirSync(dirname(full), { recursive: true });
  writeFileSync(full, text);
  return full;
}
