import { createHash } from "node:crypto";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { LS_TREE_TIMEOUT_MS, lsTreeArgs } from "../commit/tree.js";
import { compare } from "../fs/compare.js";
import { runGit, runGitBytes, splitNul } from "../fs/git.js";
import { byteName, byteNames, decodedName, fitsPathspecs, namesBelow } from "../fs/git-names.js";
import {
  ABSENT_LISTING,
  GIT_ENTRY,
  Listings,
  listedDirectory,
  listingPath,
  namesHash,
} from "../keys/observed.js";
import { inputsOfReads, type ListingsBelow, type ObservedRead } from "../scheduler/observed.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { FileHash } from "../types/keys.js";
import { type Certify, isSignature, NO_END } from "./certify.js";
import { ownMap, ownValue } from "./own-map.js";
import { type Withheld, withheldOf } from "./withheld.js";

/*
 * Spec 018 D8 and D9 (2026-11-09, review of 0.1.421 second round B1, "one
 * owner for input evidence"): the evidence that ties a shard's results to
 * content. While `squeal ci record` runs the command, every process records
 * the content of each input at the moment it read it, a listing's names at
 * the moment it listed, a path's absence at the moment it probed, and each
 * path it wrote (`src/runners/ci-runtime/evidence.cjs`). `squeal ci
 * export` keys a file only when every input of its closure has such
 * evidence, none of it cancelled by a write, equal to the export's checkout.
 * A regular file's read is its signature at that moment, certified after
 * the command against the file then (`certify.ts`; row 018-107); neither a
 * clean checkout nor a path git did not report stands for evidence.
 */

/** Per input path the run read, listed or probed: a file's blob id (`null`: none), a listing path's names hash. */
export type InputEvidence = Readonly<Record<RelativePath, FileHash | null>>;

/** The names `directory` holds on disk, hashed; a marker when it is absent. */
export function listingHash(root: AbsolutePath, directory: RelativePath): FileHash {
  try {
    return namesHash(readdirSync(join(root, directory)));
  } catch {
    return ABSENT_LISTING;
  }
}

/** The worktree's `.git` by its kind, as a key holds it (`gitEntryByKind`); `null` when absent. */
export function gitEntryHash(root: AbsolutePath): FileHash | null {
  const entry = statSync(join(root, GIT_ENTRY), { throwIfNoEntry: false });
  if (entry === undefined) return null;
  const kind = entry.isDirectory() ? "directory" : "file";
  return createHash("sha1").update(`.git ${kind}`).digest("hex");
}

/**
 * The content here of an input path, as its key holds it (018 D9): a listing
 * path by the names on disk (`listingHash`), `.git` by its kind
 * (`gitEntryHash`), a file by `file`, its blob id as the caller reads it
 * (`ci export`: the stat cache; the gate's `--parts`: the bytes on disk).
 */
export function hereOf<T>(
  root: AbsolutePath,
  file: (path: RelativePath) => T,
): (path: RelativePath) => FileHash | null | T {
  return (path) => {
    const directory = listedDirectory(path);
    if (directory !== null) return listingHash(root, directory);
    if (path === GIT_ENTRY) return gitEntryHash(root);
    return file(path);
  };
}

/**
 * Spec 018 D32 (row 018-57): an input path's content in `commit`'s tree,
 * as its key holds it, the one owner of "equal to the commit" for `ci
 * record`'s `stable` and `ci export`'s rule (D33). A file: its blob id in
 * `git ls-tree -r -z --full-tree` (as `committedBlobs`), `null` when the
 * tree holds no blob there (a submodule, a directory, no entry). A listing
 * path: the names hash of the entries the tree holds directly in that
 * directory (files, symlinks, submodules, subtrees), `ABSENT_LISTING` when
 * it holds no such directory. Ignored and untracked names on disk are not
 * in it, so a listing that holds them differs from the commit. `.git` is
 * never in a tree: `null`.
 */
export async function atCommit(
  root: AbsolutePath,
  commit: string,
): Promise<(path: RelativePath) => FileHash | null> {
  return (await committedInputs(root, commit)).at;
}

