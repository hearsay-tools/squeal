import { readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import type { AbsolutePath } from "../../core/types/common.js";

/** What every process of one test file recorded, absolute paths (`recorder.cjs`). */
export interface RecordedFile {
  /** Read, stat'ed, loaded or executed. */
  readonly paths: Set<AbsolutePath>;
  /** Listed. */
  readonly listed: Set<AbsolutePath>;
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
  /**
   * Not there when a load of a folder looked for it (032-886), or an import (032-957). In `paths` only
   * if another read asked for it too, and nobody knows what that one found.
   */
  readonly missed: Set<AbsolutePath>;
  /** A matching read and write in a written directory in a single recording stream. */
  verified?: Set<AbsolutePath>;
  /** Modules from outside the worktree, by their real paths (032-880). */
  readonly outside: Set<AbsolutePath>;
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
      const test = addLine(recorded, line, repeated);
      if (test === undefined) complete = false;
      else sources.set(test, !sources.has(test) || sources.get(test) === name ? name : "");
    }
  }
  for (const [test, entry] of recorded) {
    if (!complete || !sources.get(test)) delete entry.verified;
    else for (const path of repeated.get(test) ?? []) entry.verified?.delete(path);
  }
  return recorded;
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

function addLine(
  recorded: Map<AbsolutePath, RecordedFile>,
  line: string,
  repeated: Map<string, Set<string>>,
): string | undefined {
  let value: {
    t?: unknown;
    f?: unknown;
    l?: unknown;
    r?: unknown;
    w?: unknown;
    d?: unknown;
    m?: unknown;
    g?: unknown;
    k?: unknown;
    h?: unknown;
    c?: unknown;
    e?: unknown;
    u?: unknown;
    n?: unknown;
    a?: unknown;
    o?: unknown;
    v?: unknown;
    x?: unknown;
  };
  try {
    value = JSON.parse(line);
  } catch {
    return;
  }
  if (typeof value.t !== "string") return;
  const entry = recordedFile(recorded, value.t);
  if (value.v) {
    entry.verified ??= new Set();
    addAll(entry.verified, value.v);
  }
  if (value.x) {
    const paths = repeated.get(value.t) ?? new Set<string>();
    addAll(paths, value.x);
    repeated.set(value.t, paths);
  }
  addAll(entry.paths, value.f);
  addAll(entry.listed, value.l);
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
