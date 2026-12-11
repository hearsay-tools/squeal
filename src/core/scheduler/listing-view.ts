import { createHash } from "node:crypto";
import { type BigIntStats, lstatSync, readdirSync, realpathSync, type Stats } from "node:fs";
import { join } from "node:path";
import { RACY_WINDOW_MS } from "../hash/stat-cache.js";
import { ancestorListings, listedDirectory, listingPath } from "../keys/observed.js";
import { forgetListsNaming } from "../store/forget-lists.js";
import {
  type ListingRecord,
  listingConnection,
  readListingViews,
  writeListingViews,
} from "../store/listing-views.js";
import type { AbsolutePath, EpochMs, RelativePath, WorktreeId } from "../types/common.js";
import type { Store } from "../types/store.js";

/*
 * Row 025-58 (spec 025 D21), rebuilt on row 025-65's rule (the human,
 * 2026-12-11): a stored record whose list names a directory listing depends
 * on every entry of that directory and on the directory itself.
 *
 * - A touched entry is a touch on the directory: the start's touch hook
 *   (`forgetStartTouched`) adds every ancestor listing of a touched path.
 * - The directory's own change identity is recorded (`worktree_listing_views`):
 *   the start's reconciliation reads each recorded directory (`check`), and
 *   one whose identity moved, or whose last read was racy, is touched; its
 *   records are deleted like a file's, in the same transaction.
 * - No before/after certification: a walk view reads a listing from this
 *   snapshot (`viewOf`), never live, as it reads a file from the stat cache.
 *   What the walk read after the snapshot is guarded by the next start's
 *   check, as 025-65 guards file records.
 *
 * A directory no start has read has no view: a list naming it first is
 * recorded pending (`name`, in `storeClosures`' transaction), and the next
 * start reads it before its walks. A walk while it is pending publishes no
 * view proof (no own walk, no package view), so the next start need not
 * count it as touched. A running daemon reads no directory again: a record a
 * refinement stamps names the start's read, and an edit since moved the
 * identity the next start compares.
 */

/** A listed directory as one read finds it: its stat identity and its view, both or neither stable. */
export interface ListingRead {
  /** `mtime/ctime/inode` in nanoseconds of what stands at the path, `-` when nothing does. */
  readonly identity: string;
  /** `listingView`; `undefined` where it declines or the directory moved during the read. */
  readonly view: string | undefined;
  /** Its mtime in milliseconds; `undefined` when nothing stands there, `Infinity` (racy) when it moved during the read. */
  readonly mtimeMs: number | undefined;
}

/** Reads `directory` under `root`: its identity before and after its view, which must agree. */
export function readListing(root: AbsolutePath, directory: RelativePath): ListingRead {
  const before = identityOf(join(root, directory));
  const view = listingView(root, directory);
  const after = identityOf(join(root, directory));
  const stable = before.identity === after.identity;
  return {
    identity: after.identity,
    view: stable ? view : undefined,
    mtimeMs: stable ? after.mtimeMs : Number.POSITIVE_INFINITY,
  };
}

function identityOf(path: string): { identity: string; mtimeMs: number | undefined } {
  let stats: BigIntStats | undefined;
  try {
    stats = lstatSync(path, { bigint: true, throwIfNoEntry: false });
  } catch {
    stats = undefined;
  }
  if (stats === undefined) return { identity: "-", mtimeMs: undefined };
  return {
    identity: `${stats.mtimeNs}/${stats.ctimeNs}/${stats.ino}`,
    mtimeMs: Number(stats.mtimeNs / 1_000_000n),
  };
}

/**
 * Row 025-58 (redo, reviews 025-w17 B2, 025-w17-r2 B2 and B3): what a walk
 * of the listed `directory` under `root` could read, hashed: its own kind
 * and, for a directory, each entry's name with its kind, as one
 * `JSON.stringify` (names as hex of their bytes), so no name can stand for a
 * delimiter. `undefined` where it could not prove that: a symlink at or above
 * it under `root` or among its entries, a path that escapes `root`, a read
 * error. Nothing here names a repository, runner or path.
 */
