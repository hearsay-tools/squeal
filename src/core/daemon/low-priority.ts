import { execFile, spawnSync } from "node:child_process";
import { accessSync, constants } from "node:fs";
import { getPriority, setPriority } from "node:os";
import { delimiter, join } from "node:path";
import type { CheckPriority } from "../types/check-groups.js";
import { isSlowLane } from "../types/runner.js";

/**
 * Default niceness for test processes and runner hosts (001 D11 Capacity,
 * Priority, row 025-46), matching the `runner.nice` default.
 */
export const TEST_NICE = 10;

/** Minimum allowed value of `runner.nice` (`0`: leave priorities alone). */
export const MIN_TEST_NICE = 0;

/** Maximum allowed value of `runner.nice` (POSIX maximum niceness). */
export const MAX_TEST_NICE = 19;

/** `ionice` arguments for idle I/O scheduling class (`ionice -c 3`, Linux only). */
export const IDLE_IO_ARGS = ["-c", "3"] as const;

/**
 * The configured default niceness for `lowerProcess` in this process, set once
 * at daemon or runner-host start from `runner.nice` (row 025-46).
 */
let configuredNice = TEST_NICE;

/** Returns this process's default niceness for `lowerProcess`. */
export function testNice(): number {
  return configuredNice;
}

/** Sets this process's default niceness for `lowerProcess` (0 to 19; 0 disables lowering). */
export function setTestNice(nice: number): void {
  configuredNice = nice;
}

/**
 * The priority of a run in `lane` (spec 019 D3, row 019-12): the one it
 * names, else `"low"` in a slow lane, as before groups (spec 004 D2), and
 * `"normal"` in any other.
 */
export function runPriority(named: CheckPriority | undefined, lane: string): CheckPriority {
  return named ?? (isSlowLane(lane) ? "low" : "normal");
}

/** True when a run's effective priority is `"low"` (idle I/O on Linux). */
export function isLowRun(options: {
  readonly priority?: CheckPriority;
  readonly lane?: string;
}): boolean {
  return runPriority(options.priority, options.lane ?? "") === "low";
}

/**
 * Sets `pid` to `nice` where it lowers; `0` leaves priorities alone without
 * calling `getPriority` or `setPriority`, so a lowered daemon never raises a
 * child's priority (row 025-46). A process already at or above `nice`, gone,
 * or not ours is skipped.
 */
export function lowerProcess(pid: number, nice: number = configuredNice): void {
  if (nice <= 0) return;
  try {
    if (getPriority(pid) < nice) setPriority(pid, nice);
  } catch {
    // Gone, or not permitted.
  }
}

/**
 * Reads `pid`'s I/O scheduling class from `ionice -p <pid>` on Linux; returns
 * `null` off Linux or when `ionice` is missing or fails.
 */
export function readIoClass(
  pid: number,
  platform: NodeJS.Platform = process.platform,
): Promise<string | null> {
  if (platform !== "linux") return Promise.resolve(null);
  return new Promise((resolve) => {
    execFile("ionice", ["-p", String(pid)], { encoding: "utf8" }, (error, stdout) => {
      resolve(error === null ? stdout.trim() : null);
    }).unref();
  });
}

/**
 * Converts `ionice -p <pid>` output into arguments that restore that class.
 * Returns `null` when the process is already `"idle"` (no change needed).
 */
export function ioClassRestoreArgs(reading: string | null): readonly string[] | null {
  if (reading === "idle") return null;
  if (reading === null) return ["-c", "0"];
  const match = /^(none|realtime|best-effort):\s*prio\s+(\d+)$/.exec(reading);
  const kind = match?.[1];
  const prio = match?.[2];
  if (kind === undefined || prio === undefined) return ["-c", "0"];
  if (kind === "none") return ["-c", "0"];
  if (kind === "realtime") return ["-c", "1", "-n", prio];
  return ["-c", "2", "-n", prio];
}

/**
 * Runs `ionice <...args> -p <pid>` on Linux and resolves with whether it
 * succeeded (`false` off Linux, or when `ionice` is missing or not permitted).
 */
export function setIoClass(
  pid: number,
  args: readonly string[],
  platform: NodeJS.Platform = process.platform,
): Promise<boolean> {
  if (platform !== "linux") return Promise.resolve(false);
  return new Promise((resolve) => {
    execFile("ionice", [...args, "-p", String(pid)], (error) => {
      resolve(error === null);
    }).unref();
  });
}

/** Cached path to `ionice` once probed; `undefined` before the first probe. */
let cachedIonice: string | null | undefined;

/** Finds an executable `ionice` on `pathEnv` (or standard POSIX directories when unset). */
function findIoniceExecutable(pathEnv: string | undefined): string | null {
  const dirs =
    pathEnv === undefined
      ? ["/usr/bin", "/bin"]
      : pathEnv.split(delimiter).filter((dir) => dir.length > 0);
  for (const dir of dirs) {
    const candidate = join(dir, "ionice");
    try {
      accessSync(candidate, constants.X_OK);
      return candidate;
    } catch {
      // Try next PATH directory.
    }
  }
  return null;
}

/**
 * Probes once per process on Linux whether `ionice -c 3 --` is present and
 * permitted on this host (row 025-46). Called at runner-host start and cached
 * for every subsequent process-runner spawn.
 */
export function probeIdleIo(
  platform: NodeJS.Platform = process.platform,
  pathEnv: string | undefined = process.env.PATH,
): string | null {
  if (platform !== "linux") {
    cachedIonice = null;
    return null;
  }
  const bin = findIoniceExecutable(pathEnv);
  if (bin === null) {
    cachedIonice = null;
    return null;
  }
  const probe = spawnSync(bin, ["-c", "3", "--", "true"], { stdio: "ignore" });
  cachedIonice = probe.status === 0 ? bin : null;
  return cachedIonice;
}

/** Returns the cached `ionice` binary if `ionice -c 3 --` works here, probing once if needed. */
export function idleIoCommand(): string | null {
  if (cachedIonice === undefined) return probeIdleIo();
  return cachedIonice;
}

/** Resolved command and arguments for spawning a child optionally wrapped in `ionice -c 3 --`. */
export interface IdleIoSpawnSpec {
  readonly command: string;
  readonly args: readonly string[];
  readonly wrapped: boolean;
}

/**
 * Wraps `command` + `args` in `ionice -c 3 --` when `idleIo` holds and
 * `ioniceBin` is available; otherwise returns `command` and `args` unchanged
 * so runs proceed where `ionice` is missing or refused (row 025-46).
 */
export function idleIoSpawnSpec(
  command: string,
  args: readonly string[],
  idleIo: boolean,
  ioniceBin: string | null = idleIo ? idleIoCommand() : null,
): IdleIoSpawnSpec {
  if (!idleIo || ioniceBin === null) return { command, args, wrapped: false };
  return { command: ioniceBin, args: ["-c", "3", "--", command, ...args], wrapped: true };
}
