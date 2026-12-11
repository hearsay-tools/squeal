import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import {
  copyFileSync,
  cpSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { loadavg } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterAll, afterEach, beforeAll, expect } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { resolveCommonDir, worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { PingResponse } from "../../src/core/types/daemon.js";
import type { DaemonNote } from "../../src/core/types/scheduler.js";
import type { Store } from "../../src/core/types/store.js";
import { worktreeMetaKey } from "../../src/core/types/store.js";
import { TEST_VERSION } from "../fixed-version.js";
import { git } from "../hash/git-repo.js";
import { compileObserved, compilerSources, sharedBuild } from "../helpers/build-inputs.js";
import { CODE_OFF } from "../helpers/policy.js";
import { scratchAt, scratchDir as scratchFolder } from "../helpers/scratch.js";
import { squealArgv } from "../helpers/squeal-bin.js";
import {
  findProcesses,
  isAlive,
  killProcesses,
  liveRunDirectory,
  type Stray,
  TEST_CACHE,
  testBuildDir,
} from "./strays.js";

const repoRoot = resolve(import.meta.dirname, "../..");
const fixture = resolve(repoRoot, "test/fixtures/scheduler/basic");
/** Inside the repository, so fixture copies resolve `vitest` from its `node_modules`. Git-ignored. */
const scratchDir = resolve(repoRoot, "test/fixtures/scheduler/.tmp");

/** Real daemons running real Vitest; a loaded machine needs headroom. */
export const SLOW = { timeout: 180_000 } as const;

/** Timing assertions are skipped on a machine this loaded, like the other timing tests. */
export const LOADED = loadavg()[0] !== undefined && (loadavg()[0] ?? 0) > 8;

export interface BuiltCli {
  /** `dist/cli/index.js` of a fresh build of `src`. */
  readonly cli: string;
  readonly cleanup: () => void;
}

/** The runtime recorder the compiler does not emit (`src/runners/observe/runtime.ts`). */
const OBSERVE_FILES = ["recorder.cjs", "fs.cjs", "preloads.cjs", "spawn.cjs"] as const;

export interface BuildOptions {
  /**
   * Copies the observe recorder beside the compiled `runtime.js`, as the
   * plugin bundles ship it, so runners report what each file read (a
   * warm-up's ignored reads, 001-307). Off by default, as before.
   */
  readonly observe?: boolean;
}

/** The compiler's options for `buildCli`, but `--outDir`. */
const CLI_BUILD = [
  "-p",
  join(repoRoot, "tsconfig.build.json"),
  "--declaration",
  "false",
  "--sourceMap",
  "false",
] as const;

/** What a CLI build depends on beside the files it compiles: options, configs, the compiler. */
function cliRecipe(): string {
  const read = (path: string) => readFileSync(join(repoRoot, path), "utf8");
  return JSON.stringify([
    CLI_BUILD,
    read("tsconfig.json"),
    read("tsconfig.build.json"),
    read("node_modules/tsrs/package.json"),
  ]);
}

/**
 * Builds `src` into a private `dist` so tests spawn the real `squeal` binary.
 * Under `node_modules/`, so the build resolves `vitest` and `chokidar`, with
 * the package manifest beside it for `squeal --version`; in this run's
 * directory there, so the global teardown finds daemons it leaves (`strays.ts`).
 * Compiles with the pinned tsrs in fast mode (spec 010 D13) and stats each
 * file it compiled, so an edit the test's imports do not reach re-keys it
 * (011-141). Row 010-36: compiled once per run and linked into each test
 * file's own directory (`sharedBuild`); every call still stats those files,
 * and compiles again once a file is added to or removed from what
 * `tsconfig.build.json` compiles.
 */
export function buildCli(options: BuildOptions = {}, runDir = liveRunDirectory()): BuiltCli {
  const dir = testBuildDir(expect.getState().testPath, runDir ?? undefined);
  sharedBuild(
    {
      runDir,
      name: "cli",
      recipe: cliRecipe(),
      // A source file added or removed rebuilds, though no kept input changed (review 0.1.629 B2).
      members: () => compilerSources("tsconfig.build.json", repoRoot),
      build: (outdir) => compileObserved([...CLI_BUILD, "--outDir", outdir]),
    },
    join(dir, "dist"),
  );
  // Row 011-425: the version every test process reports, not the root manifest's.
  const manifest = { name: "squeal", version: TEST_VERSION, type: "module" };
  writeFileSync(join(dir, "package.json"), `${JSON.stringify(manifest)}\n`);
  if (options.observe === true) {
    for (const file of OBSERVE_FILES) {
      copyFileSync(
        join(repoRoot, "src/runners/observe", file),
        join(dir, "dist/runners/observe", file),
      );
    }
  }
  return {
    cli: join(dir, "dist/cli/index.js"),
    cleanup: () => rmSync(dir, { recursive: true, force: true }),
  };
}

export interface FixtureRepo {
  readonly root: string;
  readonly commonDir: string;
  readonly worktreeId: string;
  /** `XDG_RUNTIME_DIR` of this test's daemons. */
  readonly runtimeDir: string;
  readonly socketPath: string;
  readonly env: NodeJS.ProcessEnv;
  readonly cleanup: () => void;
}

export interface FixtureOptions {
  /** Extra files, committed with the fixture; absent `squeal.config.json`, `CODE_OFF`. */
  readonly files?: Readonly<Record<string, string>>;
}

/** A committed copy of the scheduler fixture, five test files, plus `files`. */
export function createFixtureRepo(options: FixtureOptions = {}): FixtureRepo {
  mkdirSync(scratchDir, { recursive: true });
  const fixtureDir = scratchAt(join(scratchDir, randomUUID()));
  const main = join(fixtureDir.dir, "main");
  cpSync(fixture, main, { recursive: true });
  renameSync(join(main, "_gitignore"), join(main, ".gitignore"));
  // Row 015-64: the code features default on; a test not about code keeps them off.
  const files = { "squeal.config.json": `${JSON.stringify(CODE_OFF)}\n`, ...options.files };
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(dirname(join(main, path)), { recursive: true });
    writeFileSync(join(main, path), content);
  }
  git(main, ["init", "-q", "-b", "main"]);
  git(main, ["add", "-A"]);
  git(main, ["commit", "-qm", "fixture"]);
  const root = realpathSync(main);
  const worktreeId = worktreeIdFor(root);
  // Short, so the socket path stays far below the 104-byte macOS limit.
  const runtime = scratchFolder("/tmp/sq-");
  const runtimeDir = realpathSync(runtime.dir);
  return {
    root,
    commonDir: realpathSync(join(main, ".git")),
    worktreeId,
    runtimeDir,
    socketPath: socketPathFor(worktreeId, { XDG_RUNTIME_DIR: runtimeDir }),
    env: childEnv(runtimeDir),
    // Each once the processes still writing there have ended (row 011-431).
    cleanup: () => {
      fixtureDir.remove();
      runtime.remove();
    },
  };
}