export function listingView(root: AbsolutePath, directory: RelativePath): string | undefined {
  const parts = directory === "" ? [] : directory.split("/");
  if (parts.some((part) => part === "" || part === "." || part === "..")) return undefined;
  try {
    const own = ownKind(root, parts);
    if (own === undefined) return undefined;
    const seen: unknown[] = [own];
    if (own === "d") {
      const entries = readdirSync(join(root, directory), {
        withFileTypes: true,
        encoding: "buffer",
      });
      // Every component counts, after the read too: the real path is the path itself under the root.
      if (realpathSync(join(root, directory)) !== join(realpathSync(root), directory)) {
        return undefined;
      }
      const named: [string, string][] = [];
      for (const entry of entries) {
        if (entry.isSymbolicLink()) return undefined;
        named.push([entry.name.toString("hex"), kindOf(entry)]);
      }
      seen.push(named.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
    }
    return createHash("sha256").update(JSON.stringify(seen)).digest("base64");
  } catch {
    return undefined;
  }
}

/**
 * The kind of `parts` under `root`, read one component at a time without
 * following a symlink: `d`, `f`, `o`, or `-` where a component is missing or
 * a file stands where a directory would; `undefined` at any symlink.
 */
function ownKind(root: AbsolutePath, parts: readonly string[]): string | undefined {
  let path: string = root;
  for (const [at, part] of parts.entries()) {
    path = join(path, part);
    const stats = lstatSync(path, { throwIfNoEntry: false });
    if (stats === undefined) return "-";
    if (stats.isSymbolicLink()) return undefined;
    if (at < parts.length - 1 && !stats.isDirectory()) return "-";
    if (at === parts.length - 1) return kindOf(stats);
  }
  return "d";
}

/** `f` a file, `d` a directory, `o` anything else that is no symlink. */
function kindOf(entry: Pick<Stats, "isFile" | "isDirectory">): string {
  return entry.isFile() ? "f" : entry.isDirectory() ? "d" : "o";
}

/** What walk views and the start's touch hook read of this worktree's listed directories. */
export interface ListingViews {
  /** The view of `directory` as this start read it; `undefined` before that read or where it declined. */
  viewOf(directory: RelativePath): string | undefined;
  /** Records the listing paths among `paths` no start has read as pending; inside the caller's transaction. */
  name(paths: readonly RelativePath[]): void;
}

/** This process's snapshot of the worktree's listed directories (above). */
export class StartListings implements ListingViews {
  #records: Map<RelativePath, ListingRecord> | undefined;
  #checked = false;

  constructor(
    private readonly options: {
      readonly root: AbsolutePath;
      readonly store: Store;
      readonly worktreeId: WorktreeId;
      readonly now: () => EpochMs;
    },
  ) {}

  /**
   * Once per process, at the start's reconciliation and inside its
   * transaction: reads every recorded directory, records what it read, and
   * returns the listing paths touched (`isTouched`): a moved identity, or a
   * racy last read. A pending record is read, never touched.
   */
  check(): RelativePath[] {
    if (this.#checked) return [];
    this.#checked = true;
    const records = this.#load();
    const at = this.options.now();
    const touched: RelativePath[] = [];
    const writes: ListingRecord[] = [];
    for (const [path, stored] of records) {
      const directory = listedDirectory(path);
      if (directory === null) continue;
      const read = readListing(this.options.root, directory);
      const record: ListingRecord = {
        path,
        identity: read.identity,
        trusted: read.mtimeMs === undefined || at - read.mtimeMs >= RACY_WINDOW_MS,
        view: read.view ?? null,
      };
      if (isTouched(stored, record)) touched.push(path);
      if (!sameRecord(stored, record)) writes.push(record);
      records.set(path, record);
    }
    const conn = listingConnection(this.options.store);
    if (conn !== undefined) writeListingViews(conn, this.options.worktreeId, writes, at);
    return touched;
  }

  viewOf(directory: RelativePath): string | undefined {
    if (!this.#checked) return undefined;
    const record = this.#load().get(listingPath(directory));
    if (record === undefined || record.identity === null) return undefined;
    return record.view ?? undefined;
  }

  name(paths: readonly RelativePath[]): void {
    const records = this.#load();
    const pending: ListingRecord[] = [];
    for (const path of paths) {
      if (listedDirectory(path) === null || records.has(path)) continue;
      const record: ListingRecord = { path, identity: null, trusted: true, view: null };
      records.set(path, record);
      pending.push(record);
    }
    const conn = listingConnection(this.options.store);
    if (conn !== undefined) {
      writeListingViews(conn, this.options.worktreeId, pending, this.options.now());
    }
  }

  #load(): Map<RelativePath, ListingRecord> {
    if (this.#records === undefined) {
      const conn = listingConnection(this.options.store);
      this.#records =
        conn === undefined ? new Map() : readListingViews(conn, this.options.worktreeId);
    }
    return this.#records;
  }
}

/**
 * Whether a directory read as `now` is touched since `stored`: its identity
 * moved, or the stored read was racy. A pending record is never touched.
 * Whatever the view: the rule's "entries the same" case is the one no view
 * catches, and a changed view is no safer, since a later return to the
 * stored view would leave a record stamped with it, by a walk that may have
 * read another state, proving again (an entry's kind swapped during a walk,
 * then changed and changed back across starts).
 */
function isTouched(stored: ListingRecord, now: ListingRecord): boolean {
  if (stored.identity === null) return false;
  return !stored.trusted || stored.identity !== now.identity;
}

function sameRecord(a: ListingRecord, b: ListingRecord): boolean {
  return (
    a.identity === b.identity && a.trusted === b.trusted && a.view === b.view && a.path === b.path
  );
}

/**
 * The start's touch hook (`WorktreeKeys.forgetTouched`), inside the
 * reconciliation's transaction: the paths `touchedUnchanged` found, each
 * one's ancestor listings (a touched entry is a touch on its directory), and
 * the listed directories `check` found touched, with theirs. Deletes every
 * stored record naming one (`forgetListsNaming`) and returns them all, which
 * the start holds as touched (`startTouched`). With nothing touched, no
 * lookup and no deletion runs.
 */
export function forgetStartTouched(
  listings: StartListings,
  store: Store,
  worktreeId: WorktreeId,
  touched: readonly RelativePath[],
): RelativePath[] {
  const all = new Set<RelativePath>();
  for (const path of [...touched, ...listings.check()]) {
    all.add(path);
    for (const listing of ancestorListings(listedDirectory(path) ?? path)) {
      if (listing !== path) all.add(listing);
    }
  }
  const paths = [...all];
  forgetListsNaming(store, paths, worktreeId);
  return paths;
}