/**
 * `atCommit`, and every input path the commit's tree holds, sorted: each
 * file (a blob, a symlink), and the listing path of each directory it holds,
 * the root's `./` among them. `ci record` hashes these at both ends (D30).
 */
export async function committedInputs(
  root: AbsolutePath,
  commit: string,
): Promise<{
  readonly paths: readonly RelativePath[];
  readonly at: (path: RelativePath) => FileHash | null;
}> {
  const out = await runGit(root, lsTreeArgs(commit), { timeoutMs: LS_TREE_TIMEOUT_MS });
  const blobs = new Map<RelativePath, FileHash>();
  const names = new Map<RelativePath, Set<string>>();
  const add = (path: RelativePath) => {
    for (let child = path; ; ) {
      const slash = child.lastIndexOf("/");
      const directory = slash < 0 ? "" : child.slice(0, slash);
      const known = names.get(directory);
      if (known === undefined) names.set(directory, new Set([child.slice(slash + 1)]));
      else known.add(child.slice(slash + 1));
      // A directory seen before has its ancestors' names already.
      if (directory === "" || known !== undefined) return;
      child = directory;
    }
  };
  for (const entry of splitNul(out)) {
    // `<mode> SP <type> SP <object> TAB <path>`; `-r` lists blobs and submodules, no tree.
    const tab = entry.indexOf("\t");
    if (tab <= 0) continue;
    const [, type, object] = entry.slice(0, tab).split(" ");
    const path = entry.slice(tab + 1);
    if (type === "blob" && object !== undefined) blobs.set(path, object);
    add(path);
  }
  const listings = new Map<RelativePath, FileHash>();
  const at = (path: RelativePath): FileHash | null => {
    const directory = listedDirectory(path);
    if (directory === null) return blobs.get(path) ?? null;
    let hash = listings.get(directory);
    if (hash === undefined) {
      const held = names.get(directory);
      hash = held === undefined ? ABSENT_LISTING : namesHash([...held]);
      listings.set(directory, hash);
    }
    return hash;
  };
  const paths = [...blobs.keys(), ...[...names.keys()].map(listingPath)].sort(compare);
  return { paths, at };
}

/**
 * `inputsOfReads` for a caller with no worktree keys, the gate's `--parts`
 * (spec 020 D13.2, row 020-20): a recursive listing reads the listings of
 * the files git does not ignore now (`listingsBelowHere`).
 */
export async function inputsOfReadsHere(
  root: AbsolutePath,
  reads: readonly ObservedRead[],
): Promise<readonly RelativePath[][]> {
  const recursive = reads.flatMap((r) => r.observed.recursive ?? []);
  return (await inputsOfReads(root, reads, await listingsBelowHere(root, recursive))).inputs;
}

/**
 * `ListingsBelow` over the files git does not ignore below `directories`,
 * as the daemon's keys list files (`WorktreeKeys.bootstrap`): tracked and
 * untracked, a deleted one not. No git call when `directories` is empty.
 * Past `fitsPathspecs`, git lists every file, the directories off its
 * command line (row 018-108). Either way the names below a directory are
 * kept by their bytes before they are decoded (`namesBelow`, review
 * 0.1.804 B1), and each directory is literal, so the files below one do
 * not depend on the others asked.
 */
export async function listingsBelowHere(
  root: AbsolutePath,
  directories: readonly RelativePath[],
): Promise<ListingsBelow> {
  if (directories.length === 0) return (directory) => [listingPath(directory)];
  const asked = [...new Set(directories.map((d) => (d === "" ? "." : d)))];
  const specs = fitsPathspecs(asked) ? ["--", ...asked] : [];
  const names = (args: readonly string[]) =>
    runGitBytes(root, ["--literal-pathspecs", "ls-files", "-z", ...args, ...specs]).then(byteNames);
  const [listed, deleted] = await Promise.all([
    names(["--cached", "--others", "--exclude-standard"]),
    names(["--deleted"]),
  ]);
  const keys = asked.flatMap((d) => byteName(d.replace(/\/+$/, "")) ?? []);
  const gone = new Set(deleted);
  const files = namesBelow(listed, new Set(keys))
    .filter((name) => !gone.has(name))
    .map(decodedName);
  const listings = new Listings(() => files, root);
  return (directory) => listings.below(directory);
}

