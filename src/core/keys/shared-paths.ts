import { hash } from "node:crypto";
import { compare } from "../fs/compare.js";
import { isRecord } from "../fs/json.js";
import { type ChangeMarker, changeMarker, connectionOf } from "../store/store.js";
import type { ProjectName, RelativePath } from "../types/common.js";
import type { Store } from "../types/store.js";

/*
 * The views of the `meta` keys every worktree of a repository shares, merges
 * and never prunes (row 016-29): observed sets, module evidence, glob
 * listings and start-up paths. Moved out of `observed.ts` by row 025-55.
 */

/** The view of `project` in `views`, made by `make` at the first ask. */
export function viewOf<V>(views: Map<ProjectName, V>, project: ProjectName, make: () => V): V {
  const view = views.get(project) ?? make();
  views.set(project, view);
  return view;
}

/** The one entry of a key stored as an array of paths (`SharedPaths`, the list shape). */
const LIST = "";

/**
 * The digest a view keeps of a stored `meta` value instead of its text (row
 * 025-55, spec 025 D18): SHA-1, the hash every key already trusts for file
 * contents. `null` for a missing value. On `cezar` the text was 26 MiB.
 */
export function metaDigest(raw: string | null): string | null {
  // One-shot `hash` takes half the time of `createHash().update()` on a 14 MiB string (probe).
  return raw === null ? null : hash("sha1", raw);
}

/**
 * Row 025-55 (spec 025 D18): each distinct path of a store's shared views,
 * once, by a small number. A daemon's views held about 1.3 million members
 * over 4,000 to 8,000 paths, each parsed member a string of its own
 * (research `idle-daemon-ram.md` 3). Never pruned, as the stored sets are
 * not: it holds the union of the paths its views read or saw.
 */
export class PathTable {
  readonly #ids = new Map<RelativePath, number>();
  readonly #paths: RelativePath[] = [];

  /** The number of `path`, added when new. */
  id(path: RelativePath): number {
    let id = this.#ids.get(path);
    if (id === undefined) {
      id = this.#paths.length;
      this.#paths.push(path);
      this.#ids.set(path, id);
    }
    return id;
  }

  /** The number of `path`; `undefined` while no view holds it. */
  known(path: RelativePath): number | undefined {
    return this.#ids.get(path);
  }

  path(id: number): RelativePath {
    return this.#paths[id] as RelativePath;
  }
}

/** One table per store object, so a daemon's views share it and a closed store's goes with it. */
const tables = new WeakMap<Store, PathTable>();

/** The path table every `SharedPaths` view of `store` holds its paths in. */
export function pathTableOf(store: Store): PathTable {
  let table = tables.get(store);
  if (table === undefined) {
    table = new PathTable();
    tables.set(store, table);
  }
  return table;
}

/** Equal markers: no connection committed and this one wrote nothing between them. */
export function sameMarker(a: ChangeMarker | null, b: ChangeMarker | null): boolean {
  return a !== null && b !== null && a.others === b.others && a.own === b.own;
}

/**
 * The store's change marker, `null` inside an open transaction (a rollback
 * does not move `total_changes()` back) and for a store without one: `null`
 * is never the same as any marker.
 */
function markerOutsideTransaction(store: Store): ChangeMarker | null {
  const marker = changeMarker(store);
  if (marker === null) return null;
  try {
    return connectionOf(store).db.isTransaction ? null : marker;
  } catch {
    // A wrapped store `connectionOf` does not know (a test's `Proxy`): no marker, the digest decides.
    return null;
  }
}

/** An entry's paths: their numbers in `PathTable`, ascending, each once. */
type PathIds = readonly number[];

const NO_IDS: PathIds = [];

/**
 * This worktree's view of the paths kept in one `meta` key that every
 * worktree of the repository shares, merges and never prunes (row 016-29): a
 * map of test path to paths, or, in the list shape, one array. Read from the
 * store at the first ask and at each `refresh`, parsed only when the value
 * changed; after that first ask only `refresh` reads it, so every entry that
 * grew from the store is reported once (row 016-31). `see` adds paths to the
 * view only. `write`, once per transaction,
 * reads the key inside it and merges what the view saw and the store lacks,
 * so two worktrees' daemons never drop each other's paths. A path stays
 * unwritten until a later `write` finds it stored, so the next record makes
 * a write a rolled-back transaction lost. Until then the view is ahead of
 * the store, and no committed result is keyed with the path.
 *
 * Row 025-55 (spec 025 D18): the view keeps the digest of the value it last
 * merged, not the text, reads it only when the store's change marker moved, and each entry's paths as numbers into the store's
 * `PathTable`: an array of 8-byte numbers where a `Set` of strings was.
 */
export class SharedPaths {
  readonly #sets = new Map<string, PathIds>();
  /** The digest of the stored value last merged into the view; `undefined` until the first read. */
  #read: string | null | undefined = undefined;
  /** The change marker before the last read that succeeded outside a transaction, or `null`. */
  #marker: ChangeMarker | null = null;
  /** Per entry: the paths `see` added that no `write` has found stored yet. */
  readonly #unwritten = new Map<string, Set<RelativePath>>();
  readonly #table: PathTable;

  constructor(
    private readonly store: Store,
    readonly key: string,
    private readonly shape: "map" | "list" = "map",
  ) {
    this.#table = pathTableOf(store);
  }

