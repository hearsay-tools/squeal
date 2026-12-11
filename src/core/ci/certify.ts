import { closeSync, constants, fstatSync, openSync, readSync } from "node:fs";
import { open } from "node:fs/promises";
import { join } from "node:path";
import { blobHash, hashFile, type ObjectFormat } from "../hash/blob.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { FileHash } from "../types/keys.js";

/*
 * Spec 018 D9, D30, D31 (row 018-107, review 0.1.803 B3, the human's option
 * (ii), 2026-12-11): a hooked read of a regular file opens nothing. It
 * records the file's signature (`lstat`: device, inode, size, modification
 * and change times) and the time of the read (`evidence.cjs`). After the
 * command, `ci record` takes each such path's signature and hash at the end,
 * in its own process: from the second endpoint hashes for a path `HEAD`'s
 * tree holds (D30, signature and bytes through one descriptor), else here.
 * A read is certified, as the end hash, only when its signature equals the
 * end signature and the file was settled at the read: no modification or
 * change within `SETTLED_MS` before it, since a write inside a file time's
 * granularity can leave the signature as it was. Any other read cancels its
 * path (D31 touched), as does a path that is gone, or no regular file, at
 * the end.
 */

/** A read's value that is a signature: `s:<dev>:<ino>:<size>:<mtimeMs>:<ctimeMs>@<time>`. */
export const SIGNATURE = "s:";

/** A file changed this recently may change again with the same signature (coarse file times). */
export const SETTLED_MS = 2000;

/**
 * `ci record`'s `SETTLED_MS` for tests (as `SQUEAL_TEST_NOW_MS`): a test
 * whose fixtures are written just before the command it records gives
 * `-Infinity`, so each read counts as settled; `certify.test.ts` holds the
 * rule itself.
 */
export const SETTLED_VARIABLE = "SQUEAL_TEST_SETTLED_MS";

/** `SETTLED_VARIABLE`'s number in `env`; `undefined` when unset or not a number. */
export function testSettledMs(env: NodeJS.ProcessEnv): number | undefined {
  const given = env[SETTLED_VARIABLE];
  const ms = given === undefined || given.trim() === "" ? Number.NaN : Number(given);
  return Number.isNaN(ms) ? undefined : ms;
}

/** The signature of a file's stat, as the hook writes it (`signatureOf` in `evidence.cjs`). */
export function signatureOf(stat: {
  readonly dev: number;
  readonly ino: number;
  readonly size: number;
  readonly mtimeMs: number;
  readonly ctimeMs: number;
}): string {
  return `${stat.dev}:${stat.ino}:${stat.size}:${stat.mtimeMs}:${stat.ctimeMs}`;
}

/**
 * One path at the command's end: its blob id, and the signature of the
 * regular file those bytes were read from, taken through the same
 * descriptor before and after the read; `null` when it is no regular file
 * or changed while it was read.
 */
export interface EndRead {
  readonly hash: FileHash | null;
  readonly signature: string | null;
}

/**
 * A read's value as evidence: a signature as the end hash when certified,
 * `undefined` when it cancels its path; any other value (a hash, `null`) as
 * it is.
 */
export type Certify = (path: RelativePath, value: FileHash | null) => FileHash | null | undefined;

/** Where `certifyAtEnd` takes the end from. */
export interface EndState {
  readonly root: AbsolutePath;
  readonly format: ObjectFormat;
  /** The second endpoint hashes' reads (D30), by path; a path not in it is read here. */
  readonly ends?: ReadonlyMap<RelativePath, EndRead> | null;
  /** `SETTLED_MS`; tests give another (`SETTLED_VARIABLE`). */
  readonly settledMs?: number;
}

/** Every signature cancels: no end was taken. */
export const NO_END: Certify = (_path, value) => (isSignature(value) ? undefined : value);

/** `Certify` against the end `state`; each path's end is read once. */
export function certifyAtEnd(state: EndState): Certify {
  const settledMs = state.settledMs ?? SETTLED_MS;
  const read = new Map<RelativePath, EndRead | null>();
  const endOf = (path: RelativePath): EndRead | null => {
    const taken = state.ends?.get(path);
    if (taken !== undefined) return taken;
    let end = read.get(path);
    if (end === undefined) {
      end = readEnd(join(state.root, path) as AbsolutePath, state.format);
      read.set(path, end);
    }
    return end;
  };
  return (path, value) => {
    if (!isSignature(value)) return value;
    const at = value.lastIndexOf("@");
    const signature = value.slice(SIGNATURE.length, at);
    const time = Number(value.slice(at + 1));
    const [, , , mtimeMs, ctimeMs] = signature.split(":").map(Number);
    if (at < 0 || mtimeMs === undefined || ctimeMs === undefined) return undefined;
    if (!(time - Math.max(mtimeMs, ctimeMs) > settledMs)) return undefined;
    const end = endOf(path);
    return end?.signature === signature ? end.hash : undefined;
  };
}

function isSignature(value: FileHash | null): value is string {
  return value?.startsWith(SIGNATURE) === true;
}

/** Never follows a link at the last component, never blocks on a FIFO (`hashFile`'s flags). */
const OPEN_FLAGS = constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK;

/** `abs` at the end, in this process; `null` when it is gone, no regular file, or changes while read. */
export function readEnd(abs: AbsolutePath, format: ObjectFormat): EndRead | null {
  let fd: number;
  try {
    fd = openSync(abs, OPEN_FLAGS);
  } catch {
    return null;
  }
  try {
    const before = fstatSync(fd);
    if (!before.isFile()) return null;
    const bytes = Buffer.allocUnsafe(before.size);
    for (let at = 0; at < before.size; ) {
      const n = readSync(fd, bytes, at, before.size - at, at);
      if (n === 0) return null;
      at += n;
    }
    if (readSync(fd, Buffer.alloc(1), 0, 1, before.size) !== 0) return null;
    const signature = signatureOf(before);
    if (signatureOf(fstatSync(fd)) !== signature) return null;
    return { hash: blobHash(bytes, format), signature };
  } catch {
    return null;
  } finally {
    closeSync(fd);
  }
}

/**
 * `hashFile`, and the signature of a regular file through the same
 * descriptor (`EndRead`), for the second endpoint hashes (D30). The hash is
 * `hashFile`'s in every case: a path that does not open as a regular file
 * (a link, none, an error) is left to it, with no signature.
 */
export async function hashFileSigned(path: AbsolutePath, format: ObjectFormat): Promise<EndRead> {
  let handle: Awaited<ReturnType<typeof open>>;
  try {
    handle = await open(path, OPEN_FLAGS);
  } catch {
    return { hash: await hashFile(path, format), signature: null };
  }
  try {
    const before = await handle.stat();
    if (!before.isFile()) return { hash: null, signature: null };
    const hash = blobHash(await handle.readFile(), format);
    const signature = signatureOf(before);
    const same = signatureOf(await handle.stat()) === signature;
    return { hash, signature: same ? signature : null };
  } finally {
    await handle.close();
  }
}
