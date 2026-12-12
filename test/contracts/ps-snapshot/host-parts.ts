import { copyFileSync, existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { worktreeIdFor, worktreeIdOfRealPath } from "../../../src/core/fs/git-layout.js";
import type { PsSource } from "../../../src/core/ps/source.js";
import type { Entry } from "../ps-source/tree.js";
import { dumpRows } from "../store/row-dump.js";

/*
 * Row 032-23: the parts of a `ps-snapshot.jsonl` line that `host.ts` takes
 * from elsewhere: the stores as rows, the source wrappers a case asks for,
 * and the placeholders and order that keep a line off the host directory.
 */

/** What a source whose process table cannot be read throws. */
export const TABLE_MESSAGE = "the process table cannot be read: ps failed, is missing or timed out";

const SQLITE_HEADER = Buffer.from("SQLite format 3\0").toString("hex");

/**
 * The home's cache folder on this platform (`cacheHome`, `location.ts`),
 * written `home/$CACHE` in the line as `../ps-model/checkouts-cases.ts`
 * writes it, so one line replays on Linux and macOS (review wave-3c B1).
 */
export const HOME_CACHE = process.platform === "darwin" ? join("Library", "Caches") : ".cache";

/**
 * `text` with the host, the uid and the worktree ids written as placeholders
 * (`../ps-model/host.ts`), and the home's cache folder as `home/$CACHE`.
 */
export function placeheld(text: string, base: string, roots: readonly string[]): string {
  const uid = process.getuid?.() ?? 1000;
  let out = text
    .replaceAll(join(base, "home", HOME_CACHE), "$FIXTURE/home/$CACHE")
    .replaceAll(base, "$FIXTURE");
  for (const at of ["$FIXTURE/", '"', "{key:"])
    out = out.replaceAll(`${at}tmp/squeal-${uid}`, `${at}tmp/squeal-$UID`);
  for (const root of roots) out = out.replaceAll(idOf(join(base, root)), `$ID(${root})`);
  return out;
}

/** `worktreeIdFor` of `path`; of a path that is gone, the hash of the path itself (the host is a real path). */
function idOf(path: string): string {
  return existsSync(path) ? worktreeIdFor(path) : worktreeIdOfRealPath(path);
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

export type Rows = { table: string; row: unknown }[];

/** The `store.sqlite` files under `base` that are whole databases with no `-wal`, as rows (`../ps-model/host.ts`). */
export function storesOf(base: string, entries: readonly Entry[]): Record<string, Rows> {
  const stores: Record<string, Rows> = {};
  const paths = new Set(entries.map((e) => e.path));
  for (const e of entries) {
    if (e.type !== "file" || !/(^|\/)store\.sqlite$/.test(e.path)) continue;
    if (
      paths.has(`${e.path}-wal`) ||
      !(e.hex ?? Buffer.from(e.text ?? "").toString("hex")).startsWith(SQLITE_HEADER)
    )
      continue;
    const scratch = mkdtempSync(join(tmpdir(), "squeal-ps-dump-"));
    try {
      const copy = join(scratch, "store.sqlite");
      copyFileSync(join(base, e.path), copy);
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

/** `source` as a platform that reads no marks sees it (D10); the rest is read through (`../ps-model/host.ts`). */
export function withoutMarks(source: PsSource): PsSource {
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

/** `source` whose process table cannot be read: `psCommand`'s "no snapshot" and "no answer". */
export function tableFails(source: PsSource): PsSource {
  return {
    platform: source.platform,
    memoryKind: source.memoryKind,
    readsMarks: source.readsMarks,
    clockTicks: () => source.clockTicks(),
    bootTime: () => source.bootTime(),
    processTable: () => {
      throw new Error(TABLE_MESSAGE);
    },
    cmdline: (pid) => source.cmdline(pid),
    markOf: (pid) => source.markOf(pid),
    memory: (pid) => source.memory(pid),
    fds: (pid) => source.fds(pid),
    locks: () => source.locks(),
    fileKey: (path) => source.fileKey(path),
    unixListeners: () => source.unixListeners(),
    pidNamespace: () => source.pidNamespace(),
    host: () => source.host(),
  };
}

const byText = (a: unknown, b: unknown): number => {
  const [x, y] = [JSON.stringify(a), JSON.stringify(b)];
  return x < y ? -1 : x > y ? 1 : 0;
};

type StoreRows = Record<string, { table: string }[]>;

export interface Line {
  readonly input: {
    tree: { path: string }[];
    stores: StoreRows;
    mtimes: Record<string, number>;
    second: {
      tree: { path: string }[];
      removed: string[];
      mtimes: Record<string, number>;
      stores: StoreRows;
    };
  };
}

const byPath = (a: { path: string }, b: { path: string }) => byText(a.path, b.path);

/** `record` with its keys in text order. */
function byKey<T>(record: Record<string, T>): Record<string, T> {
  return Object.fromEntries(Object.entries(record).sort(([a], [b]) => byText(a, b)));
}

/** Each store's rows by text within each table, the stores by path. */
function sortRows(stores: StoreRows): StoreRows {
  const sorted: StoreRows = {};
  for (const [path, rows] of Object.entries(byKey(stores))) {
    const tables = [...new Set(rows.map((r) => r.table))];
    sorted[path] = tables.flatMap((t) => rows.filter((r) => r.table === t).sort(byText));
  }
  return sorted;
}

/**
 * `line` in an order that does not hang on the host directory: a worktree
 * id is a hash of its path, so the trees and each table's rows sort by text
 * once the ids are placeholders (`../ps-model/host.ts`).
 */
export function settled(line: Line): Line {
  line.input.tree = portableTree(line.input.tree).sort(byPath);
  line.input.second.tree = portableTree(line.input.second.tree).sort(byPath);
  line.input.second.removed.sort(byText);
  line.input.stores = sortRows(line.input.stores);
  line.input.second.stores = sortRows(line.input.second.stores);
  line.input.mtimes = byKey(line.input.mtimes);
  line.input.second.mtimes = byKey(line.input.second.mtimes);
  return line;
}

/**
 * The tree with the home's cache folder written `home/$CACHE`, without the
 * folders between `home` and it (macOS's `home/Library`): the same line on
 * every platform (`portableTree`, `../ps-model/checkouts-cases.ts`).
 */
function portableTree<E extends { path: string }>(tree: readonly E[]): E[] {
  const cache = `home/${HOME_CACHE}`;
  return tree
    .filter((e) => !(e.path.startsWith("home/") && cache.startsWith(`${e.path}/`)))
    .map((e) =>
      e.path === cache || e.path.startsWith(`${cache}/`)
        ? { ...e, path: `home/$CACHE${e.path.slice(cache.length)}` }
        : e,
    );
}

/** The databases recorded as rows; their `-shm`, `-wal` and `-journal` stay tree files (`../ps-model/host.ts`). */
export const storeFiles = (stores: Record<string, Rows>): Set<string> =>
  new Set(Object.keys(stores));

/** The tree without `/proc/locks` and the stores recorded as rows. */
export const treeOf = (all: readonly Entry[], stores: ReadonlySet<string>): Entry[] =>
  all.filter((e) => e.path !== "proc/locks" && !stores.has(e.path));

/**
 * Every folder under a checkouts root, absolute, in `localeCompare` order:
 * groups of the ones that compare equal (`../ps-model/checkouts-cases.ts`).
 */
export function collationOf(base: string, tree: readonly Entry[]): string[][] {
  const folders = tree
    .filter((e) => e.type === "dir" && /(^|\/)checkouts(\/|$)/.test(e.path))
    .map((e) => join(base, e.path));
  folders.sort((a, b) => a.localeCompare(b));
  const groups: string[][] = [];
  for (const folder of folders) {
    const last = groups.at(-1);
    if (last !== undefined && (last[0] as string).localeCompare(folder) === 0) last.push(folder);
    else groups.push([folder]);
  }
  return groups;
}

/** A file the output may show the mtime of: a socket or a pool mark. */
export const DATED = /(\.sock|\/pool\.mark\.[^/]+)$/;

/** No directory above `base` may be a repository: `--repo` outside one walks up from it. */
export function assertOutsideRepositories(base: string): void {
  for (let dir = dirname(base); ; dir = dirname(dir)) {
    if (existsSync(join(dir, ".git")))
      throw new Error(`${dir} is a git worktree: the fixture host must lie outside any`);
    if (dirname(dir) === dir) return;
  }
}
