import { readdirSync, readFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import type { AbsolutePath } from "../../core/types/common.js";

/** What every process of one test file recorded, absolute paths (`recorder.cjs`). */
export interface RecordedFile {
  /** Read, stat'ed, loaded or executed. */
  readonly paths: Set<AbsolutePath>;
  /** Listed. */
  readonly listed: Set<AbsolutePath>;
  /** The worktree, if the test can know what an earlier run left beside a made-up name (032-1424). */
  readonly shown: Set<AbsolutePath>;
  /** Listed with `recursive: true`, each in `listed` too (task 001-139). */
  readonly recursive: Set<AbsolutePath>;
  /** Written, created or removed. */
  readonly written: Set<AbsolutePath>;
  /** Of `paths`, what a process the test file started loaded: its entry point and its modules (016 D4). */
  readonly direct: Set<AbsolutePath>;
  readonly modules: Set<AbsolutePath>;
  /** The worktree's `.git`, when more than its presence or kind was asked for (032-787). */
  readonly used: Set<AbsolutePath>;
  /** The first of those looks, a function and a path below the worktree (032-1021). */
  readonly looks: Set<string>;
  /** What `HEAD` said at each of `looks`, `none` without one. */
  readonly heads: Set<string>;
  /** The hash of `.git/config` at each look at it, `none` without one, `other` if not plain. */
  readonly configs: Set<string>;
  /** What the ref file of the checked-out branch said at each look at it, `none` without one. */
  readonly commits: Set<string>;
  /** The first looks at anything in the folder `.git` that no key holds. */
  readonly unheld: Set<string>;
  /** Of `written`, what `mkdtemp` made: no later run finds these names (032-784). */
  readonly temporary: Set<AbsolutePath>;
  /** Of `written`, folders that a `mkdir` of the test's own process made new (032-1308, `madeNew`). */
  made?: Set<AbsolutePath>;
  /**
   * Not there when a load of a folder looked for it (032-886), or an import (032-957). In `paths` only
   * if another read asked for it too, and nobody knows what that one found.
   */
  readonly missed: Set<AbsolutePath>;
  /** A matching read and write in a written directory in a single recording stream. */
  verified?: Set<AbsolutePath>;
  /** Each whole write, and removal, of a file that the test's own process wrote first (032-1196). */
  wrote?: Map<AbsolutePath, OwnWrite[]>;
  /** Modules from outside the worktree, by their real paths (032-880). */
  readonly outside: Set<AbsolutePath>;
}

/** The test's own process had written these bytes by then. */
export interface OwnWrite {
  /** `process.hrtime.bigint()`: the same clock in all processes. */
  readonly at: bigint;
  /** The sha1 of the file, `-` once removed. */
  readonly hash: string;
}

/**
 * Reads every observation file in `dir` and removes it, so the next run reads
 * only its own. Keyed by the test file's absolute path. A partial last line,
 * from a process killed while it wrote, is skipped.
 */
export function takeRecorded(dir: AbsolutePath): Map<AbsolutePath, RecordedFile> {
  const recorded = new Map<AbsolutePath, RecordedFile>();
  // Never order observations from different processes or worker threads.
  const sources = new Map<string, string>();
  const repeated = new Map<string, Set<string>>();
  const lines: Line[] = [];
  let complete = true;
  let names: string[];
  try {
    names = readdirSync(dir).filter((name) => name.endsWith(".ndjson"));
  } catch {
    return recorded;
  }
  for (const name of names) {
    const file = join(dir, name);
    let text: string;
    try {
      text = readFileSync(file, "utf8");
      rmSync(file, { force: true });
    } catch {
      complete = false;
      continue;
    }
    for (const line of text.split("\n")) {
      if (line.trim() === "") continue;
      const value = parseLine(line);
      const test = value === undefined ? undefined : addLine(recorded, value, repeated);
      if (value !== undefined && test !== undefined) lines.push({ name, test, value });
      if (test === undefined) complete = false;
      else sources.set(test, !sources.has(test) || sources.get(test) === name ? name : "");
    }
  }
  for (const [test, entry] of recorded) {
    if (!complete || !sources.get(test)) {
      delete entry.verified;
      delete entry.wrote;
      continue;
    }
    for (const path of repeated.get(test) ?? []) {
      entry.verified?.delete(path);
      entry.wrote?.delete(path);
    }
  }
  // Without a stream nobody can say that the folder was not there.
  if (complete) madeNew(recorded, lines);
  return recorded;
}

/** A line of the stream `name`, for the test file `test`. */
interface Line {
  readonly name: string;
  readonly test: string;
  readonly value: Recorded;
}

/** Every path of `value` and the folders above it, into `into`. */
export function withFolders(into: Set<string>, values: Iterable<unknown>): Set<string> {
  for (const value of values) {
    if (typeof value !== "string") continue;
    for (let at = value; !into.has(at); at = dirname(at)) into.add(at);
  }
  return into;
}

/**
 * Row 032-1308: `made` of each test file, from the `b` of its lines. The process that made a
 * folder says that it had not touched it before. Another process or thread that was there at
 * that time has no order with it: what that one saw or removed can have been there before.
 */
function madeNew(recorded: Map<AbsolutePath, RecordedFile>, lines: readonly Line[]): void {
  const touched = new Map<string, Set<string>>();
  for (const { name, test, value } of lines) {
    if (!Array.isArray(value.b)) continue;
    const others = lines.filter((line) => line.test === test && line.name !== name);
    for (const said of value.b) {
      const [, at, folder] = /^(\d+) (.+)$/s.exec(String(said)) ?? [];
      const entry = recorded.get(test);
      if (folder === undefined || entry === undefined) continue;
      const seen = others.some((line) => {
        // `<pid>-<thread>-<start>-<n>.ndjson` (`outputIn` in `recorder.cjs`)
        const start = Number.parseInt(line.name.split("-")[2] ?? "", 36);
        if (start > Number(at)) return false;
        const key = `${test}\0${line.name}`;
        let paths = touched.get(key);
        if (paths === undefined) {
          paths = new Set();
          for (const { value } of others.filter((other) => other.name === line.name)) {
            for (const each of [value.f, value.l, value.w, value.a]) {
              if (Array.isArray(each)) withFolders(paths, each);
            }
          }
          touched.set(key, paths);
        }
        return paths.has(folder);
      });
      if (!seen) {
        entry.made ??= new Set();
        entry.made.add(folder);
      }
    }
  }
}

/** The entry of `file`, a new empty one if it has none. */
export function recordedFile(
  recorded: Map<AbsolutePath, RecordedFile>,
  file: AbsolutePath,
): RecordedFile {
  let entry = recorded.get(file);
  if (entry === undefined) {
    entry = {
      paths: new Set(),
      listed: new Set(),
      shown: new Set(),
      recursive: new Set(),
      written: new Set(),
      direct: new Set(),
      modules: new Set(),
      used: new Set(),
      looks: new Set(),
      heads: new Set(),
      configs: new Set(),
      commits: new Set(),
      unheld: new Set(),
      temporary: new Set(),
      missed: new Set(),
      outside: new Set(),
    };
    recorded.set(file, entry);
  }
  return entry;
}

/** What a line holds, by kind (`recorder.cjs`). */
type Recorded = Partial<
  Record<
    | ("t" | "f" | "l" | "r" | "w" | "d" | "m" | "g" | "k" | "h")
    | ("c" | "e" | "u" | "n" | "b" | "a" | "o" | "p" | "v" | "y" | "x"),
    unknown
  >
>;

function parseLine(line: string): Recorded | undefined {
  try {
    return JSON.parse(line);
  } catch {
    return;
  }
}

function addLine(
  recorded: Map<AbsolutePath, RecordedFile>,
  value: Recorded,
  repeated: Map<string, Set<string>>,
): string | undefined {
  if (typeof value.t !== "string") return;
  const entry = recordedFile(recorded, value.t);
  if (value.v) {
    entry.verified ??= new Set();
    addAll(entry.verified, value.v);
  }
  for (const said of Array.isArray(value.y) ? value.y : []) {
    const [, at, hash, path] = /^(\d+) (\S+) (.+)$/s.exec(String(said)) ?? [];
    if (at === undefined || hash === undefined || path === undefined) continue;
    entry.wrote ??= new Map();
    entry.wrote.set(path, [...(entry.wrote.get(path) ?? []), { at: BigInt(at), hash }]);
  }
  if (value.x) {
    const paths = repeated.get(value.t) ?? new Set<string>();
    addAll(paths, value.x);
    repeated.set(value.t, paths);
  }
  addAll(entry.paths, value.f);
  addAll(entry.listed, value.l);
  addAll(entry.shown, value.p);
  addAll(entry.recursive, value.r);
  addAll(entry.written, value.w);
  addAll(entry.direct, value.d);
  addAll(entry.modules, value.m);
  addAll(entry.used, value.g);
  addAll(entry.looks, value.k);
  addAll(entry.heads, value.h);
  addAll(entry.configs, value.c);
  addAll(entry.commits, value.e);
  addAll(entry.unheld, value.u);
  addAll(entry.temporary, value.n);
  addAll(entry.missed, value.a);
  addAll(entry.outside, value.o);
  return value.t;
}

function addAll(into: Set<string>, values: unknown): void {
  if (!Array.isArray(values)) return;
  // A virtual module id such as Vite's `\0vite/dynamic-import-helper.js`, joined to a root, is
  // not a file: any fs call on it throws, and it once made every runner call fail.
  for (const value of values)
    if (typeof value === "string" && !value.includes("\0")) into.add(value);
}
