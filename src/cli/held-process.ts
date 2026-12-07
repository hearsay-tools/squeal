import { type ChildProcess, spawn } from "node:child_process";
import { constants } from "node:os";

/*
 * Spec 030 D1.4 (row 030-04): how `squeal hold` and `squeal exec` run their
 * command's process: inherited stdio, SIGINT, SIGTERM and SIGHUP passed on,
 * exit codes as a shell gives them; and a wait a signal ends instead of the
 * wrapper.
 */

/** The signals the wrapper passes on to its command. */
export const FORWARDED = ["SIGINT", "SIGTERM", "SIGHUP"] as const;

/** A command that could not start: why, and the shell's code for it. */
export interface NotRun {
  readonly failed: string;
  readonly code: 126 | 127;
}

/**
 * Spawns `program` and passes SIGINT, SIGTERM and SIGHUP on through
 * `forward` (default: to the child); `spawned` hears of it once it runs.
 * Resolves with its exit code, `128 + n` for signal `n`, or why it could
 * not start: 127 when it is not found, 126 otherwise, as a shell exits.
 */
export function runChild(
  program: string,
  args: readonly string[],
  options: Parameters<typeof spawn>[2],
  spawned: (child: ChildProcess) => void,
  forward?: (child: ChildProcess, signal: NodeJS.Signals) => void,
): Promise<number | NotRun> {
  return new Promise((resolve) => {
    let started = false;
    let settled = false;
    const child = spawn(program, args, options);
    const pass = (signal: NodeJS.Signals) =>
      forward === undefined ? child.kill(signal) : forward(child, signal);
    for (const signal of FORWARDED) process.on(signal, pass);
    const done = (result: number | NotRun) => {
      if (settled) return;
      settled = true;
      for (const signal of FORWARDED) process.off(signal, pass);
      resolve(result);
    };
    child.once("spawn", () => {
      started = true;
      spawned(child);
    });
    // After the spawn an error is a failed signal; the exit still decides.
    child.on("error", (error: NodeJS.ErrnoException) => {
      if (started) return;
      const code = error.code === "ENOENT" ? 127 : 126;
      done({ failed: `could not run ${program}: ${error.message}`, code });
    });
    child.once("exit", (code, signal) => done(code ?? signalCode(signal)));
  });
}

/** `128 + n` for signal `n`, as a shell reports it. */
export function signalCode(signal: NodeJS.Signals | null): number {
  return 128 + (signal === null ? 0 : (constants.signals[signal] ?? 0));
}

/**
 * Calls `fn` with a signal that aborts at the first SIGINT, SIGTERM or
 * SIGHUP while it runs, and which signal that was: the wrapper waits, and a
 * signal ends the wait instead of the process.
 */
export async function untilSignal<T>(
  fn: (signal: AbortSignal) => Promise<T>,
): Promise<{ readonly value: T; readonly signal: NodeJS.Signals | null }> {
  const controller = new AbortController();
  let caught: NodeJS.Signals | null = null;
  const on = (signal: NodeJS.Signals) => {
    caught ??= signal;
    controller.abort();
  };
  for (const signal of FORWARDED) process.on(signal, on);
  try {
    const value = await fn(controller.signal);
    return { value, signal: caught };
  } finally {
    for (const signal of FORWARDED) process.off(signal, on);
  }
}