interface EvidenceLine {
  readonly e?: Record<string, unknown>;
  readonly w?: readonly unknown[];
  readonly t?: readonly unknown[];
  /** On a withheld run's line (`t` holds `""`): why (`WithholdCause`). */
  readonly c?: unknown;
  /** On a withheld run's line: the test file the process ran, relative; `null` unknown. */
  readonly f?: unknown;
  /** The time on its thread's clock at this line (`clock.cjs`), in ms. */
  readonly o?: unknown;
}

/**
 * Row 018-29: the time Squeal's hooks took in the command, from the clock
 * each process and thread wrote beside its evidence: its last time, summed.
 * Informational: no evidence, key or refusal reads it.
 */
export interface HooksTime {
  readonly ms: number;
  /** The processes and threads whose evidence file holds a time. */
  readonly threads: number;
}

/**
 * The command's evidence from the files `evidence.cjs` appended to `dir`,
 * one per process and thread: each path's one value. A path with two values
 * (it changed while the run read it), or written, or below a path written
 * with everything below it, has none. Sorted by path. A line that does not
 * parse is skipped; the evidence in it is lost, which only leaves files out.
 * A file's read is certified by `certify` (`readRecorded`).
 */
export function readEvidence(dir: AbsolutePath, certify: Certify = NO_END): InputEvidence {
  return readRecorded(dir, certify).evidence;
}

/**
 * Spec 018 D31 (row 018-57): the paths a hooked process of the command
 * wrote, read with two contents, read without certification (row 018-107:
 * a signature that differs at the end, or of a file not settled at the
 * read; `certify.ts`), or removed a tree at, sorted; a tree's
 * path stands for everything below it. `"all"`: a process withheld its
 * paths (row 018-23), so every path is touched.
 */
export type TouchedPaths = readonly RelativePath[] | "all";

/** What the hooks of one command recorded. */
export interface Recorded {
  readonly evidence: InputEvidence;
  readonly hooks: HooksTime;
  readonly touched: TouchedPaths;
  /** Row 018-110: with `touched` `"all"`, why; absent otherwise. */
  readonly withheld?: Withheld;
}

/**
 * `readEvidence`, the time the hooks took (`HooksTime`) and the touched
 * paths (`TouchedPaths`), from one read of `dir`. Each file read's
 * signature is the end hash `certify` gives it; one it does not certify
 * cancels its path. Without `certify`, every signature cancels (`NO_END`).
 */
export function readRecorded(dir: AbsolutePath, certify: Certify = NO_END): Recorded {
  const values = new Map<RelativePath, FileHash | null>();
  /** Paths read with two contents, or read without certification. */
  const cancelled = new Set<RelativePath>();
  const written = new Set<RelativePath>();
  const trees = new Set<RelativePath>();
  const { lines, hooks } = evidenceLines(dir);
  for (const line of lines) {
    for (const [path, read] of Object.entries(line.e ?? {})) {
      if (typeof read !== "string" && read !== null) continue;
      const value = certify(path, read);
      if (value === undefined) {
        cancelled.add(path);
        continue;
      }
      const known = values.get(path);
      if (known === undefined) values.set(path, value);
      else if (known !== value) cancelled.add(path);
    }
    for (const path of line.w ?? []) if (typeof path === "string") written.add(path);
    for (const path of line.t ?? []) if (typeof path === "string") trees.add(path);
  }
  const below = writtenBelow(trees);
  const kept = [...values].filter(
    ([path]) => !cancelled.has(path) && !written.has(path) && !below(path),
  );
  const touched: TouchedPaths = trees.has("")
    ? "all"
    : [...new Set([...cancelled, ...written, ...trees])].sort(compare);
  const withheld = touched === "all" ? withheldOf(lines) : undefined;
  return {
    evidence: ownMap(kept.sort(([a], [b]) => compare(a, b))),
    hooks,
    touched,
    ...(withheld === undefined ? {} : { withheld }),
  };
}

/**
 * Row 018-107 (review 0.1.803-r2 B6): the paths in `dir`'s evidence a
 * hooked read gave a signature of, sorted: the files `ci record` reads at
 * the end to certify them (`certify.ts`).
 */
