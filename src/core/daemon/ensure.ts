import { spawn } from "node:child_process";
import { closeSync, existsSync, lstatSync, mkdirSync } from "node:fs";
import { withArenaCap } from "../env/arena-cap.js";
import { isMissing } from "../fs/errors.js";
import { resolveCommonDir, worktreeIdFor } from "../fs/git-layout.js";
import { pathFirst, pinnedNode } from "../node-pin.js";
import { daemonLiveness } from "../presence/heartbeat.js";
import { lockFree } from "../presence/marks.js";
import { argv0For, displayId, worktreeLabel } from "../process-label.js";
import { isStoreOpenFailure, openStore } from "../store/open.js";
import { daemonLogFor, lockFileFor, storePaths } from "../store/paths.js";
import type { AbsolutePath } from "../types/common.js";
import {
  DAEMON_SOCKET_TIMEOUT_MS,
  type DaemonProbe,
  type EnsureDaemonResult,
} from "../types/daemon.js";
import type { DaemonRecord } from "../types/store-records.js";
import { type DaemonRequestError, requestDaemon } from "./client.js";
import { openDaemonLog } from "./log-file.js";
import { socketPathFor } from "./paths.js";

/*
 * Entry points for hooks (task 001-31): only `node:` modules and small
 * Squeal modules are imported, so a hook pays for Node's start and little
 * else.
 */

export interface ProbeOptions {
  /**
   * The worktree's daemon record, when the caller has read it already.
   * `undefined`: read from the store; `null`: none recorded.
   */
  readonly record?: DaemonRecord | null;
  readonly now?: () => number;
  /** Row 011-344: aborts a ping on the wire (`requestDaemon`); it then reads as unresponsive. */
  readonly signal?: AbortSignal | undefined;
}

export interface EnsureDaemonOptions extends ProbeOptions {
  /**
   * The `squeal` CLI script to spawn as `node <cli> daemon <root>`. Review
   * wave 3, B1: each caller passes the CLI it ships (a hook bundle the CLI
   * bundle beside it, `squeal start` itself). `SQUEAL_CLI` overrides it, for
   * tests; with neither, nothing is spawned.
   */
  readonly cli?: AbsolutePath;
  readonly socketTimeoutMs?: number;
  /** Default `process.env`: `SQUEAL_CLI` and the runtime dir of the socket. */
  readonly env?: NodeJS.ProcessEnv;
  /**
   * Spawn the successor of a daemon just asked to step down (task 001-130):
   * no probe, since the old daemon still answers, and `squeal daemon <root>
   * --await-lock <ms>`, which waits up to this long for the lock.
   */
  readonly awaitLockMs?: number;
}

/** The socket to ask for a worktree's daemon, and what it answered there. */
export interface DaemonLocation {
  readonly socketPath: AbsolutePath;
  readonly probe: DaemonProbe;
}

/**
 * Pings the daemon of the worktree at `root`, through `locateDaemon`. Never
 * rejects: a root that gives no socket path is `unresponsive`.
 */
export async function probeDaemon(
  root: AbsolutePath,
  timeoutMs: number,
  options: ProbeOptions & { readonly env?: NodeJS.ProcessEnv } = {},
): Promise<DaemonProbe> {
  try {
    return (await locateDaemon(root, timeoutMs, options)).probe;
  } catch (error) {
    return { state: "unresponsive", reason: `no worktree at ${root}: ${String(error)}` };
  }
}

/**
 * The one rule for which socket serves the worktree at `root`, for hooks
 * and the CLI alike (task 001-71). Review wave 3, S8: the socket the daemon
 * recorded in the store is asked first while its heartbeat is fresh, since a
 * daemon started from another environment may listen elsewhere; then the
 * socket in this environment's runtime dir (spec 001 D1). An unresponsive
 * recorded socket is the answer: that daemon holds the lock. With no daemon
 * on either, the computed socket, where a new daemon binds. Throws only when
 * `root` gives no socket path; never takes longer than twice `timeoutMs`
 * plus the connects.
 */
export async function locateDaemon(
  root: AbsolutePath,
  timeoutMs: number,
  options: ProbeOptions & { readonly env?: NodeJS.ProcessEnv } = {},
): Promise<DaemonLocation> {
  const socketPath = socketPathFor(worktreeIdFor(root), options.env);
  const record = options.record === undefined ? recordedDaemon(root) : options.record;
  const now = options.now ?? Date.now;
  if (
    record !== null &&
    record.socketPath !== socketPath &&
    daemonLiveness(record, now()).state === "alive"
  ) {
    const probe = await ping(record.socketPath, timeoutMs, options.signal);
    if (probe.state !== "absent") return { socketPath: record.socketPath, probe };
  }
  return { socketPath, probe: await ping(socketPath, timeoutMs, options.signal) };
}

