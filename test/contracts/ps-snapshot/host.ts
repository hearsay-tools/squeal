import { rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { CliIo } from "../../../src/cli/main.js";
import { type PsCommandOptions, psCommand } from "../../../src/cli/ps.js";
import { listManagedContainers } from "../../../src/core/ps/containers.js";
import type { PsPlaces } from "../../../src/core/ps/model.js";
import { createProcSource } from "../../../src/core/ps/proc.js";
import type { PsSource } from "../../../src/core/ps/source.js";
import { makeHost, withoutLocks } from "../../ps/fixture-stores.js";
import { fakeKill } from "../ps-model/checkouts-cases.js";
import { stringify } from "../ps-model/host.js";
import { readTree } from "../ps-model/tree.js";
import { type Entry, removeTree } from "../ps-source/tree.js";
import { NOW } from "./common.js";
import {
  assertOutsideRepositories,
  collationOf,
  DATED,
  type Line,
  placeheld,
  type Rows,
  settled,
  storeFiles,
  storesOf,
  TABLE_MESSAGE,
  tableFails,
  treeOf,
  withoutMarks,
} from "./host-parts.js";

export { TABLE_MESSAGE };

/*
 * Row 032-23: one `squeal ps` command case. `build` writes a fixture host
 * under a temp directory (`makeHost`: the `/proc` tree of
 * `test/ps/fixture.ts`, repositories, stores written through `openStore`,
 * sockets, pool files, configs) and says how the command runs over it. The
 * runner writes `/proc/locks`, records the tree, then calls `psCommand`
 * with every input injected: the source over the fixture `/proc`, the
 * wait, a fake monotonic clock behind `performance.now`, the epoch clock,
 * the environment, `XDG_CACHE_HOME`, signal 0 and Docker. Inside the wait
 * it applies the case's second-sample change and records it as the tree
 * entries it wrote or changed and the paths it removed. Paths are written
 * with the placeholders of `../ps-model/host.ts`: `$FIXTURE`, `$UID` and
 * `$ID(<root>)`.
 */

export interface Built {
  /** Where `squeal ps` runs: absolute. */
  readonly cwd: string;
  /** The paths under the host whose worktree id (`worktreeIdFor`) may appear, as `$ID(<path>)`. */
  readonly roots: readonly string[];
  /** `/proc/locks` lines of the window's first reading; `null`: no file. */
  readonly locks: readonly string[] | null;
  /** The second reading's; absent: the same as the first. */
  readonly locksAgain?: readonly string[] | null;
  /** `ss -xle`'s output; `null`: `ss` cannot run. */
  readonly ss?: string | null;
  /** Files whose mtime the output shows, relative to the host, with that mtime (epoch ms). */
  readonly mtimes?: Readonly<Record<string, number>>;
  /** The second-sample change, run inside the wait; returns the mtimes of files it wrote that the output shows. */
  readonly during?: () => Readonly<Record<string, number>> | undefined;
  /** `io.env`; default: `HOME`, `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME` and `XDG_STATE_HOME` under the host. */
  readonly env?: Readonly<Record<string, string>>;
  /** `XDG_CACHE_HOME` while the command runs; `null`: unset. Default `<host>/cache`. */
  readonly xdgCacheHome?: string | null;
  readonly now?: number;
  readonly clock?: { readonly start?: number; readonly elapsed?: number; readonly window?: number };
  /** D10: a source without fds, locks or `ss` (`withoutLocks` of `fixture-stores.ts`). */
  readonly withoutLocks?: boolean;
  /** D10: a source that reads no marks, as macOS's. */
  readonly withoutMarks?: boolean;
  /** The source's `processTable` throws `TABLE_MESSAGE`. */
  readonly tableFails?: boolean;
  /** A Docker lister: `docker ps`'s stdout (`null`: Docker fails) and the owner pids alive. */
  readonly containers?: { readonly output: string | null; readonly alive: readonly number[] };
  /** Pids that answer signal 0; any other is `ESRCH`. */
  readonly signals?: readonly number[];
  /** The case lists checkouts: `collation` is recorded. */
  readonly checkouts?: boolean;
}

export interface SnapshotCase {
  readonly name: string;
  readonly argv: readonly string[];
  readonly platform?: "linux" | "darwin" | "win32";
  /** `"other"`: this run's uid plus one, another user's. */
  readonly uid?: "self" | "other";
  readonly build: (base: string, places: PsPlaces) => Built;
}

/** The host's CPUs, never the machine's. */
export const CPUS = 8;

/** The host's PID namespace: `/proc/self/ns/pid` of the fixture tree. */
export const PID_NAMESPACE = "pid:[4026531836]";

/** The fake monotonic clock's start. */
const CLOCK_START = 1_000;

function resolveKeys(text: string, base: string, source: PsSource): string {
  return text
    .replaceAll(/\{key:([^}]+)\}/g, (_, rel: string) => {
      const key = source.fileKey(join(base, rel));
      if (key === null) throw new Error(`no key for ${rel}`);
      return key;
    })
    .replaceAll(/\{ino:([^}]+)\}/g, (_, rel: string) => String(statSync(join(base, rel)).ino));
}

