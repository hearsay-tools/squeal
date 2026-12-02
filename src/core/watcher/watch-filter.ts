import { existsSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import type { AbsolutePath } from "../types/common.js";
import type { WatchSpec } from "../types/watcher.js";
import { Exclusions } from "./exclusions.js";

/**
 * The spec as chokidar's `ignored` predicate, caching directories known to lack
 * `.git` (row 025-35). Positive answers are never cached so a removed `.git` can
 * never hide a newly created sibling in the same directory read.
 */
export class Filter {
  private exclusions: Exclusions;
  private extra: ReadonlySet<AbsolutePath>;
  private readonly withoutGit = new Set<string>();

  constructor(private spec: WatchSpec) {
    this.exclusions = new Exclusions(spec);
    this.extra = new Set(spec.extraFiles);
  }

  set(spec: WatchSpec): void {
    this.spec = spec;
    this.exclusions = new Exclusions(spec);
    this.extra = new Set(spec.extraFiles);
    this.withoutGit.clear();
  }

  clearNested(): void {
    this.withoutGit.clear();
  }

  readonly ignored = (path: string): boolean =>
    !this.extra.has(path) &&
    (this.exclusions.excludes(path) || inNestedRepo(this.spec.root, path, this.withoutGit));
}

/** True when `path` is named `.git` or lies under a `.git` segment. */
export function isGitPath(path: string): boolean {
  return basename(path) === ".git" || path.includes("/.git/");
}

/**
 * True when a directory above `path`, below `root`, holds a `.git` entry. A
 * `.git` entry is judged by the directories above the one holding it.
 *
 * Only negative answers (no `.git`) are recorded in `withoutGit`; a positive
 * answer is always re-checked against the filesystem.
 */
export function inNestedRepo(root: AbsolutePath, path: string, withoutGit: Set<string>): boolean {
  const holder = basename(path) === ".git" ? dirname(path) : path;
  for (let dir = dirname(holder); dir.startsWith(`${root}/`); dir = dirname(dir)) {
    if (withoutGit.has(dir)) continue;
    if (existsSync(join(dir, ".git"))) return true;
    withoutGit.add(dir);
  }
  return false;
}
