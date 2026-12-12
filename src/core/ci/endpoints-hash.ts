import { readdir } from "node:fs/promises";
import { join } from "node:path";
import { mapConcurrent } from "../fs/concurrency.js";
import { hashFile, type ObjectFormat } from "../hash/blob.js";
import { ABSENT_LISTING, listedDirectory, namesHash } from "../keys/observed.js";
import { gitHead } from "../status/git-head.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { FileHash } from "../types/keys.js";
import type { EndRead } from "./certify.js";
import { committedInputs, hereOf } from "./inputs.js";

/*
 * Spec 018 D30: the work of one end of `ci record`'s endpoint hashing, in
 * whichever process does it (row 018-67: a child of `ci record`'s, by
 * default). Its input and its result are plain data, so they cross to a
 * child and back.
 */

/**
 * What one end hashes: before the command, `HEAD`'s tree; after it, the
 * same paths of the same commit, and then (row 018-107, review
 * 0.1.803-r2 B6) `reads`, the other files the command's hooked reads took
 * signatures of, each with its signature. Or `reads` alone, when there are
 * no second endpoint hashes (`HEAD` moved, no commit).
 */
export type EndWork =
  | { readonly root: AbsolutePath; readonly format: ObjectFormat; readonly commit: null }
  | {
      readonly root: AbsolutePath;
      readonly format: ObjectFormat;
      readonly commit: string;
      readonly paths: readonly RelativePath[];
      readonly reads?: readonly RelativePath[];
    }
  | {
      readonly root: AbsolutePath;
      readonly format: ObjectFormat;
      readonly reads: readonly RelativePath[];
    };

/**
 * The hashes one end took, by `paths`' index; before the command, also the
 * commit's own. After it, `paths` is the work's paths and then its `reads`.
 */
export interface EndHashes {
  /** The commit the paths are of; `""` for `reads`. */
  readonly commit: string;
  readonly paths: readonly RelativePath[];
  /** Each path's hash at the commit (`atCommit`); only before the command. */
  readonly committed?: readonly (FileHash | null)[];
  readonly hashes: readonly (FileHash | null)[];
  /**
   * Row 018-107 (B3 option (ii)): each regular file's signature, read with
   * its hash (`EndRead`), by `paths`' index; `null` for any other path. Only
   * when the end read with `ReadSigned`.
   */
  readonly signatures?: readonly (string | null)[];
}

/** A file's blob id (`null`: no file), by its absolute path. */
export type ReadFile = (path: AbsolutePath, format: ObjectFormat) => Promise<FileHash | null>;

/** A file's blob id with its signature (`hashFileSigned`). */
export type ReadSigned = (path: AbsolutePath, format: ObjectFormat) => Promise<EndRead>;

/** What one end's hashing tells its limit (row 018-61), and whether the limit passed. */
export interface Clock {
  /** The hashing of `total` paths begins. */
  begin(total: number): void;
  /** `count` more paths are hashed. */
  hashed(count: number): void;
  readonly over: boolean;
}

/**
 * One end's hashes, or why none: before the command, when the checkout has
 * no commit; after it, when `HEAD` moved during the command, since the part
 * names another commit. Once `clock` is over, no further path is read. With
 * `read` a `{ signed }` reader, the signatures too (`EndHashes.signatures`).
 */
export async function hashEnd(
  work: EndWork,
  read: ReadFile | { readonly signed: ReadSigned },
  clock: Clock,
): Promise<EndHashes | string> {
  if (!("commit" in work)) return readEnds(work, read, clock);
  const { root, format } = work;
  const head = await gitHead(root);
  const signatures = new Map<RelativePath, string | null>();
  const file = (path: RelativePath): Promise<FileHash | null> => {
    const abs = join(root, path) as AbsolutePath;
    if (typeof read === "function") return read(abs, format);
    // Before the command, no signature is needed.
    if (work.commit === null) return hashFile(abs, format);
    return read.signed(abs, format).then((end) => {
      signatures.set(path, end.signature);
      return end.hash;
    });
  };
  if (work.commit === null) {
    if (head === null) return "the checkout has no commit, so no input is certified by its hashes";
    const { paths, at } = await committedInputs(root, head);
    const hashes = await hashAll(root, paths, file, clock);
    return { commit: head, paths, committed: paths.map(at), hashes };
  }
  const { commit } = work;
  if (head !== commit) return `HEAD moved during the command (${commit} to ${head ?? "none"})`;
  const paths = work.reads === undefined ? work.paths : [...work.paths, ...work.reads];
  const hashes = await hashAll(root, paths, file, clock);
  if (typeof read === "function") return { commit, paths, hashes };
  return { commit, paths, hashes, signatures: paths.map((path) => signatures.get(path) ?? null) };
}

/** `work.reads`, each with its signature; a plain reader (a test's) gives none. */
async function readEnds(
  work: {
    readonly root: AbsolutePath;
    readonly format: ObjectFormat;
    readonly reads: readonly RelativePath[];
  },
  read: ReadFile | { readonly signed: ReadSigned },
  clock: Clock,
): Promise<EndHashes> {
  const { root, format, reads } = work;
  const signed: ReadSigned =
    typeof read === "function"
      ? async (path, as) => ({ hash: await read(path, as), signature: null })
      : read.signed;
  clock.begin(reads.length);
  const ends = await mapConcurrent(reads, async (path) => {
    if (clock.over) return { hash: null, signature: null };
    const end = await signed(join(root, path) as AbsolutePath, format);
    clock.hashed(1);
    return end;
  });
  return {
    commit: "",
    paths: reads,
    hashes: ends.map((end) => end.hash),
    signatures: ends.map((end) => end.signature),
  };
}

async function hashAll(
  root: AbsolutePath,
  paths: readonly RelativePath[],
  file: (path: RelativePath) => Promise<FileHash | null>,
  clock: Clock,
): Promise<(FileHash | null)[]> {
  const here = hereOf(root, file);
  clock.begin(paths.length);
  return mapConcurrent(paths, async (path) => {
    if (clock.over) return null;
    const directory = listedDirectory(path);
    // A listing is read like a file, without blocking the limit's timer (`listingHash`'s rule).
    const hash = directory === null ? await here(path) : await listingOf(root, directory);
    clock.hashed(1);
    return hash;
  });
}

/** `listingHash`, read asynchronously. */
async function listingOf(root: AbsolutePath, directory: RelativePath): Promise<FileHash> {
  try {
    return namesHash(await readdir(join(root, directory)));
  } catch {
    return ABSENT_LISTING;
  }
}
