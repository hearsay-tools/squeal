import { createHash } from "node:crypto";
import { readdirSync, readFileSync, type Stats, statSync } from "node:fs";
import { join } from "node:path";
import { compare } from "../../core/fs/compare.js";
import { blobHash } from "../../core/hash/blob.js";
import { RACY_WINDOW_MS } from "../../core/hash/stat-cache.js";
import type { AbsolutePath } from "../../core/types/common.js";

/*
 * Row 032-1360: what a configuration found at a path as it was loaded, and
 * whether it would find the same now. Who wrote a file meanwhile (the
 * configuration, a process that it started, somebody in an editor) says
 * nothing. A load is true as long as what it found is what is there.
 */

/** The bytes of a file, whether something is there, the names in a folder, with all below. */
export type Kind = "bytes" | "there" | "names" | "all";

/** What one call found: a file's blob id, the names in a folder, `null` for nothing at all. */
type Found = string | readonly string[] | null;
/** Something, and no bytes of it. */
const THERE = "there";
const NOTHING = "nothing";

/** One call, or more of one caller: the last one's answer. */
export class Look {
  #found: Found;
  /** The file's stat with that answer, and when: an equal one later needs no second read. */
  #stat: Stats | undefined;
  #at: number;

  constructor(
    readonly file: AbsolutePath,
    readonly kind: Kind,
    /** Who asked (`Caller.from`). */
    readonly from: string,
    /** A module did that Node keeps: it asks nothing again in this process. */
    readonly kept: boolean,
  ) {
    // Taken before the call itself: what changes between the two differs later.
    this.#at = Date.now();
    this.#stat = statOf(file) ?? undefined;
    this.#found = this.#now();
  }

  /** Whether the same call would find the same. `made`: names of a folder that do not count. */
  holds(made: ReadonlySet<AbsolutePath> = new Set()): boolean {
    if (this.kind === "names" || this.kind === "all") {
      const counts = (names: Found) => wordOf(names, this.file, this.kind, made);
      const now = counts(this.#now());
      if (now !== counts(this.#found)) return false;
      this.#found = now;
      return true;
    }
    const before = this.#stat;
    const at = Date.now();
    const stat = statOf(this.file) ?? undefined;
    if (this.kind === "bytes" && before !== undefined && stat !== undefined) {
      const same = (["mtimeMs", "ctimeMs", "size", "ino", "dev"] as const).every(
        (key) => before[key] === stat[key],
      );
      if (same && this.#at - before.ctimeMs >= RACY_WINDOW_MS) return true;
    }
    if (this.#now() !== this.#found) return false;
    this.#stat = stat;
    this.#at = at;
    return true;
  }

  /** What it found, in a word. */
  read(made: ReadonlySet<AbsolutePath>): string {
    return wordOf(this.#found, this.file, this.kind, made);
  }

  /** And what it would find now. */
  left(made: ReadonlySet<AbsolutePath>): string {
    return wordOf(this.#now(), this.file, this.kind, made);
  }

  /** When the file that it read had last changed, by its stat. */
  get changed(): number | undefined {
    return this.#stat?.ctimeMs;
  }

  /** The blob id that it read, `null` where nothing was. `undefined`: it did not ask for bytes. */
  get blob(): string | null | undefined {
    if (this.#found === null || this.#found === NOTHING) return null;
    const bytes = this.kind === "bytes" && this.#found !== THERE;
    return bytes ? (this.#found as string) : undefined;
  }

  #now(): Found {
    if (this.kind === "names" || this.kind === "all") return namesIn(this.file, this.kind);
    const stat = statOf(this.file);
    if (stat === undefined) return null;
    if (this.kind === "there" || !stat?.isFile()) return THERE;
    try {
      return blobHash(readFileSync(this.file), "sha1");
    } catch {
      // Not ours to read, or gone at this moment.
      return statOf(this.file) === undefined ? null : THERE;
    }
  }
}

function wordOf(
  found: Found,
  file: AbsolutePath,
  kind: Kind,
  made: ReadonlySet<AbsolutePath>,
): string {
  if (found === null) return NOTHING;
  return typeof found === "string" ? found : digest(file, found, kind === "all", made);
}

/** `null`: nobody can tell, as behind a link that leads to itself. */
export function statOf(file: AbsolutePath): Stats | undefined | null {
  try {
    return statSync(file, { throwIfNoEntry: false });
  } catch {
    return null;
  }
}

function namesIn(dir: AbsolutePath, kind: "names" | "all"): readonly string[] | null {
  try {
    return readdirSync(dir, { recursive: kind === "all" }) as string[];
  } catch {
    return null; // gone, or no folder
  }
}

/** Vite's copy of a configuration: a new one each time, in `node_modules` or beside the original. */
export const COPY = /[\\/]\.vite-temp[\\/]|\.timestamp-\d+-[\da-f]+\.m?js$/;

/** Of the names of a folder, `all` with everything below, without `made`. */
function digest(
  dir: AbsolutePath,
  names: readonly string[],
  all: boolean,
  made: ReadonlySet<AbsolutePath>,
): string {
  const counted = names.filter(
    (name) =>
      !/(?:^|[\\/])(?:node_modules|\.git)(?:[\\/]|$)/.test(name) &&
      !COPY.test(`/${name}`) &&
      !made.has(join(dir, name) as AbsolutePath),
  );
  const hash = createHash("sha1").update(counted.sort(compare).join("\0")).digest("hex");
  return all ? `all ${hash}` : hash;
}

/** The names in a folder now, without `made`. `null`: it is no folder. */
export function folderNow(
  dir: AbsolutePath,
  all: boolean,
  made: ReadonlySet<AbsolutePath>,
): string | null {
  const names = namesIn(dir, all ? "all" : "names");
  return names === null ? null : digest(dir, names, all, made);
}
