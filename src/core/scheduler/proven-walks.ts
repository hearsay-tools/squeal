import { join, posix } from "node:path";
import { inflateRawSync } from "node:zlib";
import { isFileSync } from "../keys/files.js";
import { gitEntryByKind, listedDirectory } from "../keys/observed.js";
import { hasImportGraphTables } from "../store/import-edges.js";
import { listWalkKeys, type OwnWalkOf, ownWalks, walkHash } from "../store/list-walks.js";
import { connectionOf } from "../store/store.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { CheckKey, TestFileRef } from "../types/keys.js";
import type { SchedulerContext } from "./context.js";
import { storeClosures } from "./revision.js";
import type { WalkEntry } from "./stored-affected.js";
import { type WalkView, walkViews } from "./walk-view.js";

/*
 * Row 023-46 (`tasks/023-46-notes.md`): which misses of a start need no
 * walk. A `test_file_imports` row is written only by a real walk, at the key
 * that walk's closure gave (`recordImportGraph`). A key covers the
 * environment, the test path, the dependency segment and every closure path
 * present here with its bytes; it leaves out a path that is absent here
 * (`encodeSegment` of a `null` hash). The rule a lookup hit is trusted by
 * (B1) and `closureTrust` reads closures by.
 *
 * Review wave-23-third B2: an equal key proves the list's present paths, not
 * its absent ones; a path absent here (`hashOf` `null`, the test that drops
 * it from the key) is not in the key. Row 023-46 then walked a miss whose
 * list named any absent path; row 011-487 replaces that with the one rule
 * below (`unprovenBy`), which a hit obeys too. The default snapshot path is a
 * function of the test path alone, which the key holds, so every walk at the
 * key lists it alike; it is never counted absent. Listing paths are never
 * absent (an absent directory lists as `ABSENT_LISTING`, never `null`).
 */

/** Whether the store holds a walk of a test file at a key; `false` throughout without the walk tables. */
export type WalkedAt = (ref: TestFileRef, key: CheckKey) => boolean;

/** The store's walks, read one point at a time. */
export function storedWalks(context: Pick<SchedulerContext, "store">): WalkedAt {
  let conn: ReturnType<typeof connectionOf>;
  try {
    conn = connectionOf(context.store);
  } catch {
    // A store `openStore` did not open (a test's wrapper) holds no walks it can read.
    return () => false;
  }
  if (!hasImportGraphTables(conn)) return () => false;
  return (ref, key) =>
    conn.get(
      "SELECT 1 AS found FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      ref.project,
      ref.path,
      key,
    ) !== null;
}

/*
 * Row 011-487 (spec 011 C3, amended 2026-12-05; `research/borrowed-closure-list.md`,
 * option d): one rule proves a stored list here, for a start's lookup hit and
 * its miss alike. The shared `test_files` row is whichever worktree walked
 * last, and an equal key proves the bytes of the paths present here, never
 * which file an import resolves to: another branch's list can name a target
 * its walk resolved (`src/x.js`) that is absent here, where the import
 * resolves elsewhere (`src/x.ts`), and the key over it then equals one stored
 * while the target was absent (a false pass held). So a list is proven only
 * when every path the writing walk resolved an import to (each walked file
 * and each static or dynamic target, `WalkEntry`) exists here. A listed path
 * no walk resolved, a resolution candidate, may be absent: it enters no key,
 * and the writer's resolution failed there too. A list naming no absent path
 * is proven without reading a walk, since every resolved target is listed.
 *
 * Row 011-489 (review 011-487-0.1.756 S1): the writing walk is the one
 * recorded with the list (`list-walks.ts`), at the key it was stored at, and
 * only while the shared row is the write it was recorded with and the walk
 * at that key is the one that wrote it (review wave-151 B1, B2). The writer's
 * current key is no witness: a content re-key commits before the runner
 * refines, so it can return to an older key whose walk did not write the
 * list (an `@x/x` alias that resolved nowhere names no path, and proved a
 * list naming the `src/x.js` another walk resolved). None recorded (a runner
 * that stores no walk, an import-written list, a list written since without
 * a walk or by an earlier release, a walk pruned) is `NO_WRITER_WALK`.
 */

