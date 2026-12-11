import { createHash } from "node:crypto";
import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { compare } from "../fs/compare.js";
import { isRecord } from "../fs/json.js";
import type { AbsolutePath, ProjectName, RelativePath } from "../types/common.js";
import type { FileHash, HashSource, TestFileRef } from "../types/keys.js";
import type { FileChange } from "../types/revision.js";
import type { Store } from "../types/store.js";

/**
 * Spec 001 D3 as amended (task 001-132): the project paths a test file's runs
 * were observed to read, stat, list, load or execute, beyond its static
 * closure. One map per project from test path to paths, shared by every
 * worktree of the repository, merged and never pruned. A listed directory is
 * held as its listing path (`listingPath`).
 */
export function observedMetaKey(project: ProjectName): string {
  return `observed.${project}`;
}

/**
 * Spec 016 D4 (row 007-56): the paths that put their test file in `direct`
 * when they change (`ObservedInputs.direct`: what a process the test file
 * started imported), its closure's paths among them. The same map and rule
 * as {@link observedMetaKey}, in a key of its own: an older daemon parses
 * that key as test path to paths.
 */
export function observedDirectMetaKey(project: ProjectName): string {
  return `observedDirect.${project}`;
}

/**
 * The closure entry of a listed directory: its path with a trailing `/`, the
 * worktree root `./`. It hashes as the directory's entry names
 * (`Listings`), so a file added to it or removed re-keys the test file.
 */
export function listingPath(directory: RelativePath): RelativePath {
  return directory === "" ? "./" : `${directory}/`;
}

/** The directory of a listing path, or `null` for a file path. */
export function listedDirectory(path: RelativePath): RelativePath | null {
  if (!path.endsWith("/")) return null;
  return path === "./" ? "" : path.slice(0, -1);
}

/** Directory names Python tools keep their caches and installs in (row 011-484). */
const TOOL_ARTIFACT_DIRS = new Set([
  "__pycache__",
  ".pytest_cache",
  ".ruff_cache",
  ".mypy_cache",
  ".tox",
  ".nox",
  ".hypothesis",
  "__pypackages__",
]);

/**
 * Row 011-484: whether `path`, a file or a listing path, is a Python
 * virtualenv or tool-cache artifact: below a directory in
 * `TOOL_ARTIFACT_DIRS` or one whose name starts with `.venv` (as the pytest
 * resolver reads virtualenvs), or compiled bytecode (`.pyc`, `.pyo`). A
 * test that walks a Python subtree reads them, and `uv`, `ruff` or `pytest`
 * rewrite them, so they are no runtime input: the record drops them and every
 * read of the shared observed set leaves them out. A bare `venv` directory is
 * kept, since source directories take that name.
 */
export function isObservedToolArtifact(path: RelativePath): boolean {
  const target = listedDirectory(path) ?? path;
  if (target === "") return false;
  if (target.endsWith(".pyc") || target.endsWith(".pyo")) return true;
  // Row 025-50: every artifact directory starts with `.` or `__`; a path with no segment that
  // does is no artifact, found without splitting it (most paths of most closures).
  if (!mayHoldArtifactDir(target)) return false;
  return target
    .split("/")
    .some((segment) => TOOL_ARTIFACT_DIRS.has(segment) || segment.startsWith(".venv"));
}

/** Whether a segment of `path` starts with `.` or `__`, as each `TOOL_ARTIFACT_DIRS` name and `.venv` do. */
function mayHoldArtifactDir(path: string): boolean {
  return (
    path.startsWith(".") || path.startsWith("__") || path.includes("/.") || path.includes("/__")
  );
}

/** The listing paths whose entry names an add or delete of `path` can change: every ancestor's. */
export function ancestorListings(path: RelativePath): RelativePath[] {
  const out = [listingPath("")];
  for (let at = path.indexOf("/"); at >= 0; at = path.indexOf("/", at + 1)) {
    out.push(listingPath(path.slice(0, at)));
  }
  return out;
}

/** The worktree's own git entry, a key input by its kind (`gitEntryByKind`). */
export const GIT_ENTRY: RelativePath = ".git";

