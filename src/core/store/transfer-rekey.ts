import { encodeSegment, keyFromSegments } from "../keys/check-key.js";
import { importDifferences } from "../keys/environment-descriptor.js";
import {
  ABSENT_LISTING,
  GIT_ENTRY,
  gitKindHash,
  listedDirectory,
  namesHash,
} from "../keys/observed.js";
import { testFileId } from "../keys/reverse-index.js";
import type { ProjectName, RelativePath, WorktreeId } from "../types/common.js";
import type { CheckKey, EnvironmentHash, FileHash, TestFileRef } from "../types/keys.js";
import type { Store } from "../types/store.js";
import { type StoredEnvironment, worktreeEnvironment } from "./environments.js";
import {
  type ExportedEnvironment,
  type ExportedTestFile,
  type KeyParts,
  OBSERVED_MAPS,
  type ObservedEntries,
  type ResultsBundle,
} from "./transfer-bundle.js";
import { sharedEntries } from "./transfer-lists.js";
import type { RekeyRefusal } from "./transfer-rekeys.js";

/*
 * Spec 018 D11: an import stores each exported file's results at the key
 * the file has here at the export's content: the list this worktree keys
 * the file by (`Rekeying.closure`: its daemon's, or for `squeal import`
 * with no daemon the stored list with this worktree's declared inputs and
 * the shared observed entries, `storedClosure`) over the blob ids of the
 * export's commit, this worktree's environment hash where D10 finds the two
 * equal, and the key's two other segments as the export gives them
 * (`keyParts`). Re-keying needs proof: the exported key must come out of the
 * export's own list over the same commit with the export's environment hash
 * and those segments. This worktree's list must also hold every path of
 * the export's list (review wave-5 B1): a key here that left out a file or
 * listing the exported run read would stay equal when that input changes.
 * A daemon at the same content then computes the same key; at other
 * content it does not. Row 018-79 (D11 as amended 2026-12-05): never a list
 * another worktree stored, and each file's outcome is this worktree's own
 * (`transfer-rekeys.ts`).
 */

/** What re-keying reads beside the store: the export commit's files and this worktree's lists (018 D11). */
export interface Rekeying {
  readonly worktreeId: WorktreeId;
  /** Each file's blob id at the export's commit (`committedBlobs`); `null` when the commit is not here. */
  readonly blobs: ReadonlyMap<RelativePath, FileHash> | null;
  /**
   * Row 018-75: this worktree's `.git` keyed by its kind, as its daemon
   * holds it (`gitEntryHash`); `null` when the worktree holds none. The
   * commit's blobs never hold `.git`, so `commitSegments` encodes it
   * absent, which no worktree's key does.
   */
  readonly gitEntry: FileHash | null;
  /**
   * Row 018-79: the list this worktree keys `ref` by, observed paths
   * included; `undefined` when it keys the file by none yet. Read once per
   * file, inside the re-key's read.
   */
  readonly closure: (ref: TestFileRef) => readonly RelativePath[] | undefined;
}

/** One exported file's key here and the inputs D5 compares (018 D11). */
export interface Rekeyed {
  readonly key: CheckKey;
  readonly environment: EnvironmentHash;
  /** The list the key was computed over: this worktree's. */
  readonly closure: readonly RelativePath[];
  /** This store's observed entries of the file, as the key took them. */
  readonly observed: ObservedEntries;
}

/** Why one exported file kept its exported key here, and the list it compared (row 018-79). */
export interface Refused {
  readonly refused: RekeyRefusal;
  readonly list: readonly RelativePath[] | null;
}

/** One exported file's re-key here: its key, or why it kept the exported one. */
export type RekeyOutcome = Rekeyed | Refused;

export const NO_PARTS: KeyParts = { dependencies: "", runtime: "" };

/** The re-keyed ones of `outcomes`. */
export function rekeyedOf(outcomes: ReadonlyMap<string, RekeyOutcome>): Map<string, Rekeyed> {
  const out = new Map<string, Rekeyed>();
  for (const [id, outcome] of outcomes) if ("key" in outcome) out.set(id, outcome);
  return out;
}

/**
 * Each exported file of `bundle` by `testFileId`, with its key here or why
 * it keeps the exported one. Reads the observed entries as the store holds
 * them now, and the lists through `rekeying.closure`, so call it after the
 * import added its own.
 */
export function rekeyFiles(
  store: Store,
  bundle: ResultsBundle,
  rekeying: Rekeying,
): Map<string, RekeyOutcome> {
  const out = new Map<string, RekeyOutcome>();
  const { blobs } = rekeying;
  if (blobs === null) {
    for (const f of bundle.testFiles) out.set(testFileId(f), { refused: "commit", list: null });
    return out;
  }
  const at = commitSegments(blobs);
  const exported = new Map(bundle.environments.map((e) => [e.project, e]));
  const local = new Map<ProjectName, EnvironmentHash | null>();
  const entries = sharedEntries(store);
  for (const file of bundle.testFiles) {
    const ref: TestFileRef = { project: file.project, path: file.path };
    const id = testFileId(ref);
    const environment = exported.get(file.project);
    if (environment === undefined || !proven(file, environment, at)) {
      out.set(id, { refused: "unproven", list: null });
      continue;
    }
    if (!local.has(file.project)) {
      local.set(file.project, localHash(store, rekeying.worktreeId, environment));
    }
    const here = local.get(file.project) ?? null;
    if (here === null) {
      out.set(id, { refused: "environment", list: null });
      continue;
    }
    const own = rekeying.closure(ref);
    if (own === undefined) {
      out.set(id, { refused: "unlisted", list: null });
      continue;
    }
    const closure = [...own];
    if (!holdsEvery(closure, file.closure?.paths ?? [])) {
      out.set(id, { refused: "list", list: closure });
      continue;
    }
    const observed: { -readonly [M in keyof ObservedEntries]: ObservedEntries[M] } = {};
    for (const map of OBSERVED_MAPS) {
      const paths = entries(map, file.project)[file.path];
      if (paths !== undefined) observed[map] = paths;
    }
    const key = keyOver(
      here,
      ref,
      closure,
      gitEntryAt(at, rekeying.gitEntry),
      file.keyParts ?? NO_PARTS,
    );
    out.set(id, { key, environment: here, closure, observed });
  }
  return out;
}

