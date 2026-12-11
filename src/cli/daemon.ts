import { startDaemon } from "../core/daemon/daemon.js";
import { daemonLogSink } from "../core/daemon/log-file.js";
import { cgroupUnit, ownSignals, signalNote } from "../core/daemon/signals.js";
import { dropArenaCap } from "../core/env/arena-cap.js";
import { eslintProvider } from "../core/lint/provider/eslint-provider.js";
import { oxlintProvider } from "../core/lint/provider/oxlint/provider.js";
import type { CliIo } from "./main.js";

const USAGE = "usage: squeal daemon <root> [--await-lock <ms>]\n";

/**
 * `squeal daemon <root>`: the daemon of one worktree, in the foreground.
 * Hooks start it detached (spec 001 D10). With `--await-lock <ms>`, the
 * successor a step-down spawns (task 001-130), it waits up to that long for
 * the lock the old daemon holds; without it, a daemon that loses the lock
 * waits only while no daemon is recorded serving (task 001-340,
 * `VACANT_LOCK_WAIT_MS`). It moves out of the root and
 * into its own temp directory however it was started. Logs to stderr; when
 * stderr is the worktree's log file, as a spawned daemon has it (row
 * 021-32), each line carries the UTC time and the pid, and the log is kept
 * within its bound (`daemonLogSink`). Exit code 0 when
 * it stopped normally or another daemon serves the worktree, 1 when it could
 * not serve.
 */
export async function daemonCommand(args: readonly string[], io: CliIo): Promise<number> {
  // Spec 025 D26: glibc read the arena cap at this process's start; nothing it starts inherits it.
  dropArenaCap();
  const [root, ...extra] = args;
  const awaitLockMs = lockWait(extra);
  if (root === undefined || root.startsWith("-") || awaitLockMs === null) {
    io.stderr(USAGE);
    return 2;
  }
  const sink = daemonLogSink(root);
  const log =
    sink === null
      ? (line: string) => io.stderr(`squeal daemon: ${line}\n`)
      : (line: string) => sink(`squeal daemon: ${line}`);
  const script = process.argv[1];
  // Row 011-250: the note names the signal and the unit, read once, at the signal.
  let signalled: string | null = null;
  let stop = (note: string) => {
    signalled = note;
  };
  const restore = ownSignals((signal) => stop(signalNote(signal, cgroupUnit())));
  try {
    const daemon = await startDaemon({
      root,
      log,
      ownsProcess: true,
      // Spec 017 D3, D11: the project's own ESLint and oxlint, each used only while `lint.enabled`
      // holds and `lint.tools` names it (goal 1).
      lintProviders: {
        eslint: (projectRoot) => eslintProvider({ root: projectRoot }),
        oxlint: (projectRoot) => oxlintProvider({ root: projectRoot }),
      },
      // Row 026-37 (#301): the remote machines of removed worktrees are released at each start.
      remotePrune: {},
      ...(awaitLockMs === undefined ? {} : { awaitLockMs }),
      ...testTimings(process.env),
      // Spec 021 D8: Vitest runs in a runner host, this script under this Node and its arguments.
      ...(script === undefined
        ? {}
        : {
            runnerHost: { execPath: process.execPath, execArgv: process.execArgv, cli: script },
          }),
    });
    if ("reason" in daemon) {
      log(daemon.message);
      return daemon.code;
    }
    stop = (note) => void daemon.stop("signal", note);
    // A signal during start stops the daemon as soon as it owns something to shut down.
    if (signalled !== null) stop(signalled);
    const exit = await daemon.exited;
    log(exit.message);
    // Everything is closed; a handle a dependency left open must not keep the process.
    setTimeout(() => process.exit(exit.code), 2_000).unref();
    return exit.code;
  } finally {
    restore();
  }
}

/** No options: `undefined`; `--await-lock <ms>` with a whole number up to an hour: it; else `null`. */
function lockWait(options: readonly string[]): number | undefined | null {
  if (options.length === 0) return undefined;
  const [flag, value, ...rest] = options;
  if (flag !== "--await-lock" || value === undefined || rest.length > 0) return null;
  const ms = Number(value);
  return /^\d+$/.test(value) && ms <= 3_600_000 ? ms : null;
}

/**
 * Row 010-37: test-only overrides of waits that would hold a real-daemon
 * test for a minute, read from the environment the test gives the daemon:
 * `SQUEAL_TEST_HOST_IDLE_MS` replaces `runner.hostIdleMinutes`
 * (`startDaemon`'s `hostIdleMs`), `SQUEAL_TEST_DRAIN_SLOW_WAIT_MS` replaces
 * `DRAIN_SLOW_WAIT_MS`, and `SQUEAL_TEST_SLOW_RECHECK_MS` shortens the slow
 * slot's recheck (`SLOW_RECHECK_MS`, never longer). Each counts only as a
 * positive whole number of milliseconds; unset or any other value leaves the
 * production default.
 */
export function testTimings(env: NodeJS.ProcessEnv): {
  readonly hostIdleMs?: number;
  readonly slowRecheckMs?: number;
  readonly timings?: { readonly drainSlowWaitMs: number };
} {
  const hostIdleMs = positiveMs(env.SQUEAL_TEST_HOST_IDLE_MS);
  const slowRecheckMs = positiveMs(env.SQUEAL_TEST_SLOW_RECHECK_MS);
  const drainSlowWaitMs = positiveMs(env.SQUEAL_TEST_DRAIN_SLOW_WAIT_MS);
  return {
    ...(hostIdleMs === null ? {} : { hostIdleMs }),
    ...(slowRecheckMs === null ? {} : { slowRecheckMs }),
    ...(drainSlowWaitMs === null ? {} : { timings: { drainSlowWaitMs } }),
  };
}

function positiveMs(value: string | undefined): number | null {
  if (value === undefined || !/^\d+$/.test(value)) return null;
  const ms = Number(value);
  return Number.isSafeInteger(ms) && ms > 0 ? ms : null;
}
