import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";
import { createFsHasher, type Hasher } from "../../src/core/hash/hasher.js";
import { statCandidates } from "../../src/core/revision/reconcile.js";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { LIST_WALKS_TABLE, OWN_WALKS_TABLE } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { Policy } from "../../src/core/types/policy.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  type CatchUpSide,
  catchUpSide,
} from "./catch-up-fixture.js";
import { FILES, installGraph, packagesRepo, SRC } from "./stored-packages-fixture.js";

/*
 * Row 025-65 (`research/released-walk-provenance.md`, probes P1 to P5b): a
 * scheduler over the stored-packages fixture whose runner walks from disk.
 * A file's walk reads its source (its `CatchUpFile.imports[0]`):
 * `import "<pkg>";` lines are package imports, `import "./<name>";` lines
 * list `src/<name>.ts`. A race runs inside the awaited closure call: it
 * writes the intermediate bytes, the walk reads them, then the original
 * bytes are written back, so the stat moves and the bytes do not.
 */

/** Other bytes the next walk reads; `after`: a batch for the source once they are restored. */
export type Race = { readonly mid: string; readonly batch?: "after" } | null;

export interface StartOptions {
  readonly files?: readonly CatchUpFile[];
  /** Every check fails. */
  readonly fail?: boolean;
  readonly race?: Race;
  /** The first walk throws. */
  readonly throwFirst?: boolean;
  /** The first walk of this test file throws. */
  readonly throwOn?: string;
  /** `baseline.onStart: "lookup-then-run-missing"`; else lookup-only. */
  readonly runMissing?: boolean;
  /** More policy, over the baseline's. */
  readonly policy?: Partial<Policy>;
  /** The walk returns walk entries (`imports`), as vitest and node:test do. */
  readonly walkEntries?: boolean;
  /** Runs inside each walk, before it reads; `fire` hands the scheduler a batch it awaits later. */
  readonly during?: (testFile: string, side: Started) => Promise<void> | void;
  /** Runs inside each walk, after it read and before it returns. */
  readonly after?: (testFile: string, side: Started) => Promise<void> | void;
  /** The scheduler's hasher, from the one made here. */
  readonly hasher?: (base: Hasher, side: () => Started | undefined) => Hasher;
}

export interface Started {
  readonly side: CatchUpSide;
  /** Every walk so far, by test file path. */
  walked(): string[];
  walks(): number;
  key(path?: string): string | null | undefined;
  current(path?: string): boolean;
  arm(race: Race): void;
  /** Hands the scheduler a watch batch of `paths` now, unawaited, as a watcher would. */
  fire(...paths: string[]): Promise<void>;
  close(): Promise<void>;
  /** `run --all` until `T` is current. */
  run(): Promise<void>;
  /** A watch batch of `paths` (default `SRC`), applied and settled. */
  apply(...paths: string[]): Promise<void>;
}

const sourceOf = (files: readonly CatchUpFile[], path: string): string =>
  files.find((file) => file.path === path)?.imports[0] ?? SRC;

function read(root: string, source: string): { local: string[]; packages: string[] } {
  const text = readFileSync(join(root, source), "utf8");
  return {
    local: [...text.matchAll(/^import "\.\/([^"]+)";$/gm)].map((m) => `src/${m[1]}.ts`),
    packages: [...text.matchAll(/^import "([^."][^"]*)";$/gm)].map((m) => m[1] ?? ""),
  };
}