/** Why a stored list is not proven here; the one place a later row narrows (row 025-49: `provenHere`). */
export type Unproven =
  /** The writing walk resolved an import to a path absent here. */
  | "resolved-target-absent"
  /** The list names a path absent here and the walk that wrote it is not stored. */
  | typeof NO_WRITER_WALK
  /** The list names a path this start found touched (row 025-65, `namesStartTouched`). */
  | typeof START_TOUCHED;

/** A list naming a path whose stat moved with its bytes unchanged since its walk could have run. */
export const START_TOUCHED = "start-touched";

/*
 * Row 025-65 (`research/released-walk-provenance.md`): a walk that read a
 * listed file while it held other bytes, restored before the walk ended,
 * stores its list, its packages and its walk under the restored bytes. A
 * running daemon's next batch finds the file touched and walks every file
 * whose closure names it again (task 001-159, `fetchRunnerPart`); a start's
 * reconciliation finds the same touch (`WorktreeKeys.startTouched`). Until
 * the baseline walks them, no stored list, package record, own walk or
 * stored walk naming such a path proves a closure: each is read as absent.
 */
export function namesStartTouched(
  keys: Pick<SchedulerContext["keys"], "startTouched">,
  list: readonly RelativePath[],
): boolean {
  const touched = keys.startTouched();
  return touched.size > 0 && list.some((path) => touched.has(path));
}

/** A list that names an absent path, with no writing walk stored to prove it. */
export const NO_WRITER_WALK = "no-writer-walk";

/** What the rule reads of one stored list here. */
export interface ListFacts {
  /** Whether `path` has no file here and is no listing path. */
  absent(path: RelativePath): boolean;
  /** The walk that wrote the list; `undefined` when none is stored. */
  writerWalk(): readonly WalkEntry[] | undefined;
}

/** Vitest's default snapshot path of a test file: `<dir>/__snapshots__/<name>.snap`. */
function defaultSnapshotPath(path: RelativePath): RelativePath {
  return posix.join(posix.dirname(path), "__snapshots__", `${posix.basename(path)}.snap`);
}

/** The rule over one list: `null` when proven here, else why not. */
export function unprovenBy(
  ref: TestFileRef,
  list: readonly RelativePath[],
  facts: ListFacts,
): Unproven | null {
  const snapshot = defaultSnapshotPath(ref.path);
  const absent = (path: RelativePath) => path !== snapshot && facts.absent(path);
  if (!list.some(absent)) return null;
  const walk = facts.writerWalk();
  if (walk === undefined) return NO_WRITER_WALK;
  for (const [path, statics, dynamics] of walk) {
    if (absent(path) || statics.some(absent) || dynamics.some(absent)) {
      return "resolved-target-absent";
    }
  }
  return null;
}

/** Whether a stored list is proven here (`unprovenBy`). */
export type ListTrust = (ref: TestFileRef, list: readonly RelativePath[]) => Unproven | null;

/**
 * The rule as a start asks it, for a lookup hit (`baseline`, `dormantLookup`)
 * and a miss (`unprovenWalks`). A path the stat cache has not hashed is
 * read on disk by the key's own file test, so a list checked before its key
 * is assembled reads the same absences the key would leave out: a missing
 * path and a directory where the list names a file.
 */
export function listTrust(
  context: Pick<SchedulerContext, "root" | "keys" | "store" | "worktreeId">,
): ListTrust {
  const hashOf = gitEntryByKind(context.root, (path) => context.keys.cache.hashOf(path));
  const absent = (path: RelativePath) => {
    if (listedDirectory(path) !== null) return false;
    const hash = hashOf(path);
    if (hash !== undefined) return hash === null;
    // The key's own file test (`readIfFile`): a directory at the path is absent too (review B1).
    return !isFileSync(join(context.root, path) as AbsolutePath);
  };
  const read = walkReader(context);
  const walkKey = listWalkKeys(context.store);
  const ownWalk = ownWalks(context.store, context.worktreeId);
  const views = walkViews(context);
  return (ref, list) => {
    if (namesStartTouched(context.keys, list)) return START_TOUCHED;
    const why = unprovenBy(ref, list, {
      absent,
      writerWalk: () => {
        const recorded = walkKey(ref, list);
        return recorded === undefined ? undefined : read(ref, recorded.key, recorded.walkHash);
      },
    });
    return why === null || provenHere(ref, list, ownWalk, views, context.keys.index) ? null : why;
  };
}