/**
 * The test's environment without what would leak a test runner, a repository, harness
 * identity or the user's config into a daemon. pnpm's `vitest` shim sets `NODE_PATH`
 * into its store, from which a fixture would resolve Squeal's own Vitest (row 017-11.R1).
 */
export function childEnv(runtimeDir: string): NodeJS.ProcessEnv {
  const env: NodeJS.ProcessEnv = {};
  for (const [name, value] of Object.entries(process.env)) {
    if (/^(VITEST|GIT_)/.test(name) || name === "NODE_OPTIONS" || name === "NODE_PATH") continue;
    // These controller identities select harness-specific CLI wording (017-11.R2).
    if (["CODEX_SESSION_ID", "PI_SESSION_ID", "OPENCODE_SESSION_ID"].includes(name)) continue;
    env[name] = value;
  }
  env.XDG_RUNTIME_DIR = runtimeDir;
  // The user-level config of D11 Capacity: a path in the test's own runtime dir, never the real one.
  env.XDG_CONFIG_HOME = join(runtimeDir, "config");
  // Review 0.1.658 B5: nor the user's remote machine registry, which a CLI daemon prunes at start.
  env.XDG_STATE_HOME = join(runtimeDir, "state");
  return env;
}

export interface SpawnedProcess {
  readonly child: ChildProcess;
  readonly exited: Promise<{ code: number | null; signal: NodeJS.Signals | null }>;
  stdout(): string;
  stderr(): string;
}