  /** The paths of `entry`, sorted; the list shape's entry is `""`. */
  of(entry: string = LIST): readonly RelativePath[] {
    if (this.#read === undefined) this.refresh();
    const table = this.#table;
    return (this.#sets.get(entry) ?? NO_IDS).map((id) => table.path(id)).sort(compare);
  }

  /**
   * Merges what the store holds into the view, when it changed. Returns the entries that grew.
   * Row 025-55: with the store's change marker as it was before the last read, the value is not
   * read at all; the marker is taken before the read, so a commit between the two reads again.
   * It is kept only once the read and merge succeeded, so a failed read reads again (review
   * 0.1.788 S1), and never inside a transaction, whose rollback leaves `total_changes()` moved
   * past a value that is gone.
   */
  refresh(): string[] {
    const { key } = this;
    const marker = markerOutsideTransaction(this.store);
    if (this.#read !== undefined && sameMarker(marker, this.#marker)) return [];
    let raw = this.store.meta.get(key);
    const digest = metaDigest(raw);
    const grown: string[] = [];
    if (digest !== this.#read) {
      const entries = parseEntries(raw, this.shape);
      raw = null;
      for (const [entry, paths] of Object.entries(entries)) {
        if (this.#merge(entry, paths).length > 0) grown.push(entry);
      }
      this.#read = digest;
    }
    this.#marker = marker;
    return grown;
  }

  /** Adds `paths` to `entry` in the view, not in the store. Returns the new ones. */
  see(entry: string, paths: readonly RelativePath[]): RelativePath[] {
    if (this.#read === undefined) this.refresh();
    const added = this.#merge(entry, paths);
    if (added.length > 0) merge(this.#unwritten, entry, added);
    return added;
  }

  /** Merges into the store the paths `see` added that it lacks, in one transaction. */
  write(): void {
    if (this.#unwritten.size === 0) return;
    const { key } = this;
    this.store.transaction(() => {
      const stored = parseEntries(this.store.meta.get(key), this.shape);
      let missing = false;
      for (const [entry, paths] of this.#unwritten) {
        const held = new Set(stored[entry] ?? []);
        const lacked = [...paths].filter((p) => !held.has(p));
        if (lacked.length === 0) this.#unwritten.delete(entry);
        else {
          stored[entry] = [...held, ...lacked].sort(compare);
          missing = true;
        }
      }
      if (!missing) return;
      // other worktrees' paths this write merged reach the view, as growth, at the next `refresh`
      this.store.meta.set(key, formatEntries(stored, this.shape));
    });
  }

  /**
   * Adds `paths` to `entry`'s numbers. Returns those it lacked, in their
   * order, a repeated one as often as given, as `merge` does.
   */
  #merge(entry: string, paths: readonly RelativePath[]): RelativePath[] {
    const table = this.#table;
    const known = this.#sets.get(entry) ?? NO_IDS;
    const added = paths.filter((path) => {
      const id = table.known(path);
      return id === undefined || !holds(known, id);
    });
    if (added.length > 0)
      this.#sets.set(
        entry,
        union(
          known,
          added.map((p) => table.id(p)),
        ),
      );
    else if (!this.#sets.has(entry)) this.#sets.set(entry, NO_IDS);
    return added;
  }
}

/** Whether ascending `ids` hold `id`. */
function holds(ids: PathIds, id: number): boolean {
  let low = 0;
  let high = ids.length - 1;
  while (low <= high) {
    const middle = (low + high) >>> 1;
    const at = ids[middle] as number;
    if (at === id) return true;
    if (at < id) low = middle + 1;
    else high = middle - 1;
  }
  return false;
}

/** Ascending `ids` with `more`, each once, in an array of exactly that length. */
function union(ids: PathIds, more: number[]): PathIds {
  more.sort((a, b) => a - b);
  const out: number[] = new Array(ids.length + more.length);
  let size = 0;
  let i = 0;
  let j = 0;
  while (i < ids.length || j < more.length) {
    const a = i < ids.length ? (ids[i] as number) : Number.POSITIVE_INFINITY;
    const b = j < more.length ? (more[j] as number) : Number.POSITIVE_INFINITY;
    const next = a <= b ? a : b;
    if (a <= b) i += 1;
    if (b <= a) j += 1;
    if (size === 0 || out[size - 1] !== next) out[size++] = next;
  }
  out.length = size;
  return out;
}

function merge(
  sets: Map<string, Set<RelativePath>>,
  entry: string,
  paths: readonly RelativePath[],
): RelativePath[] {
  const known = sets.get(entry) ?? new Set<RelativePath>();
  const added = paths.filter((p) => !known.has(p));
  for (const path of added) known.add(path);
  sets.set(entry, known);
  return added;
}

/** The stored text of `entries`, as every daemon writes it: entries and paths sorted. */
export function formatEntries(
  entries: Record<string, RelativePath[]>,
  shape: "map" | "list",
): string {
  if (shape === "list") return JSON.stringify(entries[LIST] ?? []);
  return JSON.stringify(
    Object.fromEntries(Object.entries(entries).sort(([a], [b]) => compare(a, b))),
  );
}

/** A missing or malformed key reads as nothing observed; a list as its one entry. */
export function parseEntries(
  raw: string | null,
  shape: "map" | "list",
): Record<string, RelativePath[]> {
  if (raw === null) return {};
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return {};
  }
  const entries = shape === "list" ? { [LIST]: value } : value;
  if (!isRecord(entries)) return {};
  return Object.fromEntries(
    Object.entries(entries).flatMap(([entry, paths]) =>
      Array.isArray(paths) ? [[entry, paths.filter((p) => typeof p === "string")]] : [],
    ),
  );
}
