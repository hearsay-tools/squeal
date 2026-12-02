import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process";
import { accessSync, constants } from "node:fs";
import { getPriority } from "node:os";
import { delimiter, join } from "node:path";
import type { Readable } from "node:stream";
import { takeWorkersCeiling } from "../../runners/vitest/width.js";
import { lowerProcess, TEST_NICE } from "../daemon/low-priority.js";
import type { AbsolutePath } from "../types/common.js";
import type { HostRunner } from "./protocol.js";

/*
 * Spec 021 D8 (row 021-11) and spec 025 Wave 13 (row 025-46): a local runner
 * host is a child of the daemon, `node <cli> runner-host <root> --runner <name>`,
 * started at the daemon's configured `runner.nice` (default 10) from its first
 * instruction via `nice -n <delta>` on Linux and macOS, so every V8/libuv thread
 * of the host and every Vitest fork and thread inherits it with no periodic walk.
 * When `nice` is missing from `PATH` or on Windows, the host spawns directly and
 * falls back to `lowerProcess` on its main thread. `runner.nice: 0` leaves
 * priorities untouched (no `nice` wrapper, no `setPriority` call). It stays in
 * the daemon's process group, carries no mark (`stopMarked` would stop it), and
 * exits when its input ends. Its environment is the daemon's without the
 * user's `VITEST_MAX_WORKERS`, which no Vitest the host starts reads: the
 * host's adapter caps each width at it instead (row 011-442,
 * `takeWorkersCeiling`).
 */

/**
 * How the daemon starts a runner host: its own Node, the arguments Node
 * runs it with and the `squeal` CLI script, so a host runs as the daemon
 * does. A daemon from the sources needs its loader (`--import tsx`) in the
 * host too (review 0.1.434 B6); a bundle's is none.
 */
export interface RunnerHostLaunch {
  readonly execPath: string;
  /** Node's own arguments before the script: `process.execArgv`. */
  readonly execArgv: readonly string[];
  readonly cli: string;
  /**
   * The niceness (0 to 19) the host starts at, read from `runner.nice` at
   * daemon start (row 025-46). Absent defaults to `TEST_NICE` (10); `0` leaves
   * priorities alone.
   */
  readonly nice?: number;
}

/** Resolved command and arguments for starting a local runner host. */
export interface HostSpawnSpec {
  readonly command: string;
  readonly args: readonly string[];
  /**
   * Niceness to apply via `lowerProcess` after `spawn` when `nice(1)` was not
   * used (Windows, or `nice` missing from `PATH`). `0` means no lowering.
   */
  readonly fallbackNice: number;
}

/** Platform seams for {@link runnerHostSpawnSpec}, injectable in unit tests. */
export interface HostSpawnPlatform {
  readonly platform?: NodeJS.Platform;
  readonly currentNice?: () => number;
  readonly findNice?: (pathEnv: string | undefined) => string | null;
}

/** The daemon's end of one host's stdio. */
export interface HostChannel {
  /** The host's process; `null` when the start failed. */
  readonly pid: number | null;
  /** Writes one protocol line to the host's input. */
  write(line: string): void;
  /** The host's output: protocol lines and nothing else of worth. */
  readonly output: Readable;
  /** Resolves once the host ended, with how: `code 1`, `signal SIGKILL`, or the start's error. */
  readonly ended: Promise<string>;
  /** Ends the host's input: it stops its runs and exits. */
  endInput(): void;
  /** Ends the host at once. */
  kill(): void;
  /** The end of what the host wrote to its stderr, for an error's text. */
  stderrTail(): string;
}

/** What `stderrTail` keeps. */
const TAIL = 2_000;
/** After the exit, how long the output may still deliver what the host wrote before it. */
const DRAIN_MS = 200;

/**
 * Finds an executable `nice` on `pathEnv` (or standard POSIX directories when
 * `pathEnv` is undefined). Returns `null` when `nice` is not available.
 */
export function findNiceExecutable(pathEnv: string | undefined): string | null {
  const dirs =
    pathEnv === undefined
      ? ["/usr/bin", "/bin"]
      : pathEnv.split(delimiter).filter((dir) => dir.length > 0);
  for (const dir of dirs) {
    const candidate = join(dir, "nice");
    try {
      accessSync(candidate, constants.X_OK);
      return candidate;
    } catch {
      // Try the next PATH directory.
    }
  }
  return null;
}