/**
 * `hashOf` with the worktree's own `.git` hashed by its kind (task 001-262):
 * a file or a directory, `null` when absent. A linked worktree's `.git` file
 * names the worktree, as the root path does, which no key holds; by its bytes
 * a test file that reads it would never inherit across worktrees. Untracked
 * while `hashOf` does not track it, so the stability check has its entry;
 * the kind is read when asked, since the watcher never sees `.git` change.
 * Nothing under `.git/` is observed (the recorder skips it).
 */
export function gitEntryByKind(root: AbsolutePath, hashOf: HashSource): HashSource {
  return (path) => {
    const hash = hashOf(path);
    if (path !== GIT_ENTRY || hash === undefined) return hash;
    const entry = statSync(join(root, path), { throwIfNoEntry: false });
    if (entry === undefined) return null;
    const kind = entry.isDirectory() ? "directory" : "file";
    return createHash("sha1").update(`.git ${kind}`).digest("hex");
  };
}

/**
 * This worktree's view of the shared observed sets and their `direct`
 * marks, one `SharedPaths` per project and key. `see` and `mark` add to the
 * view only; `write`, inside the record's transaction, merges into the store
 * what the view holds and the store lacks.
 */
export class ObservedSets {
  readonly #paths = new Map<ProjectName, SharedPaths>();
  readonly #direct = new Map<ProjectName, SharedPaths>();

  constructor(private readonly store: Store) {}

  /** The observed paths of `testFile`, sorted; listing paths among them. Reads its project once. */
  of(testFile: TestFileRef): readonly RelativePath[] {
    return this.#pathsOf(testFile.project).of(testFile.path);
  }

  /** The paths that put `testFile` in `direct` (016 D4), sorted. */
  directOf(testFile: TestFileRef): readonly RelativePath[] {
    return this.#directOf(testFile.project).of(testFile.path);
  }

  /**
   * Merges what the store holds for `projects` into this view, read only
   * when it changed. Returns the test files whose set grew.
   */
  refresh(projects: Iterable<ProjectName>): TestFileRef[] {
    return [...new Set(projects)].flatMap((project) => {
      this.#directOf(project).refresh();
      return this.#pathsOf(project)
        .refresh()
        .map((path) => ({ project, path }));
    });
  }

  /** Adds `paths` to `testFile`'s set in this view, not in the store (row 016-29). Returns the new ones. */
  see(testFile: TestFileRef, paths: readonly RelativePath[]): RelativePath[] {
    return this.#pathsOf(testFile.project).see(testFile.path, paths);
  }

  /** `see`, then `write`: for a caller outside a record. */
  add(testFile: TestFileRef, paths: readonly RelativePath[]): RelativePath[] {
    const added = this.see(testFile, paths);
    this.write();
    return added;
  }

  /**
   * Adds `direct`, paths a process `testFile` started imported, to its marks
   * in this view, not in the store (row 007-56). Returns the new ones.
   */
  mark(testFile: TestFileRef, direct: readonly RelativePath[]): RelativePath[] {
    return this.#directOf(testFile.project).see(testFile.path, direct);
  }

  /** Merges into the store each set and mark the view holds and the store lacks. */
  write(): void {
    for (const paths of this.#paths.values()) paths.write();
    for (const direct of this.#direct.values()) direct.write();
  }

  #pathsOf(project: ProjectName): SharedPaths {
    return viewOf(
      this.#paths,
      project,
      () => new SharedPaths(this.store, observedMetaKey(project)),
    );
  }

  #directOf(project: ProjectName): SharedPaths {
    return viewOf(
      this.#direct,
      project,
      () => new SharedPaths(this.store, observedDirectMetaKey(project)),
    );
  }
}

/** The view of `project` in `views`, made by `make` at the first ask. */
export function viewOf<V>(views: Map<ProjectName, V>, project: ProjectName, make: () => V): V {
  const view = views.get(project) ?? make();
  views.set(project, view);
  return view;
}

/** The one entry of a key stored as an array of paths (`SharedPaths`, the list shape). */
const LIST = "";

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
 */
export class SharedPaths {
  readonly #sets = new Map<string, Set<RelativePath>>();
  /** The stored value last merged into the view; `undefined` until the first read. */
  #read: string | null | undefined = undefined;
  /** Per entry: the paths `see` added that no `write` has found stored yet. */
  readonly #unwritten = new Map<string, Set<RelativePath>>();