function writeLocksFile(base: string, lines: readonly string[] | null, source: PsSource): void {
  const path = join(base, "proc", "locks");
  if (lines === null) rmSync(path, { force: true });
  else writeFileSync(path, lines.map((l) => `${resolveKeys(l, base, source)}\n`).join(""));
}

/** The default `io.env`: every directory the command reads by the environment, under the host. */
export function envUnder(base: string): Record<string, string> {
  return {
    HOME: join(base, "home"),
    XDG_RUNTIME_DIR: join(base, "run"),
    XDG_CONFIG_HOME: join(base, "home", ".config"),
    XDG_STATE_HOME: join(base, "state"),
  };
}

/** The host as the command sees it: its first-sample tree, stores and source. */
interface Prepared {
  readonly built: Built;
  readonly proc: PsSource;
  readonly source: PsSource;
  readonly tree: Entry[];
  readonly stores: Record<string, Rows>;
  /** The stores' files, which no tree records. */
  readonly skipped: ReadonlySet<string>;
  readonly mtimes: Record<string, number>;
}

function prepare(c: SnapshotCase, base: string, places: PsPlaces): Prepared {
  const built = c.build(base, places);
  const mtimes = { ...built.mtimes };
  for (const [rel, ms] of Object.entries(mtimes))
    utimesSync(join(base, rel), new Date(ms), new Date(ms));
  const ss = built.ss ?? null;
  const proc = createProcSource({
    root: base,
    availableParallelism: () => CPUS,
    run: (command) => (command === "ss" && ss !== null ? resolveKeys(ss, base, proc) : null),
  });
  writeLocksFile(base, built.locks, proc);
  const all = readTree(base);
  const stores = storesOf(base, all);
  const skipped = storeFiles(stores);
  const tree = treeOf(all, skipped);
  for (const e of tree)
    if (e.type === "file" && DATED.test(`/${e.path}`) && !(e.path in mtimes))
      throw new Error(`${c.name}: ${e.path} has no mtime, and the output may show it`);
  let source: PsSource = built.withoutLocks === true ? withoutLocks(proc) : proc;
  if (built.withoutMarks === true) source = withoutMarks(source);
  if (built.tableFails === true) source = tableFails(source);
  return { built, proc, source, tree, stores, skipped, mtimes };
}

interface Second {
  tree: Entry[];
  removed: string[];
  mtimes: Record<string, number>;
  stores: Record<string, Rows>;
}

/** The fake clocks: `performance.now` and the epoch clock of `io.now`. */
interface Clock {
  readonly start: number;
  readonly elapsed: number;
  readonly window: number | null;
}

/**
 * The wait: the case's second-sample change, recorded as the tree entries
 * it wrote or changed, the paths it removed and the stores it changed; the
 * second `/proc/locks` reading; then the monotonic clock moves.
 */
function waitOf(
  base: string,
  p: Prepared,
  clock: { mono: number; readonly window: number | null },
  waits: number[],
  second: Second,
): (ms: number) => Promise<void> {
  const { built } = p;
  const locksAgain = built.locksAgain === undefined ? built.locks : built.locksAgain;
  return async (ms) => {
    waits.push(ms);
    const before = readTree(base);
    const beforeStores = storesOf(base, before);
    const written = built.during?.() ?? {};
    for (const [rel, at] of Object.entries(written))
      utimesSync(join(base, rel), new Date(at), new Date(at));
    writeLocksFile(base, locksAgain, p.proc);
    const after = readTree(base);
    const was = new Map(treeOf(before, p.skipped).map((e) => [e.path, JSON.stringify(e)]));
    const is = treeOf(after, p.skipped);
    second.tree = is.filter((e) => was.get(e.path) !== JSON.stringify(e));
    const kept = new Set(is.map((e) => e.path));
    second.removed = [...was.keys()].filter((path) => !kept.has(path));
    second.mtimes = { ...written };
    for (const [path, rows] of Object.entries(storesOf(base, after)))
      if (JSON.stringify(rows) !== JSON.stringify(beforeStores[path])) second.stores[path] = rows;
    clock.mono += clock.window ?? ms;
  };
}