/** Whether `file`'s exported key comes out of its own list over the commit, with the export's environment hash. */
export function proven(
  file: ExportedTestFile,
  environment: ExportedEnvironment,
  at: (path: RelativePath) => string,
): boolean {
  if (file.closure === null) return false;
  const parts = file.keyParts ?? NO_PARTS;
  const { paths } = file.closure;
  if (keyOver(environment.hash, file, paths, at, parts) === file.key) return true;
  if (!paths.includes(GIT_ENTRY)) return false;
  // Row 018-75: `.git` is in no commit's blobs, so `at` encodes it absent,
  // while the export's worktree keys it by its kind; the key is proven when
  // it reproduces with `.git` as a file, a directory or absent.
  return GIT_ENTRY_HASHES.some(
    (hash) => keyOver(environment.hash, file, paths, gitEntryAt(at, hash), parts) === file.key,
  );
}

/** `.git`'s hash in a key: each kind a worktree's daemon encodes, or absent (row 018-75). */
const GIT_ENTRY_HASHES: readonly (FileHash | null)[] = [
  gitKindHash("file"),
  gitKindHash("directory"),
  null,
];

/** `at` with `.git` encoded of `hash` — a worktree's kind hash, `null` when it holds none (row 018-75). */
export function gitEntryAt(
  at: (path: RelativePath) => string,
  hash: FileHash | null,
): (path: RelativePath) => string {
  const segment = encodeSegment(GIT_ENTRY, hash);
  return (path) => (path === GIT_ENTRY ? segment : at(path));
}

/** Whether `here` holds every path of `exported`: a re-key may add inputs to a key, never drop one (review wave-5 B1). */
function holdsEvery(here: readonly RelativePath[], exported: readonly RelativePath[]): boolean {
  const held = new Set(here);
  return exported.every((path) => held.has(path));
}

/** This worktree's environment hash of the export's project when D10 finds the two equal (`rekeyedHash`). */
function localHash(
  store: Store,
  worktreeId: WorktreeId,
  exported: ExportedEnvironment,
): EnvironmentHash | null {
  return rekeyedHash(exported, worktreeEnvironment(store, worktreeId, exported.project));
}

/**
 * `here`'s hash, the one a re-key stores at, when D10 finds `exported` and
 * `here` equal for a pass; `null` when they differ, when the worktree has
 * none recorded yet, or when a side holds no descriptor to compare. Row
 * 018-79 asks it of an import status compares (`reasonOf`).
 */
export function rekeyedHash(
  exported: Pick<ExportedEnvironment, "hash" | "descriptor">,
  here: StoredEnvironment | null,
): EnvironmentHash | null {
  if (here === null) return null;
  if (here.hash === exported.hash) return here.hash;
  if (exported.descriptor === null || here.descriptor === null) return null;
  return importDifferences(exported.descriptor, here.descriptor).length === 0 ? here.hash : null;
}

/** The check key over `paths`, each `at` the commit (`checkKey`'s encoding). */
export function keyOver(
  environment: EnvironmentHash,
  testFile: TestFileRef,
  paths: readonly RelativePath[],
  at: (path: RelativePath) => string,
  parts: KeyParts,
): CheckKey {
  const segments = paths.map(at);
  return keyFromSegments(environment, testFile, segments, parts.dependencies, parts.runtime);
}

/**
 * Each path's key segment as a daemon at the commit's content encodes it
 * (`encodeSegment`), once per path: a file by its blob id, none when the
 * commit holds no file there; a listing by the entry names of the commit's
 * tree, `ABSENT_LISTING` for a directory it does not hold.
 */
export function commitSegments(
  blobs: ReadonlyMap<RelativePath, FileHash>,
): (path: RelativePath) => string {
  let names: Map<RelativePath, Set<string>> | null = null;
  const segments = new Map<RelativePath, string>();
  const hashOf = (path: RelativePath): FileHash | null => {
    const directory = listedDirectory(path);
    if (directory === null) return blobs.get(path) ?? null;
    names ??= entryNames(blobs.keys());
    const held = names.get(directory);
    return held === undefined ? ABSENT_LISTING : namesHash([...held]);
  };
  return (path) => {
    let segment = segments.get(path);
    if (segment === undefined) {
      segment = encodeSegment(path, hashOf(path));
      segments.set(path, segment);
    }
    return segment;
  };
}

/** Each directory's entry names: its files and the subdirectories that hold one. */
function entryNames(paths: Iterable<RelativePath>): Map<RelativePath, Set<string>> {
  const names = new Map<RelativePath, Set<string>>();
  for (const path of paths) {
    let directory = "";
    for (const name of path.split("/")) {
      const held = names.get(directory) ?? new Set<string>();
      held.add(name);
      names.set(directory, held);
      directory = directory === "" ? name : `${directory}/${name}`;
    }
  }
  return names;
}
