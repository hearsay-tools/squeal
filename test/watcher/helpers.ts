import { execFileSync } from "node:child_process";
import {
  cpSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type {
  CandidateBatch,
  FileStat,
  WatcherBackend,
  WatchListener,
  WatchSpec,
  WatchSubscription,
} from "../../src/core/types/watcher.js";

const FIXTURES = fileURLToPath(new URL("../fixtures/watcher/", import.meta.url));

export function git(cwd: string, ...args: string[]): string {
  return execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
}

/** Copies a fixture into a fresh temp dir and commits it. Returns the realpath of the root. */
export function makeRepo(fixture = "basic"): { root: string; cleanup: () => void } {
  const parent = realpathSync(mkdtempSync(join(tmpdir(), "squeal-watcher-")));
  const root = join(parent, "repo");
  cpSync(join(FIXTURES, fixture), root, { recursive: true });
  renameSync(join(root, "_gitignore"), join(root, ".gitignore"));
  git(root, "init", "-q", "-b", "main");
  git(root, "config", "user.email", "squeal@example.com");
  git(root, "config", "user.name", "Squeal Test");
  git(root, "config", "commit.gpgsign", "false");
  // A test that commits thousands of files starts git's detached auto-gc, which can still write
  // `.git/objects` while `cleanup` removes the tree (ENOTEMPTY): a fast watcher ends the test first.
  git(root, "config", "gc.auto", "0");
  git(root, "add", ".");
  git(root, "commit", "-q", "-m", "fixture");
  return { root, cleanup: () => rmSync(parent, { recursive: true, force: true }) };
}

export function delay(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** Polls until `check` returns true or the timeout passes. */
export async function waitFor(check: () => boolean, timeoutMs = 5_000): Promise<void> {
  const start = Date.now();
  while (!check()) {
    if (Date.now() - start > timeoutMs) throw new Error(`condition not met in ${timeoutMs} ms`);
    await delay(20);
  }
}

export class BatchLog {
  readonly batches: CandidateBatch[] = [];
  readonly push = (batch: CandidateBatch): void => {
    this.batches.push(batch);
  };
  paths(): string[] {
    return this.batches.flatMap((b) => b.paths.map((p) => p.path));
  }
  has(path: string): boolean {
    return this.paths().includes(path);
  }
  find(path: string) {
    for (let i = this.batches.length - 1; i >= 0; i--) {
      const hit = this.batches[i]?.paths.find((p) => p.path === path);
      if (hit) return { batch: this.batches[i] as CandidateBatch, candidate: hit };
    }
    return undefined;
  }
  watchPaths(fromIndex = 0): string[] {
    return this.batches
      .slice(fromIndex)
      .filter((b) => b.trigger === "watch")
      .flatMap((b) => b.paths.map((p) => p.path));
  }
  hasWatch(path: string, fromIndex = 0): boolean {
    return this.watchPaths(fromIndex).includes(path);
  }
  findWatch(path: string, fromIndex = 0) {
    for (let i = this.batches.length - 1; i >= fromIndex; i--) {
      const batch = this.batches[i];
      if (batch?.trigger !== "watch") continue;
      const hit = batch.paths.find((p) => p.path === path);
      if (hit) return { batch, candidate: hit };
    }
    return undefined;
  }
  clear(): void {
    this.batches.length = 0;
  }
}

/** Wraps a backend so tests can drop hints, the way a lost inotify event would. */
export class PausableBackend implements WatcherBackend {
  readonly name;
  paused = false;
  private listener: WatchListener | null = null;

  constructor(private readonly inner: WatcherBackend) {
    this.name = inner.name;
  }

  watch(spec: WatchSpec, listener: WatchListener): Promise<WatchSubscription> {
    this.listener = listener;
    return this.inner.watch(spec, {
      onHints: (hints) => {
        if (!this.paused) listener.onHints(hints);
      },
      onDropped: (reason) => listener.onDropped(reason),
      onError: (error) => listener.onError(error),
    });
  }

  /** Simulates a dropped-events signal from the backend. */
  signalDropped(reason: string): void {
    this.listener?.onDropped(reason);
  }

  /** Simulates a backend error, such as a watch the system refused. */
  signalError(error: Error): void {
    this.listener?.onError(error);
  }
}

/** Reads the `FileStat` shape `candidates.ts` produces for an existing file or symlink. */
export function readFileStat(abs: string): FileStat {
  const s = lstatSync(abs);
  return { mtimeMs: s.mtimeMs, ctimeMs: s.ctimeMs, size: s.size, inode: s.ino };
}

/** Creates `count` synthetic files under `src/d<n>/f<m>.ts` and returns their relative paths. */
export function populateFiles(root: string, count: number, perDir = 100): string[] {
  const paths: string[] = [];
  for (let i = 0; i < count; i++) {
    const dir = Math.floor(i / perDir);
    const file = i % perDir;
    if (file === 0) mkdirSync(join(root, "src", `d${dir}`), { recursive: true });
    const rel = `src/d${dir}/f${file}.ts`;
    writeFileSync(join(root, rel), `export const v = ${i};\n`);
    paths.push(rel);
  }
  return paths;
}
