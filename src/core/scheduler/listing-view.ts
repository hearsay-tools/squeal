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
import { readComponent, readListing } from "./listing-read.js";

/*
 * Row 025-58 (spec 025 D21), rebuilt on row 025-65's rule (the human,
 * 2026-12-11): a stored record whose list names a directory listing depends
 * on every entry of that directory and on the directory itself.
 *
 * - A touched entry is a touch on the directory: the start's touch hook
 *   (`forgetStartTouched`) adds every ancestor listing of a touched path.
 * - The directory's own change identity is recorded (`worktree_listing_views`),
 *   and so is that of every directory its path resolves through, from the
 *   worktree root down (review 025-58-r3 B1: `a/b` moved aside, replaced
 *   while the walk read `a/b/data/`, and restored leaves `data`'s identity
 *   as it was, and moves `a/`'s). The start's reconciliation reads each
 *   recorded directory (`check`); one whose identity moved, or whose last
 *   read was racy, is touched, and so is every listing below it; their
 *   records are deleted like a file's, in the same transaction.
 * - No before/after certification: a walk view reads a listing from this
 *   snapshot (`viewOf`), never live, as it reads a file from the stat cache.
 *   What the walk read after the snapshot is guarded by the next start's
 *   check, as 025-65 guards file records.
 *
 * A directory no start has read has no view: a list naming it first is
 * recorded pending (`name`, in `storeClosures`' transaction), with each
 * component it resolves through that has no record yet, and the next start
 * reads them before its walks. A component later named as a listing keeps
 * the identity a start read; its view waits for the next start. A walk while it is pending publishes no
 * view proof (no own walk, no package view), so the next start need not
 * count it as touched. A running daemon reads no directory again: a record a
 * refinement stamps names the start's read, and an edit since moved the
 * identity the next start compares.
 */

/** What walk views and the start's touch hook read of this worktree's listed directories. */
export interface ListingViews {
  /** The view of `directory` as this start read it; `undefined` before that read or where it declined. */
  viewOf(directory: RelativePath): string | undefined;
  /** Records the listing paths among `paths` no start has read, and their unrecorded components, as pending; inside the caller's transaction. */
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
   * transaction: reads every recorded directory (a listing's identity and
   * view, a component's identity), records what it read, and returns the
   * paths touched: each recorded directory whose identity moved or whose last
   * read was racy (`isTouched`), with every listing below it. A pending
   * record is read, never touched. A listing with a component no record
   * holds (none should: `name` writes them together) is touched too.
   */
  check(): RelativePath[] {
    if (this.#checked) return [];
    this.#checked = true;
    const records = this.#load();
    const touched = new Set<RelativePath>(this.#unrecordedComponents(records));
    const at = this.options.now();
    const moved: RelativePath[] = [];
    const writes: ListingRecord[] = [];
    for (const [path, stored] of records) {
      const directory = listedDirectory(path);
      if (directory === null) continue;
      const read = (stored.listed ? readListing : readComponent)(this.options.root, directory);
      const record: ListingRecord = {
        path,
        identity: read.identity,
        trusted: read.mtimeMs === undefined || at - read.mtimeMs >= RACY_WINDOW_MS,
        listed: stored.listed,
        view: read.view ?? null,
      };
      if (isTouched(stored, record)) moved.push(path);
      if (!sameRecord(stored, record)) writes.push(record);
      records.set(path, record);
    }
    for (const component of moved) {
      touched.add(component);
      for (const [path, record] of records) {
        if (record.listed && isBelow(path, component)) touched.add(path);
      }
    }
    const conn = listingConnection(this.options.store);
    if (conn !== undefined) writeListingViews(conn, this.options.worktreeId, writes, at);
    return [...touched];
  }

  /** Adds each listing's unrecorded components as pending; returns those listings. */
  #unrecordedComponents(records: Map<RelativePath, ListingRecord>): RelativePath[] {
    const listings: RelativePath[] = [];
    for (const [path, record] of [...records]) {
      const directory = listedDirectory(path);
      if (!record.listed || directory === null) continue;
      for (const component of ancestorListings(directory)) {
        if (records.has(component)) continue;
        records.set(component, pendingRecord(component, false));
        if (listings.at(-1) !== path) listings.push(path);
      }
    }
    return listings;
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
    const add = (record: ListingRecord) => {
      records.set(record.path, record);
      pending.push(record);
    };
    for (const path of paths) {
      const directory = listedDirectory(path);
      if (directory === null) continue;
      const stored = records.get(path);
      // A component named as a listing keeps the identity a start read; its view waits for the next.
      if (stored === undefined) add(pendingRecord(path, true));
      else if (!stored.listed) add({ ...stored, listed: true, view: null });
      for (const component of ancestorListings(directory)) {
        if (!records.has(component)) add(pendingRecord(component, false));
      }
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
    a.identity === b.identity &&
    a.trusted === b.trusted &&
    a.listed === b.listed &&
    a.view === b.view &&
    a.path === b.path
  );
}

function pendingRecord(path: RelativePath, listed: boolean): ListingRecord {
  return { path, identity: null, trusted: true, listed, view: null };
}

/** Whether the listing `path` resolves through the directory `component` (itself included). */
function isBelow(path: RelativePath, component: RelativePath): boolean {
  return component === listingPath("") || path.startsWith(component);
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
