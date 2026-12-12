/*
 * Row 018-108: a caller that asks git about a set of paths passes them as
 * pathspecs while they fit one command line (`fitsPathspecs`), and lists
 * without them past it. Review 0.1.804 B1: either way it keeps git's names
 * by their bytes, before it decodes them. Decoded first, a tracked name
 * holding a byte that is no UTF-8 (`bad-<ff>.txt`) reads as U+FFFD and
 * passes for another file (`bad-�.txt`), so the answer would depend
 * on the count of paths asked. A name is compared as its bytes, the asked
 * path as the UTF-8 bytes the command line would carry; a path no UTF-8
 * holds (a lone surrogate) names no file.
 */

import { COMMAND_LINE_PATH_BYTES, fitsCommandLine } from "./command-line.js";

/**
 * Most paths a caller passes git on one command line as pathspecs, and
 * most of their bytes (`COMMAND_LINE_PATH_BYTES`, row 018-111). Git matches
 * each index entry against each pathspec: on Squeal's tree (32,882 files)
 * one full `ls-files` took 10 ms, 100 pathspecs 25 ms, and 164,410
 * pathspecs, in batches under 200 KB, 14.9 s.
 */
const PATHSPEC_LIMIT = { paths: 100, bytes: COMMAND_LINE_PATH_BYTES } as const;

/** Whether `paths` fit one git command line as pathspecs (`PATHSPEC_LIMIT`). */
export function fitsPathspecs(paths: readonly string[]): boolean {
  return paths.length <= PATHSPEC_LIMIT.paths && fitsCommandLine(paths);
}

/** A string of ASCII only: its bytes are its characters, in UTF-8 and one per byte alike. */
// biome-ignore lint/suspicious/noControlCharactersInRegex: every ASCII character, NUL included.
const ASCII = /^[\x00-\x7f]*$/;

/**
 * `path`'s bytes as git sees them, one character per byte; `null` when no
 * UTF-8 holds it. Names of `byteNames` compare equal to it only when their
 * bytes are equal.
 */
export function byteName(path: string): string | null {
  if (ASCII.test(path)) return path;
  const bytes = Buffer.from(path, "utf8");
  return bytes.toString("utf8") === path ? bytes.toString("latin1") : null;
}

/** The NUL-separated names of git's `out`, each as its bytes (`byteName`). */
export function byteNames(out: Buffer): string[] {
  const names = out.toString("latin1").split("\0");
  if (names.at(-1) === "") names.pop();
  return names;
}

/** A name of `byteNames` decoded, as git's text output reads. */
export function decodedName(name: string): string {
  if (ASCII.test(name)) return name;
  return Buffer.from(name, "latin1").toString("utf8");
}

/**
 * A name of `byteNames` as text when UTF-8 reads its bytes exactly; `null`
 * for a name no UTF-8 reads, which no string path can name without naming
 * another file (review 0.1.806 B1: `bad-<ff>.txt` decoded is `bad-\uFFFD.txt`).
 */
export function textName(name: string): string | null {
  const text = decodedName(name);
  return byteName(text) === name ? text : null;
}

/**
 * The names of `names` that are one of `directories` or lie below one,
 * each a `byteName`, `.` for every name: git's literal pathspec match,
 * by bytes. One look per `/` of each name.
 */
export function namesBelow(names: readonly string[], directories: ReadonlySet<string>): string[] {
  if (directories.has(".")) return [...names];
  return names.filter((name) => {
    if (directories.has(name)) return true;
    for (let at = name.indexOf("/"); at !== -1; at = name.indexOf("/", at + 1)) {
      if (directories.has(name.slice(0, at))) return true;
    }
    return false;
  });
}