export function signedPaths(dir: AbsolutePath): RelativePath[] {
  const paths = new Set<RelativePath>();
  for (const line of evidenceLines(dir).lines) {
    for (const [path, read] of Object.entries(line.e ?? {})) {
      if (typeof read === "string" && isSignature(read)) paths.add(path);
    }
  }
  return [...paths].sort(compare);
}

/** Every line in `dir`'s files, and per file the latest time its clock wrote, summed. */
function evidenceLines(dir: AbsolutePath): { lines: EvidenceLine[]; hooks: HooksTime } {
  let names: string[];
  try {
    // Row 018-110: `attribution.cjs` keeps its records beside the evidence, as `.json`.
    names = readdirSync(dir)
      .filter((name) => name.endsWith(".ndjson"))
      .sort(compare);
  } catch {
    return { lines: [], hooks: { ms: 0, threads: 0 } };
  }
  const lines: EvidenceLine[] = [];
  let ms = 0;
  let threads = 0;
  for (const name of names) {
    // The clock only grows: a file's latest time is its largest.
    let latest: number | null = null;
    for (const text of readFileSync(join(dir, name), "utf8").split("\n")) {
      if (text === "") continue;
      try {
        const value: unknown = JSON.parse(text);
        if (typeof value !== "object" || value === null) continue;
        lines.push(value as EvidenceLine);
        const { o } = value as EvidenceLine;
        if (typeof o === "number" && Number.isFinite(o) && o >= 0)
          latest = Math.max(latest ?? 0, o);
      } catch {
        // a line cut short by a process stopped mid-write
      }
    }
    if (latest !== null) {
      ms += latest;
      threads += 1;
    }
  }
  return { lines, hooks: { ms, threads } };
}

/** Whether a path, a file or a listing path, is one of `trees` or below one. */
function writtenBelow(trees: ReadonlySet<RelativePath>): (path: RelativePath) => boolean {
  // `""`: the root, every path below it (a process withheld the whole run).
  if (trees.has("")) return () => true;
  return (path) => {
    const bare = path.endsWith("/") ? path.slice(0, -1) : path;
    if (trees.has(bare)) return true;
    for (let at = bare.indexOf("/"); at >= 0; at = bare.indexOf("/", at + 1)) {
      if (trees.has(bare.slice(0, at))) return true;
    }
    return false;
  };
}

/**
 * Spec 018 D9: the inputs among `paths`, a keyed file's closure, the shard's
 * `evidence` does not certify at `here` (this checkout's content, as its key
 * holds it; `undefined` unknown). Certified: the run's read-time evidence
 * holds the path and equals `here`. Empty: the file's result is of this
 * content.
 */
export function uncertified(
  paths: readonly RelativePath[],
  evidence: InputEvidence,
  here: (path: RelativePath) => FileHash | null | undefined,
): RelativePath[] {
  return uncertifiedWhy(paths, evidence, here).map((input) => input.path);
}

/**
 * Why the evidence does not certify an input (row 020-49, #205):
 * `unrecorded`, it holds no content of the path; `unknown`, the content
 * here is not known; `differs`, it holds other content than here.
 */
export type Uncertified = "unrecorded" | "unknown" | "differs";

/** `uncertified`'s inputs, in the order of `paths`, each with why. */
export function uncertifiedWhy(
  paths: readonly RelativePath[],
  evidence: InputEvidence,
  here: (path: RelativePath) => FileHash | null | undefined,
): { readonly path: RelativePath; readonly why: Uncertified }[] {
  return paths.flatMap((path) => {
    const why = whyUncertified(path, evidence, here);
    return why === null ? [] : [{ path, why }];
  });
}

/** Why `evidence` does not certify `path` here; `null` when it does. */
function whyUncertified(
  path: RelativePath,
  evidence: InputEvidence,
  here: (path: RelativePath) => FileHash | null | undefined,
): Uncertified | null {
  const recorded = ownValue(evidence, path);
  if (recorded === undefined) return "unrecorded";
  const now = here(path);
  if (now === undefined) return "unknown";
  return recorded === now ? null : "differs";
}