/** Runs `squeal <args>` from the build, capturing its output. */
export function spawnCli(
  cli: string,
  args: readonly string[],
  options: { cwd: string; env: NodeJS.ProcessEnv },
): SpawnedProcess {
  const [command, ...prefix] = squealArgv(cli);
  const child = spawn(command, [...prefix, ...args], {
    cwd: options.cwd,
    env: options.env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  let out = "";
  let err = "";
  child.stdout?.setEncoding("utf8").on("data", (chunk: string) => {
    out += chunk;
  });
  child.stderr?.setEncoding("utf8").on("data", (chunk: string) => {
    err += chunk;
  });
  const exited = new Promise<{ code: number | null; signal: NodeJS.Signals | null }>((done) =>
    child.on("exit", (code, signal) => done({ code, signal })),
  );
  return { child, exited, stdout: () => out, stderr: () => err };
}

export function spawnDaemon(cli: string, repo: FixtureRepo): SpawnedProcess {
  return spawnCli(cli, ["daemon", repo.root], { cwd: repo.root, env: repo.env });
}

export function delay(ms: number): Promise<void> {
  return new Promise((done) => setTimeout(done, ms));
}

/** Polls until `check` returns a value other than `undefined`, `null` or `false`. */
export async function waitFor<T>(
  check: () => T | Promise<T>,
  timeoutMs: number,
  what = "condition",
): Promise<NonNullable<Exclude<T, false>>> {
  const started = Date.now();
  for (;;) {
    const value = await check();
    if (value !== undefined && value !== null && value !== false) {
      return value as NonNullable<Exclude<T, false>>;
    }
    if (Date.now() - started > timeoutMs) throw new Error(`${what} not met in ${timeoutMs} ms`);
    await delay(10);
  }
}

/** The ping answer, or `null` when nothing answers within `timeoutMs`. */
export async function ping(socketPath: string, timeoutMs = 100): Promise<PingResponse | null> {
  try {
    const response = await requestDaemon(socketPath, { type: "ping" }, timeoutMs);
    return response.ok && response.type === "ping" ? response : null;
  } catch {
    return null;
  }
}

/**
 * Waits for the daemon to answer with `phase: "ready"`: baseline lookup done,
 * watcher on. When it does not, the error carries what explains it: the
 * daemon's persisted notes, its exit, and the end of its stderr.
 */
export async function waitReady(
  repo: Pick<FixtureRepo, "socketPath" | "commonDir" | "worktreeId">,
  spawned?: SpawnedProcess,
  timeoutMs = 60_000,
): Promise<PingResponse> {
  try {
    return await waitFor(
      async () => {
        const answer = await ping(repo.socketPath, 500);
        return answer?.phase === "ready" ? answer : null;
      },
      timeoutMs,
      "daemon ready",
    );
  } catch (error) {
    throw new Error(`${(error as Error).message}\n${diagnose(repo, spawned)}`);
  }
}

/** Notes, exit and stderr of a daemon, for a failure message. */
export function diagnose(
  repo: Pick<FixtureRepo, "commonDir" | "worktreeId">,
  spawned?: SpawnedProcess,
): string {
  const lines = [`notes: ${JSON.stringify(readNotes(repo))}`];
  if (spawned !== undefined) {
    const { exitCode, signalCode, pid } = spawned.child;
    lines.push(`daemon pid ${pid}: exit code ${exitCode}, signal ${signalCode}`);
    lines.push(`stderr (last 2,000 characters): ${spawned.stderr().slice(-2_000)}`);
  }
  return lines.join("\n");
}

/** Persisted note texts of the worktree, oldest first; a missing or unreadable store reads as a reason. */
export function readNotes(repo: Pick<FixtureRepo, "commonDir" | "worktreeId">): string[] {
  return readNoteRecords(repo).map((n) => n.text);
}

/** A stored note as a test reads it; the reason for a missing or unreadable store has no time. */
export type NoteRecord = Pick<DaemonNote, "text" | "stopped"> & Partial<Pick<DaemonNote, "at">>;

/** Persisted notes of the worktree as stored, oldest first; a missing or unreadable store reads as a reason. */
export function readNoteRecords(repo: Pick<FixtureRepo, "commonDir" | "worktreeId">): NoteRecord[] {
  let store: Store | undefined;
  try {
    const opened = openStore(repo.commonDir, { create: false, busyTimeoutMs: 10_000 });
    if (isStoreOpenFailure(opened)) return [{ text: `(store: ${JSON.stringify(opened)})` }];
    store = opened;
    const raw = store.meta.get(worktreeMetaKey("notes", repo.worktreeId));
    return raw === null ? [] : (JSON.parse(raw) as NoteRecord[]);
  } catch (error) {
    return [{ text: `(store unreadable: ${String(error)})` }];
  } finally {
    store?.close();
  }
}

/** Opens the fixture's store for reading in the test. */
export function openTestStore(repo: FixtureRepo): Store {
  const store = openStore(repo.commonDir, { create: false, busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`store: ${JSON.stringify(store)}`);
  return store;
}

/** Runs `fn` against a freshly opened store and closes it. */
export function withStore<T>(repo: FixtureRepo, fn: (store: Store) => T): T {
  const store = openTestStore(repo);
  try {
    return fn(store);
  } finally {
    store.close();
  }
}

/**
 * Stops a daemon with SIGTERM, or SIGKILL if it does not go within 60 s. A
 * daemon a test paused (SIGSTOP) is resumed, so it can take the SIGTERM.
 */
export async function stopProcess(process: SpawnedProcess): Promise<void> {
  if (process.child.exitCode !== null || process.child.signalCode !== null) return;
  process.child.kill("SIGTERM");
  process.child.kill("SIGCONT");
  const timer = setTimeout(() => process.child.kill("SIGKILL"), 60_000);
  await process.exited;
  clearTimeout(timer);
}

/**
 * Stops every daemon a test build runs for `root`, however it was started,
 * then waits for their runner hosts to leave (`awaitRunnerHosts`).
 */
export async function stopStrays(root: string): Promise<void> {
  const strays = findProcesses(`${TEST_CACHE}/`).filter(
    ({ args }) => args.endsWith(` daemon ${root}`) || args.includes(` daemon ${root} `),
  );
  await killProcesses(strays, 60_000);
  await awaitRunnerHosts(root);
  // Spec 021 D22 (row 021-36): the clone's store process outlives its daemons by its grace.
  const commonDir = commonDirOf(root);
  const stores = findProcesses(`${TEST_CACHE}/`).filter(({ args }) =>
    args.includes(` store-process ${commonDir} `),
  );
  await killProcesses(stores, 10_000);
}

/** The common dir of the repository at `root`, also once `root` is gone: `<root>/.git` then. */
function commonDirOf(root: string): string {
  try {
    return resolveCommonDir(realpathSync(root)) ?? join(root, ".git");
  } catch {
    return join(root, ".git");
  }
}

/** The runner hosts (`squeal runner-host <root>`, spec 021 D6) a test build runs for `root`. */
export function runnerHosts(root: string): Stray[] {
  return findProcesses(`${TEST_CACHE}/`, ` runner-host ${root} `);
}

/*
 * Row 018-37: a daemon a test kills with SIGKILL leaves its runner hosts.
 * Each sees its input end, cancels its run and logs it on the way out:
 * `writeRunLog` makes `.git/squeal/runs/<id>` with a recursive mkdir, so a
 * removal of the fixture meanwhile failed with ENOTEMPTY on `.git/squeal`
 * or the fixture's root, which that mkdir had made again (CI 43102768524,
 * 43102892208, 43124851809). A host leaves within seconds of its input's
 * end, bounded by the run's cancel, `CLOSE_MS` of `serveRunnerHost` and the
 * exit timer of `runnerHostCommand`; on this project's host in 0.2 s.
 */
const HOSTS_LEAVE_MS = 30_000;

/**
 * Waits for the runner hosts of `root`, and what they started, to be gone.
 * What is still there after `graceMs` is killed so the fixture can go, and
 * the teardown then fails naming it: a host that never leaves is a hang to
 * report, not to hide (review 018-37 B1). The first snapshot takes the
 * hosts' children at once, before any of them can be reparented (S1).
 */
export async function awaitRunnerHosts(root: string, graceMs = HOSTS_LEAVE_MS): Promise<void> {
  let left = withDescendants(runnerHosts(root));
  const deadline = Date.now() + graceMs;
  while (left.length > 0 && Date.now() < deadline) {
    await delay(100);
    left = withDescendants(left).filter(({ pid }) => isAlive(pid));
  }
  if (left.length === 0) return;
  const stuck = withDescendants(left);
  await killProcesses(stuck, 5_000);
  throw new Error(
    `runner hosts of ${root} still ran ${graceMs} ms after their daemon ended; killed: ${stuck.map(({ pid, args }) => `${pid} ${args}`).join("; ")}`,
  );
}

/** `processes` and every process they started that still runs, from `ps`. */
function withDescendants(processes: readonly Stray[]): Stray[] {
  if (processes.length === 0) return [];
  const table = execFileSync("ps", ["-A", "-o", "pid=", "-o", "ppid="], { encoding: "utf8" });
  const children = new Map<number, number[]>();
  for (const line of table.split("\n")) {
    const match = /^\s*(\d+)\s+(\d+)/.exec(line);
    if (match === null) continue;
    const parent = Number(match[2]);
    children.set(parent, [...(children.get(parent) ?? []), Number(match[1])]);
  }
  const found = new Map(processes.map((entry) => [entry.pid, entry]));
  const queue = [...found.keys()];
  for (let pid = queue.shift(); pid !== undefined; pid = queue.shift()) {
    for (const child of children.get(pid) ?? []) {
      if (found.has(child)) continue;
      found.set(child, { pid: child, args: "" });
      queue.push(child);
    }
  }
  return [...found.values()];
}

/** One daemon test file's CLI, fixtures and daemons. */
export interface DaemonSuite {
  /** The built `squeal` binary, from `beforeAll`. */
  readonly cli: string;
  /** A fixture repository, removed after the test. */
  fixture(files?: Record<string, string>): FixtureRepo;
  /**
   * A repository the test built itself, treated as `fixture`'s: after the
   * test its daemons, runner hosts and store process are stopped (`stopStrays`),
   * then it is removed. Row 021-47: without it a store process its daemon
   * left could outlive the test file.
   */
  adopt(repo: FixtureRepo): FixtureRepo;
  /** A daemon serving `repo`, stopped after the test. */
  daemon(repo: FixtureRepo): SpawnedProcess;
  /** Runs after the test's daemons stop, last registered first. */
  cleanup(fn: () => void): void;
}

/**
 * Builds the CLI in `beforeAll` and removes it in `afterAll`, the file's one
 * build. Both hooks get `SLOW.timeout`: `tsc` over `src` and the removal of
 * its output each outlasted the 10 s hook default under a loaded full suite,
 * which fails the file (001-360, task 001-385). `build` is for tests of this.
 */
export function suiteCli(options: BuildOptions = {}, build = buildCli): () => BuiltCli {
  let built: BuiltCli | null = null;
  beforeAll(() => {
    built = build(options);
  }, SLOW.timeout);
  afterAll(() => built?.cleanup(), SLOW.timeout);
  return () => {
    if (built === null) throw new Error("suiteCli: the CLI is built in beforeAll");
    return built;
  };
}

/** Builds the CLI once per file; after each test, stops its daemons and then runs its cleanups. */
export function daemonSuite(options: BuildOptions = {}, build = buildCli): DaemonSuite {
  const built = suiteCli(options, build);
  const processes: SpawnedProcess[] = [];
  const roots: string[] = [];
  const cleanups: (() => void)[] = [];
  // Each stop waits for a daemon's shutdown, SIGKILL only after 60 s: past the
  // 10 s hook default under a loaded full suite (task 001-320).
  afterEach(async () => {
    for (const process of processes.splice(0)) await stopProcess(process);
    // Daemons hooks started detached, such as a successor (lessons, defect 29).
    for (const root of roots.splice(0)) await stopStrays(root);
    for (const cleanup of cleanups.splice(0).reverse()) cleanup();
  }, SLOW.timeout);
  const cli = (): string => built().cli;
  const adopt = (repo: FixtureRepo): FixtureRepo => {
    roots.push(repo.root);
    cleanups.push(repo.cleanup);
    return repo;
  };
  return {
    get cli() {
      return cli();
    },
    fixture: (files) => adopt(createFixtureRepo(files === undefined ? {} : { files })),
    adopt,
    daemon(repo) {
      const spawned = spawnDaemon(cli(), repo);
      processes.push(spawned);
      return spawned;
    },
    cleanup(fn) {
      cleanups.push(fn);
    },
  };
}
