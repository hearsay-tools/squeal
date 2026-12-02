import { execFile } from "node:child_process";
import { getPriority, setPriority } from "node:os";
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