async function ping(
  socketPath: AbsolutePath,
  timeoutMs: number,
  signal?: AbortSignal,
): Promise<DaemonProbe> {
  try {
    const response = await requestDaemon(
      socketPath,
      { type: "ping" },
      timeoutMs,
      undefined,
      signal,
    );
    if (response.ok && response.type === "ping") return { state: "alive", ping: response };
    return { state: "unresponsive", reason: `unexpected answer: ${JSON.stringify(response)}` };
  } catch (error) {
    const code = noDaemonCode(error);
    if (code !== null) return { state: "absent", code };
    return { state: "unresponsive", reason: (error as Error).message };
  }
}

/**
 * The code of a socket error that means no daemon listens: `ENOENT` (no
 * socket file) or `ECONNREFUSED` (nobody accepting); `null` for any other.
 */
export function noDaemonCode(error: unknown): "ENOENT" | "ECONNREFUSED" | null {
  const code = (error as DaemonRequestError | null)?.code;
  return code === "ENOENT" || code === "ECONNREFUSED" ? code : null;
}

/**
 * The daemon record of the worktree at `root`; `null` without a store, a row
 * or a record, or when the store stays busy past `busyTimeoutMs`.
 */
export function recordedDaemon(root: AbsolutePath, busyTimeoutMs = 100): DaemonRecord | null {
  try {
    const commonDir = resolveCommonDir(root);
    if (commonDir === null) return null;
    const store = openStore(commonDir, { create: false, busyTimeoutMs });
    if (isStoreOpenFailure(store)) return null;
    try {
      return store.worktrees.get(worktreeIdFor(root))?.daemon ?? null;
    } finally {
      store.close();
    }
  } catch {
    return null;
  }
}

/**
 * Whether the store records a daemon of the worktree at `root` with a fresh
 * heartbeat (D9's grace), by `recordedDaemon`.
 */
export function liveDaemonRecorded(root: AbsolutePath, now: number = Date.now()): boolean {
  return daemonLiveness(recordedDaemon(root), now).state === "alive";
}

/**
 * Row 026-43 (review 0.1.667 B1), row 026-97: whether a daemon of the
 * worktree at `root` is live, for a caller that takes or destroys something
 * when none is. A fresh heartbeat in the store is `alive` without touching
 * the lock file. Otherwise (no store file, no daemon row, or a stale
 * heartbeat), the store connection is closed first and the worktree's daemon
 * lock (`locks/<worktree>.sqlite`, 001 D10) is probed: `absent` only when no
 * repository exists, the lock file is missing, or the lock is free (taken
 * and released at once); `unknown` when a process holds the lock, or when
 * the store, a path to it, or the lock probe cannot be read, is corrupt,
 * newer, busy, or throws. `liveDaemonRecorded` folds `unknown` into "no
 * daemon" for its callers.
 */
export type RecordedLiveness = "alive" | "absent" | "unknown";

export function recordedDaemonLiveness(
  root: AbsolutePath,
  now: number = Date.now(),
  busyTimeoutMs = 100,
): RecordedLiveness {
  try {
    const commonDir = resolveCommonDir(root);
    if (commonDir === null) return "absent";
    const worktreeId = worktreeIdFor(root);
    let storeMissing = false;
    try {
      // Not `existsSync`, which says "missing" for a file it may not read.
      lstatSync(storePaths(commonDir).database);
    } catch (error) {
      if (!isMissing(error)) return "unknown";
      storeMissing = true;
    }
    if (!storeMissing) {
      const store = openStore(commonDir, { create: false, busyTimeoutMs });
      if (isStoreOpenFailure(store)) {
        if (store.reason !== "missing") return "unknown";
      } else {
        let alive: boolean;
        try {
          const daemon = store.worktrees.get(worktreeId)?.daemon ?? null;
          alive = daemonLiveness(daemon, now).state === "alive";
        } finally {
          store.close();
        }
        if (alive) return "alive";
      }
    }
    return daemonLockLiveness(lockFileFor(commonDir, worktreeId));
  } catch {
    return "unknown";
  }
}

/**
 * Row 026-97: `absent` only when the lock file is missing or no process
 * holds it (`lockFree`); `unknown` when held, unreadable, or the probe throws.
 */
function daemonLockLiveness(lockPath: AbsolutePath): RecordedLiveness {
  try {
    // Not `existsSync`, which says "missing" for a file it may not read.
    lstatSync(lockPath);
  } catch (error) {
    return isMissing(error) ? "absent" : "unknown";
  }
  return lockFree(lockPath) ? "absent" : "unknown";
}

/** What `ensureDaemonProcess` did, and the process it spawned (row 011-214). */
export interface EnsuredDaemon {
  readonly result: EnsureDaemonResult;
  /** The spawned daemon's pid; `null` unless `spawned`, or when the spawn failed at once. */
  readonly pid: number | null;
  /**
   * Row 011-219: whether the spawned process ended, by its exit or error
   * event in this process, which `kill(pid, 0)` cannot tell once another
   * process has the pid (review 0.1.319, N1); `true` when none was spawned.
   */
  readonly ended: () => boolean;
}

const none = () => true;
const UNAVAILABLE: EnsuredDaemon = { result: "unavailable", pid: null, ended: none };

/**
 * Makes sure a daemon serves the worktree at `root`, without waiting for one
 * to start: `ensureDaemonProcess`'s result.
 */
