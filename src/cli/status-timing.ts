import { appendFileSync, existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { findWorktreeRoot, resolveCommonDir, worktreeIdFor } from "../core/fs/git-layout.js";
import {
  beginCallTiming,
  type CallTiming,
  callTimingText,
  endCallTiming,
  SLOW_CALL_MS,
} from "../core/status/call-timing.js";
import { storePaths } from "../core/store/paths.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { CliIo } from "./main.js";

/*
 * Row 011-447 (#337): a `squeal status` call slower than `SLOW_CALL_MS`
 * leaves one timing record naming its phases (`CallTiming`): a line in the
 * worktree's CLI log beside the daemon's, `logs/cli-<worktree id>.log`, or
 * under `--json`, one JSON line on stderr, which a caller that reads stdout
 * as JSON keeps apart. A faster call writes none.
 */

/** The worktree's CLI log, beside its daemon's log (`daemonLogFor`). */
export function cliLogFor(commonDir: AbsolutePath, worktreeId: string): AbsolutePath {
  return join(storePaths(commonDir).dir, "logs", `cli-${worktreeId}.log`);
}

/**
 * Runs `squeal status` (`run`) timed, then writes its record when it took
 * longer than `SLOW_CALL_MS`; a synchronous call stays synchronous.
 * `clock`: ms since the process started; the record counts from there at
 * the process entry, else from the call.
 */
export function timedStatus(
  args: readonly string[],
  io: CliIo,
  run: () => number | Promise<number>,
  clock: () => number = () => performance.now(),
): number | Promise<number> {
  // From the process's start only at the process entry (`relaunch`): an in-process caller's
  // call starts when it is called, not when its long-lived process did.
  const origin = io.relaunch === undefined ? clock() : 0;
  beginCallTiming(() => clock() - origin);
  const end = (code: number | undefined) => {
    const timing = endCallTiming();
    if (timing !== null && timing.total > SLOW_CALL_MS) writeRecord(timing, args, io, code);
  };
  let result: number | Promise<number>;
  try {
    result = run();
  } catch (error) {
    end(undefined);
    throw error;
  }
  if (typeof result === "number") {
    end(result);
    return result;
  }
  return result.then(
    (code) => {
      end(code);
      return code;
    },
    (error: unknown) => {
      end(undefined);
      throw error;
    },
  );
}

function writeRecord(
  timing: CallTiming,
  args: readonly string[],
  io: CliIo,
  code: number | undefined,
): void {
  const at = new Date().toISOString();
  const exit = code ?? null;
  if (args.includes("--json")) {
    io.stderr(`${JSON.stringify({ slowStatusCall: { at, args, exit, ...timing } })}\n`);
    return;
  }
  try {
    const root = findWorktreeRoot((io.cwd ?? process.cwd()) as AbsolutePath);
    const commonDir = root === null ? null : resolveCommonDir(root);
    // A worktree with no Squeal store gets none for a log line.
    if (root === null || commonDir === null || !existsSync(storePaths(commonDir).dir)) return;
    const log = cliLogFor(commonDir, worktreeIdFor(root));
    mkdirSync(join(storePaths(commonDir).dir, "logs"), { recursive: true });
    const line =
      `${at} slow status call: ${timing.total} ms (${callTimingText(timing)}), ` +
      `exit ${exit ?? "thrown"}: squeal status ${args.join(" ")}\n`;
    appendFileSync(log, line);
  } catch {
    // The record is a diagnostic: a log that cannot be written never fails the call.
  }
}