  constructor(
    private readonly store: Store,
    readonly key: string,
    private readonly shape: "map" | "list" = "map",
  ) {}

  /** The paths of `entry`, sorted; the list shape's entry is `""`. */
  of(entry: string = LIST): readonly RelativePath[] {
    if (this.#read === undefined) this.refresh();
    return [...(this.#sets.get(entry) ?? [])].sort(compare);
  }

  /** Merges what the store holds into the view, when it changed. Returns the entries that grew. */
  refresh(): string[] {
    const { key } = this;
    const raw = this.store.meta.get(key);
    if (raw === this.#read) return [];
    this.#read = raw;
    const grown: string[] = [];
    for (const [entry, paths] of Object.entries(parse(raw, this.shape))) {
      if (merge(this.#sets, entry, paths).length > 0) grown.push(entry);
    }
    return grown;
  }

  /** Adds `paths` to `entry` in the view, not in the store. Returns the new ones. */
  see(entry: string, paths: readonly RelativePath[]): RelativePath[] {
    if (this.#read === undefined) this.refresh();
    const added = merge(this.#sets, entry, paths);
    if (added.length > 0) merge(this.#unwritten, entry, added);
    return added;
  }

  /** Merges into the store the paths `see` added that it lacks, in one transaction. */
  write(): void {
    if (this.#unwritten.size === 0) return;
    const { key } = this;
    this.store.transaction(() => {
      const stored = parse(this.store.meta.get(key), this.shape);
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
      this.store.meta.set(key, format(stored, this.shape));
    });
  }
}

/**
 * The entries of one shared `meta` key (`SharedPaths`): a map of test path to
 * paths, or, in the list shape, the one entry `""`. Spec 018 D2's export reads
 * them as stored.
 */
export function readSharedEntries(
  store: Store,
  key: string,
  shape: "map" | "list" = "map",
): Record<string, RelativePath[]> {
  return parse(store.meta.get(key), shape);
}

/**
 * Spec 018 D3 step 4: adds to the shared `meta` key each of `entries` it has
 * no entry for, and changes no entry it holds, so no local key moves. Inside
 * the caller's transaction. Returns the entries added.
 */
export function addMissingEntries(
  store: Store,
  key: string,
  entries: Readonly<Record<string, readonly RelativePath[]>>,
  shape: "map" | "list" = "map",
): string[] {
  const stored = parse(store.meta.get(key), shape);
  const added = Object.keys(entries).filter((entry) => stored[entry] === undefined);
  if (added.length === 0) return [];
  for (const entry of added) stored[entry] = [...new Set(entries[entry])].sort(compare);
  store.meta.set(key, format(stored, shape));
  return added;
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
function format(entries: Record<string, RelativePath[]>, shape: "map" | "list"): string {
  if (shape === "list") return JSON.stringify(entries[LIST] ?? []);
  return JSON.stringify(
    Object.fromEntries(Object.entries(entries).sort(([a], [b]) => compare(a, b))),
  );
}

/**
 * The hashes of a listed directory the watcher sees no file in that holds no
 * names on disk (row 016-26): absent, or empty. No list of names joins to
 * either text, since no name is empty, so neither keys as a listing of
 * names, nor as none, as every such listing did before 0.1.316.
 */
export const ABSENT_LISTING: FileHash = createHash("sha1").update("\0absent").digest("hex");
const EMPTY_LISTING: FileHash = createHash("sha1").update("\0empty").digest("hex");

/**
 * The entry names of every listed directory, as a run lists them: the names
 * on disk, with the names of the files the watcher tracks there (row
 * 023-76). Before that row a directory that held a tracked file hashed its
 * tracked names only, so a run that listed an ignored name there shared its
 * key with a run that did not (review 0.1.611-rereview N1). The tracked
 * names are built on first use, then kept by `apply`; the names on disk are
 * read when a key is computed, and again at each revision (`apply`, row
 * 016-24), since no change the watcher reports moves an ignored name.
 * Absent or empty, a directory hashes as a marker of its own (row 016-26).
 * With equal names on disk, a directory hashes as a commit's tree does
 * (`namesHash` over the tracked names).
 */
export class Listings {
  /** directory -> entry name -> tracked files below it. */
  #entries: Map<RelativePath, Map<string, number>> | null = null;
  /** Each listed directory hashed -> the hash of its names on disk last seen (rows 016-24, 023-76). */
  readonly #seen = new Map<RelativePath, FileHash>();

  constructor(
    private readonly files: () => Iterable<RelativePath>,
    private readonly root: AbsolutePath,
  ) {}

  /** The hash of `directory`'s sorted entry names, on disk and tracked; a marker when it holds none. */
  hashOf(directory: RelativePath): FileHash {
    const disk = this.#namesOnDisk(directory);
    const diskHash = markerOr(disk);
    this.#seen.set(directory, diskHash);
    const tracked = this.#index().get(directory);
    if (tracked === undefined || tracked.size === 0) return diskHash;
    return namesHash([...new Set([...(disk ?? []), ...tracked.keys()])]);
  }

  /**
   * A run of the only test file that lists `directories` ended (row 016-24):
   * the names each one hashed from disk holds now are that run's own, a test
   * that writes into the directory it lists say. `apply` then moves its
   * listing only when its names differ from these; the keys keep the names
   * the run began with. A name another process wrote during the run is
   * taken as the run's own too, so a key does not certify what the run
   * listed: the commit side counts a folder reader's result only when the
   * commit worktree wrote it (row 023-70, review 0.1.612 B1).
   */
  ran(directories: readonly RelativePath[]): void {
    for (const directory of directories) {
      if (this.#seen.has(directory)) this.#seen.set(directory, this.#onDisk(directory));
    }
  }

  /** The hash of the names `directory` holds on disk, a marker when it holds none. */
  #onDisk(directory: RelativePath): FileHash {
    return markerOr(this.#namesOnDisk(directory));
  }

  /** The names `directory` holds on disk; `null` when it is absent. */
  #namesOnDisk(directory: RelativePath): string[] | null {
    try {
      return readdirSync(join(this.root, directory));
    } catch {
      return null;
    }
  }

  /**
   * The listing paths of `directory` and of every directory below it that
   * holds a tracked file, sorted: what a recursive listing of `directory`
   * returned names from (review wave 12d, B5; task 001-134). An add or delete
   * anywhere below moves one of them, since each holds immediate names only.
   */
  below(directory: RelativePath): RelativePath[] {
    const prefix = directory === "" ? "" : `${directory}/`;
    const out = [listingPath(directory)];
    for (const [listed, names] of this.#index()) {
      if (listed !== directory && listed.startsWith(prefix) && names.size > 0) {
        out.push(listingPath(listed));
      }
    }
    return out.sort(compare);
  }

  /**
   * Applies the adds and deletes among `changes`, and reads each directory
   * hashed from disk again (row 016-24); returns the listing paths they may
   * move: those the changes reach, and those whose names differ from the
   * names last seen.
   */
  apply(changes: readonly FileChange[]): RelativePath[] {
    const moved = new Set<RelativePath>();
    for (const change of changes) {
      const added = change.oldHash === null && change.newHash !== null;
      const deleted = change.newHash === null && change.oldHash !== null;
      if (added || deleted) this.#move(moved, change.path, added ? 1 : -1);
    }
    for (const [directory, seen] of this.#seen) {
      const hash = this.#onDisk(directory);
      if (hash === seen) continue;
      this.#seen.set(directory, hash);
      moved.add(listingPath(directory));
    }
    return [...moved];
  }

  /**
   * Counts `paths` as adds: present files `files` left out until now, an
   * extra file git sees since (row 011-270). Returns the listing paths they
   * move. A later delete of one then takes back its own count only.
   */
  join(paths: readonly RelativePath[]): RelativePath[] {
    const moved = new Set<RelativePath>();
    for (const path of paths) this.#move(moved, path, 1);
    return [...moved];
  }

  /** Adds `path`'s listings to `moved` and counts it by `by`, once the entries are read. */
  #move(moved: Set<RelativePath>, path: RelativePath, by: 1 | -1): void {
    for (const listing of ancestorListings(path)) moved.add(listing);
    if (this.#entries !== null) this.#count(this.#entries, path, by);
  }

  #index(): Map<RelativePath, Map<string, number>> {
    if (this.#entries === null) {
      const entries = new Map<RelativePath, Map<string, number>>();
      for (const path of this.files()) this.#count(entries, path, 1);
      this.#entries = entries;
    }
    return this.#entries;
  }

  #count(entries: Map<RelativePath, Map<string, number>>, path: RelativePath, by: 1 | -1): void {
    let directory = "";
    let rest = path;
    for (;;) {
      const at = rest.indexOf("/");
      const name = at < 0 ? rest : rest.slice(0, at);
      const names = entries.get(directory) ?? new Map<string, number>();
      const count = (names.get(name) ?? 0) + by;
      if (count > 0) names.set(name, count);
      else names.delete(name);
      entries.set(directory, names);
      if (at < 0) return;
      directory = directory === "" ? name : `${directory}/${name}`;
      rest = rest.slice(at + 1);
    }
  }
}

/** The hash of a listing's names on disk: a marker when absent (`null`) or empty. */
function markerOr(names: string[] | null): FileHash {
  if (names === null) return ABSENT_LISTING;
  return names.length === 0 ? EMPTY_LISTING : namesHash(names);
}

/**
 * Row 025-45: bounds for the {@link namesHash} memo.
 * Each entry holds one NUL-joined sorted listing key (`joined`) and its
 * 40-char SHA-1 hex digest.
 * Bounded by total stored key length (`NAMES_HASH_MEMO_MAX_CHARS` = 1,048,576
 * UTF-16 code units, <= 1.0 MiB ASCII / <= 2.0 MiB UTF-16), entry count
 * (`NAMES_HASH_MEMO_LIMIT` = 2,048, above a typical repository's ~500-1,300
 * distinct listings), and per-entry key length (`NAMES_HASH_MEMO_MAX_ENTRY_CHARS`
 * = 16,384, above this repository's largest directory at 10,031 chars, so one
 * huge listing hashes without clearing the cache). When adding an entry would
 * exceed the entry or character budget, the memo clears and starts again (as
 * `PATH_MEMO_LIMIT` in `worktree-paths.ts` does). Typical memory on this
 * repository (~500-1,300 listings, ~52K-135K chars): ~150-300 KB; worst-case
 * ceiling at cap (keys + digests + Map slots): ~1.25 MiB (ASCII) to ~2.25 MiB
 * (UTF-16).
 *
 * Invalidation: keyed by the full canonical input (`names.sort(compare).join("\0")`),
 * so any added, removed or renamed entry produces a different key and misses
 * the memo; clearing when `NAMES_HASH_MEMO_LIMIT` or `NAMES_HASH_MEMO_MAX_CHARS`
 * is reached also forces re-hashing on a subsequent call.
 */
export const NAMES_HASH_MEMO_LIMIT = 2048;
export const NAMES_HASH_MEMO_MAX_CHARS = 1_048_576;
export const NAMES_HASH_MEMO_MAX_ENTRY_CHARS = 16_384;
const namesHashMemo = new Map<string, FileHash>();
let namesHashMemoChars = 0;

/** The hash of a listing's entry names, sorted; an import hashes a commit's listings with it (018 D11). */
export function namesHash(names: string[]): FileHash {
  const joined = names.sort(compare).join("\0");
  const cached = namesHashMemo.get(joined);
  if (cached !== undefined) return cached;
  const hash = createHash("sha1").update(joined).digest("hex");
  if (joined.length <= NAMES_HASH_MEMO_MAX_ENTRY_CHARS) {
    const reset =
      namesHashMemo.size >= NAMES_HASH_MEMO_LIMIT ||
      namesHashMemoChars + joined.length > NAMES_HASH_MEMO_MAX_CHARS;
    if (reset) namesHashMemo.clear();
    namesHashMemoChars = (reset ? 0 : namesHashMemoChars) + joined.length;
    namesHashMemo.set(joined, hash);
  }
  return hash;
}

/** A missing or malformed key reads as nothing observed; a list as its one entry. */
function parse(raw: string | null, shape: "map" | "list"): Record<string, RelativePath[]> {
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