/*
 * Row 025-49 (spec 025 D13): a list the rule above leaves unproven is proven
 * by this worktree's own walk that returned it unchanged (`test_file_own_walks`),
 * while the shared row is still this worktree's write, the view of the list
 * here (the environment and every listed path's hash or absence,
 * `walk-view.ts`) equals the record's, and the key the file holds, once the
 * index holds one, is the record's. Creating or deleting a listed path, an
 * edit of one, another environment or another worktree's write of the row
 * each leave it to the rule above, so walked. A start's first lookup asks
 * before the key is assembled; the view stands in for it there.
 */
function provenHere(
  ref: TestFileRef,
  list: readonly RelativePath[],
  ownWalk: OwnWalkOf,
  views: WalkView,
  index: Pick<SchedulerContext["keys"]["index"], "key">,
): boolean {
  const record = ownWalk(ref);
  if (record === undefined) return false;
  const view = views(ref, list);
  if (view === undefined || view !== record.view) return false;
  const key = index.key(ref);
  return key === null || key === record.key;
}

/** The store's walks, decoded; `undefined` throughout without the walk tables. */
/** The walk stored at `key`; undefined when none is, or (review wave-151 B2) it is not the walk hashed `hash`. */
function walkReader(
  context: Pick<SchedulerContext, "store">,
): (ref: TestFileRef, key: CheckKey, hash: string) => readonly WalkEntry[] | undefined {
  let conn: ReturnType<typeof connectionOf>;
  try {
    conn = connectionOf(context.store);
  } catch {
    return () => undefined;
  }
  if (!hasImportGraphTables(conn)) return () => undefined;
  return (ref, key, hash) => {
    const row = conn.get(
      "SELECT imports FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
      ref.project,
      ref.path,
      key,
    );
    if (row === null || !(row.imports instanceof Uint8Array)) return undefined;
    const walk = inflateRawSync(row.imports);
    if (walkHash(walk) !== hash) return undefined;
    return JSON.parse(walk.toString("utf8")) as WalkEntry[];
  };
}

/**
 * `files` split by whether the store proves their key's walk; a file with no
 * key, no closure list or a list the rule does not prove is never proven.
 */
export function provenWalks<F extends { readonly ref: TestFileRef; readonly key: CheckKey | null }>(
  files: readonly F[],
  walkedAt: WalkedAt,
  listOf: (ref: TestFileRef) => readonly RelativePath[] | undefined,
  unproven: (ref: TestFileRef, list: readonly RelativePath[]) => Unproven | null,
): { readonly proven: F[]; readonly unproven: F[] } {
  const proven: F[] = [];
  const rest: F[] = [];
  for (const file of files) {
    const list = listOf(file.ref);
    const isProven =
      file.key !== null &&
      list !== undefined &&
      unproven(file.ref, list) === null &&
      walkedAt(file.ref, file.key);
    (isProven ? proven : rest).push(file);
  }
  return { proven, unproven: rest };
}

/**
 * The refs of `misses` a start's recheck still walks. The proven ones keep
 * the stored list's closure, as a lookup hit does; their closure rows are
 * written as this worktree's, as their walk would have written them.
 */
export function unprovenWalks(
  context: SchedulerContext,
  misses: readonly { readonly ref: TestFileRef; readonly key: CheckKey | null }[],
): TestFileRef[] {
  const trust = listTrust(context);
  const { proven, unproven } = provenWalks(
    misses,
    storedWalks(context),
    (ref) => context.keys.index.closure(ref)?.paths,
    trust,
  );
  if (proven.length > 0) {
    storeClosures(
      context,
      proven.map((file) => file.ref),
    );
  }
  return unproven.map((file) => file.ref);
}