/** `listManagedContainers` over a fake `docker ps`, recording each argument list. */
function containerOption(
  listed: Built["containers"],
  docker: string[][],
): Pick<PsCommandOptions, "containers"> {
  if (listed === undefined) return {};
  const run = (args: readonly string[]): Promise<string> => {
    docker.push([...args]);
    return listed.output === null
      ? Promise.reject(new Error("spawn docker ENOENT"))
      : Promise.resolve(listed.output);
  };
  return { containers: () => listManagedContainers(run, (pid) => listed.alive.includes(pid)) };
}

/** Runs `psCommand` over the prepared host; its output and what the run recorded. */
async function run(
  c: SnapshotCase,
  base: string,
  places: PsPlaces,
  p: Prepared,
  at: {
    readonly env: Readonly<Record<string, string>>;
    readonly now: number;
    readonly clock: Clock;
  },
) {
  const clock = { mono: at.clock.start, window: at.clock.window };
  let advanced = false;
  performance.now = () => clock.mono;
  const waits: number[] = [];
  const second: Second = { tree: [], removed: [], mtimes: {}, stores: {} };
  const docker: string[][] = [];
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: (text) => {
      stderr += text;
    },
    cwd: p.built.cwd,
    env: at.env,
    now: () => {
      if (!advanced) clock.mono += at.clock.elapsed;
      advanced = true;
      return at.now;
    },
  };
  const self = process.getuid?.() ?? 1000;
  const signalled: number[] = [];
  const restore = fakeKill({ live: [...(p.built.signals ?? [])], eperm: [], other: [] }, signalled);
  try {
    const code = await psCommand(c.argv, io, {
      platform: c.platform ?? "linux",
      sourceFor: (platform) => (platform === "win32" ? null : p.source),
      wait: waitOf(base, p, clock, waits, second),
      tempDir: places.tempDir,
      uid: c.uid === "other" ? self + 1 : self,
      ...containerOption(p.built.containers, docker),
    });
    const output = {
      code,
      stdout,
      stderr,
      waits,
      docker,
      signalled: signalled.sort((a, b) => a - b),
    };
    return { output, second };
  } finally {
    restore();
  }
}

/** The golden line of `c`. */
export async function snapshotLine(c: SnapshotCase): Promise<object> {
  const host = makeHost();
  const base = host.base;
  assertOutsideRepositories(base);
  const savedXdg = process.env.XDG_CACHE_HOME;
  const realNow = performance.now;
  try {
    const p = prepare(c, base, host.places);
    const { built } = p;
    const env = built.env ?? envUnder(base);
    const xdg = built.xdgCacheHome === undefined ? join(base, "cache") : built.xdgCacheHome;
    if (xdg === null) delete process.env.XDG_CACHE_HOME;
    else process.env.XDG_CACHE_HOME = xdg;
    const now = built.now ?? NOW;
    const clock: Clock = {
      start: built.clock?.start ?? CLOCK_START,
      elapsed: built.clock?.elapsed ?? 0,
      window: built.clock?.window ?? null,
    };
    const { output, second } = await run(c, base, host.places, p, { env, now, clock });
    const input = {
      argv: c.argv,
      platform: c.platform ?? "linux",
      cwd: built.cwd,
      env,
      xdgCacheHome: xdg,
      uid: c.uid ?? "self",
      tempDir: host.places.tempDir,
      now,
      clock,
      tree: p.tree,
      stores: p.stores,
      locks: built.locks,
      locksAgain: built.locksAgain === undefined ? built.locks : built.locksAgain,
      ss: built.ss ?? null,
      mtimes: p.mtimes,
      second,
      withoutLocks: built.withoutLocks === true,
      withoutMarks: built.withoutMarks === true,
      tableFails: built.tableFails === true,
      containers: built.containers ?? null,
      signals: [...(built.signals ?? [])],
      pidNamespace: PID_NAMESPACE,
      collation: built.checkouts === true ? collationOf(base, p.tree) : [],
    };
    const line = stringify({ name: c.name, input, output });
    return settled(JSON.parse(placeheld(line, base, built.roots)) as Line);
  } finally {
    performance.now = realNow;
    if (savedXdg === undefined) delete process.env.XDG_CACHE_HOME;
    else process.env.XDG_CACHE_HOME = savedXdg;
    removeTree(base);
  }
}