export async function startSide(
  repo: CatchUpRepo,
  root: string,
  opts: StartOptions = {},
): Promise<Started> {
  const files = opts.files ?? FILES;
  const walked: string[] = [];
  let race: Race = opts.race ?? null;
  let throwNext = opts.throwFirst === true;
  let throwOn = opts.throwOn;
  const pending: Promise<void>[] = [];
  const hasher = createFsHasher(root, "sha1");
  let started: Started | undefined;
  const fire = (...paths: string[]): Promise<void> => {
    const batch = (async () => {
      const candidates = await statCandidates(paths as RelativePath[], hasher);
      await side.scheduler.handleBatch({ trigger: "watch", paths: candidates });
    })();
    pending.push(batch);
    return batch;
  };
  const side: CatchUpSide = catchUpSide(repo, root, {
    files,
    hostSlots: 1,
    policy: {
      baseline: { onStart: opts.runMissing ? "lookup-then-run-missing" : "lookup-only" },
      ...opts.policy,
    },
    ...(opts.hasher === undefined
      ? {}
      : { scheduler: { hasher: opts.hasher(hasher, () => started) } }),
    wrapRunner: (runner) => {
      const env = runner.environment.bind(runner);
      runner.environment = async () =>
        (await env()).map((e) => ({ ...e, packages: { imports: [], builtins: [] } }));
      runner.closure = async (testFile) => {
        walked.push(testFile.path);
        if (throwNext || throwOn === testFile.path) {
          throwNext = false;
          throwOn = undefined;
          throw new Error("start-touch: the closure fails once");
        }
        if (started !== undefined) await opts.during?.(testFile.path, started);
        const source = sourceOf(files, testFile.path);
        const r = testFile.path === files[0]?.path ? race : null;
        if (r !== null) race = null;
        const original = readFileSync(join(root, source), "utf8");
        if (r !== null) writeFileSync(join(root, source), r.mid);
        const { local, packages } = read(root, source);
        const paths = [testFile.path, source, ...local];
        if (r !== null) {
          writeFileSync(join(root, source), original);
          if (r.batch === "after") void fire(source);
        }
        if (started !== undefined) await opts.after?.(testFile.path, started);
        const entries = opts.walkEntries
          ? paths
              .filter((path) => existsSync(join(root, path)))
              .map((path) => ({
                path,
                sha1: createHash("sha1")
                  .update(readFileSync(join(root, path)))
                  .digest("hex"),
                static: (path === testFile.path ? [source] : path === source ? local : [])
                  .filter((t) => existsSync(join(root, t)))
                  .sort(),
                dynamic: [],
              }))
          : undefined;
        return {
          testFile,
          paths,
          packages: { imports: packages.map((name) => ({ from: "src", name })), builtins: [] },
          ...(entries === undefined ? {} : { imports: entries as never }),
        };
      };
      if (opts.fail) for (const file of files) runner.failing.add(file.path);
      return runner;
    },
  });
  const settle = async () => {
    while (pending.length > 0) await pending.shift();
    await side.quiet();
  };
  const first = files[0]?.path ?? "";
  started = {
    side,
    walked: () => [...walked],
    walks: () => walked.length,
    key: (path = first) =>
      side.store.testFileKeys.list(side.worktreeId).find((k) => k.testFile.path === path)?.key,
    current: (path = first) => side.current(path),
    arm: (r) => {
      race = r;
    },
    fire,
    close: async () => {
      await settle();
      await side.scheduler.close();
      side.stopBeat();
    },
    run: async () => {
      await side.scheduler.requestFullSuite();
      await expect.poll(() => side.current(first)).toBe(true);
      await side.quiet();
    },
    apply: async (...paths) => {
      await fire(...(paths.length === 0 ? [SRC] : paths));
      await settle();
      await settle();
    },
  };
  await side.scheduler.start();
  await settle();
  return started;
}

export interface Seen {
  readonly walks: number;
  readonly key: string | null | undefined;
  readonly current: boolean;
}

/** A start with every check failing, closed again: what it walked, keyed and read current. */
export async function seen(
  repo: CatchUpRepo,
  root: string,
  opts: StartOptions = {},
): Promise<Seen & { side: CatchUpSide }> {
  const s = await startSide(repo, root, { ...opts, fail: true });
  const out = { walks: s.walks(), key: s.key(), current: s.current() };
  await s.close();
  return { ...out, side: s.side };
}

export const BOTH = 'import "ext";\nimport "ext2";\n';
export const EXT_ONLY = 'import "ext";\n';

/** Main ran with `ext` and `ext2` at the first install: the pass at `old`. */
export async function seeded(): Promise<{ repo: CatchUpRepo; old: string | null | undefined }> {
  const repo = packagesRepo();
  installGraph(repo.main);
  writeFileSync(join(repo.main, SRC), BOTH);
  const first = await startSide(repo, repo.main);
  await first.run();
  const old = first.key();
  await first.close();
  return { repo, old };
}

/** Deletes every row of `table`: the control start's store without that proof. */
export function drop(side: CatchUpSide, table: string): void {
  connectionOf(side.store).run(`DELETE FROM ${table}`);
}

/** Rewrites `path` with the bytes it has: its stat moves, its content does not. */
export function touchSame(root: string, path: string): void {
  const bytes = readFileSync(join(root, path));
  writeFileSync(join(root, path), bytes);
}

/** The stored records of one test file, by kind: what a start that found its list touched deletes. */
export interface Records {
  readonly lists: number;
  readonly packages: number;
  readonly listWalks: number;
  readonly ownWalks: number;
}

/** `path`'s stored list, package view, recorded walk and own walks (any worktree), counted. */
export function recordsOf(side: CatchUpSide, path: string): Records {
  const conn = connectionOf(side.store);
  const count = (table: string) => {
    const exists = conn.get(
      "SELECT 1 AS found FROM sqlite_master WHERE type = 'table' AND name = ?",
      table,
    );
    if (exists === null) return 0;
    return Number(conn.get(`SELECT COUNT(*) AS n FROM ${table} WHERE path = ?`, path)?.n ?? 0);
  };
  return {
    lists: count("test_files"),
    packages: count(LIST_PACKAGES_TABLE),
    listWalks: count(LIST_WALKS_TABLE),
    ownWalks: count(OWN_WALKS_TABLE),
  };
}

export const NO_RECORDS: Records = { lists: 0, packages: 0, listWalks: 0, ownWalks: 0 };