/**
 * Computes how `spawnRunnerHost` launches `squeal runner-host` at the
 * configured `runner.nice` (row 025-46):
 * - `nice === 0`: direct spawn, never reads or changes priority.
 * - parent already at or above `nice`: direct spawn, never raises priority.
 * - Linux and macOS (`darwin`): `nice -n <delta> <execPath> ...` so every
 *   thread of the host inherits the niceness from its first instruction.
 * - Missing `nice` on `PATH` or other platforms (Windows): direct spawn with
 *   `fallbackNice` so the host still starts and lowers its main thread.
 */
export function runnerHostSpawnSpec(
  launch: RunnerHostLaunch,
  root: AbsolutePath,
  runner: HostRunner,
  env: NodeJS.ProcessEnv = process.env,
  ops: HostSpawnPlatform = {},
): HostSpawnSpec {
  // Node 22 warns that node:sqlite is experimental; the warning would land in
  // the host's stderr tail and so in its exit note, as other launches silence it.
  const quiet = launch.execArgv.some((arg) => arg.startsWith("--disable-warning"))
    ? []
    : ["--disable-warning=ExperimentalWarning"];
  const targetNice = launch.nice ?? TEST_NICE;
  const niceFlag = targetNice === TEST_NICE ? [] : ["--nice", String(targetNice)];
  const nodeArgs = [
    ...quiet,
    ...launch.execArgv,
    launch.cli,
    "runner-host",
    root,
    "--runner",
    runner,
    ...niceFlag,
  ];
  if (targetNice <= 0) {
    return { command: launch.execPath, args: nodeArgs, fallbackNice: 0 };
  }
  let current: number;
  try {
    current = (ops.currentNice ?? (() => getPriority()))();
  } catch {
    current = 0;
  }
  const delta = targetNice - current;
  if (delta <= 0) {
    return { command: launch.execPath, args: nodeArgs, fallbackNice: 0 };
  }
  const platform = ops.platform ?? process.platform;
  if (platform === "linux" || platform === "darwin") {
    const niceBin = (ops.findNice ?? findNiceExecutable)(env.PATH);
    if (niceBin !== null) {
      return {
        command: niceBin,
        args: ["-n", String(delta), launch.execPath, ...nodeArgs],
        fallbackNice: 0,
      };
    }
  }
  return { command: launch.execPath, args: nodeArgs, fallbackNice: targetNice };
}

/** Starts `squeal runner-host` for `runner` over `root`. */
export function spawnRunnerHost(
  launch: RunnerHostLaunch,
  root: AbsolutePath,
  runner: HostRunner,
  env: NodeJS.ProcessEnv = process.env,
): HostChannel {
  const hostEnv = { ...env };
  takeWorkersCeiling(hostEnv);
  const spec = runnerHostSpawnSpec(launch, root, runner, hostEnv);
  const child = spawn(spec.command, spec.args, { env: hostEnv, stdio: ["pipe", "pipe", "pipe"] });
  if (spec.fallbackNice > 0 && child.pid !== undefined) {
    lowerProcess(child.pid, spec.fallbackNice);
  }
  return channelOf(child);
}

/**
 * The daemon's end of a host process started with three pipes: a local host,
 * or the user's `ssh` running one on a remote (spec 021 D9, row 021-13).
 */
export function channelOf(child: ChildProcessWithoutNullStreams): HostChannel {
  let tail = "";
  child.stderr.setEncoding("utf8").on("data", (chunk: string) => {
    tail = (tail + chunk).slice(-TAIL);
  });
  // A host gone before a write: its exit says so.
  child.stdin.on("error", () => {});
  child.stdout.setEncoding("utf8");
  const drained = new Promise<void>((resolve) => child.stdout.on("close", () => resolve()));
  const ended = new Promise<string>((resolve) => {
    child.on("error", (error) => resolve(`could not start: ${error.message}`));
    child.on("exit", (code, signal) => {
      const how = signal === null ? `code ${code}` : `signal ${signal}`;
      // A grandchild may hold the output open; what the host wrote is read within the bound.
      const bound = new Promise<void>((done) => setTimeout(done, DRAIN_MS).unref());
      void Promise.race([drained, bound]).then(() => resolve(how));
    });
  });
  return {
    pid: child.pid ?? null,
    write: (line) => {
      if (child.stdin.writable) child.stdin.write(line);
    },
    output: child.stdout,
    ended,
    endInput: () => child.stdin.end(),
    kill: () => {
      if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
    },
    stderrTail: () => tail.trim(),
  };
}