export async function ensureDaemon(
  root: AbsolutePath,
  options: EnsureDaemonOptions = {},
): Promise<EnsureDaemonResult> {
  return (await ensureDaemonProcess(root, options)).result;
}

/**
 * Makes sure a daemon serves the worktree at `root`, without waiting for one
 * to start, and names the process it spawned, so `squeal start` can tell a
 * daemon still starting from one that exited (row 011-214).
 *
 * Spec 001 D10: "A hook that finds no live socket spawns `squeal daemon
 * <root>` detached (`detached: true`, `stdio: 'ignore'`, `unref()`), about 70
 * ms, and returns without waiting." Research: on `ENOENT` or `ECONNREFUSED`
 * spawn; a daemon that does not answer in time still holds the lock, so a
 * timeout is `unavailable`, not a reason to spawn. Several hooks spawning at
 * once is harmless: losers of the lock exit.
 *
 * The daemon runs `node <cli> daemon <root>` with the caller's environment
 * ("inherits the environment of the hook that started it with no additions",
 * D11): `process.env` as this process holds it, passed explicitly, since
 * Node 26 gives a spawn without `env` the native environment block, which a
 * `process.env` replaced by its host or a test does not change (row 018-36).
 * On Linux it adds only glibc's arena cap and its mark (`withArenaCap`,
 * spec 025 D26), which the daemon takes out of its own environment before it
 * starts anything (`dropArenaCap`).
 * Its Node is the project's pinned one when `pinnedNode` finds it, with that
 * Node's directory first in `PATH` (spec 018 D18), else the caller's.
 * `<cli>` is `SQUEAL_CLI` when set, else `options.cli`.
 * Its working directory is the store directory, never the root, so a
 * harness can remove the worktree under a live daemon (D10, lessons defect
 * 13); the daemon takes its own temp directory once it holds the lock.
 * On Linux its argv0 is `worktreeLabel` (005 D3, row 005-88), display only:
 * the executable and arguments stay as above.
 *
 * Row 021-32: its stdout and stderr are the worktree's log,
 * `daemonLogFor`, opened for append and rotated at its bound
 * (`openDaemonLog`); when that file cannot be made or opened, `ignore` as
 * D10 says. This process closes its descriptor once the child has its own.
 */
export async function ensureDaemonProcess(
  root: AbsolutePath,
  options: EnsureDaemonOptions = {},
): Promise<EnsuredDaemon> {
  if (options.awaitLockMs === undefined) {
    const timeoutMs = options.socketTimeoutMs ?? DAEMON_SOCKET_TIMEOUT_MS;
    const probe = await probeDaemon(root, timeoutMs, options);
    if (probe.state === "alive") return { result: "alive", pid: null, ended: none };
    if (probe.state === "unresponsive") return UNAVAILABLE;
  }
  const lockWait =
    options.awaitLockMs === undefined ? [] : ["--await-lock", String(options.awaitLockMs)];
  const cli = daemonCliEntry(options.cli, options.env);
  if (cli === null || !existsSync(cli)) return UNAVAILABLE;
  try {
    const commonDir = resolveCommonDir(root);
    if (commonDir === null) return UNAVAILABLE;
    const cwd = storePaths(commonDir).dir;
    mkdirSync(cwd, { recursive: true });
    const node = pinnedNode(root);
    const pinned = "binary" in node;
    const log = openDaemonLog(daemonLogFor(commonDir, worktreeIdFor(root)));
    const child = spawnLogging(log, () =>
      spawn(pinned ? node.binary : process.execPath, [cli, "daemon", root, ...lockWait], {
        argv0: argv0For(worktreeLabel("daemon", root, commonDir, displayId(root))),
        cwd,
        detached: true,
        stdio: log === null ? "ignore" : ["ignore", log, log],
        env: withArenaCap(
          pinned ? { ...process.env, PATH: pathFirst(node.binary, process.env.PATH) } : process.env,
        ),
      }),
    );
    // A spawn that failed has no pid; its error is reported asynchronously, and a hook must never
    // crash on it.
    let ended = child.pid === undefined;
    const end = () => {
      ended = true;
    };
    child.on("error", end);
    child.on("exit", end);
    child.unref();
    return { result: "spawned", pid: child.pid ?? null, ended: () => ended };
  } catch {
    return UNAVAILABLE;
  }
}

/** `start()`'s result, with descriptor `log` closed after it, whether it threw or not. */
function spawnLogging<T>(log: number | null, start: () => T): T {
  try {
    return start();
  } finally {
    if (log !== null) {
      try {
        closeSync(log);
      } catch {
        // Already closed: nothing holds it.
      }
    }
  }
}

/** The `squeal` CLI script the daemon is spawned from: `SQUEAL_CLI`, else `cli`, else `null`. */
export function daemonCliEntry(
  cli?: AbsolutePath,
  env: NodeJS.ProcessEnv = process.env,
): AbsolutePath | null {
  const override = env.SQUEAL_CLI;
  if (override !== undefined && override !== "") return override;
  return cli ?? null;
}
