import type { TreeCpu } from "../core/capacity/cores.js";
import {
  acquireExecPermit,
  type ExecPermit,
  type ExecPermitBlocker,
  type ExecPermitWait,
} from "../core/capacity/exec-permit.js";
import { loadUserConfig } from "../core/daemon/user-config.js";
import { worktreeIdFor } from "../core/fs/git-layout.js";
import { slowSlotDir } from "../core/slow/slot.js";
import type { AbsolutePath } from "../core/types/common.js";
import { type NotRun, signalCode, untilSignal } from "./held-process.js";
import { closeHold, HOLD_NOT_STARTED, runHere, type Session } from "./hold-life.js";

/*
 * Spec 030 D5 (row 030-04): a command `squeal hold` or `squeal exec` runs
 * here takes 1 permit of the user's host pool (`capacity.hostSlots`) before
 * it starts, waits for it at most 120 s with a line at once and every 15 s,
 * and past that removes its hold, names the holders and exits 125. A remote
 * `squeal exec` takes none.
 */

/** The host pool and its bounds; tests give a pool of their own. */
export interface PermitDeps {
  /** Default `slowSlotDir(env)`. */
  readonly dir?: AbsolutePath;
  /** Default `capacity.hostSlots` of the user's config. */
  readonly hostSlots?: number;
  /** Default `createTreeCpu()`: this wrapper's tree, the command included. */
  readonly cores?: TreeCpu | null;
  readonly waitMs?: number;
  readonly pollMs?: number;
  readonly statusEveryMs?: number;
  /** Default `acquireExecPermit`; a test that counts store writes gives one that writes no lock file. */
  readonly acquire?: typeof acquireExecPermit;
}

/**
 * Takes the permit, then runs the session's command here and returns its
 * code; `onGranted` says the start line first. Releases the permit, then
 * removes the hold. A wait past its bound, or ended by a signal, removes the
 * hold and starts nothing: `HOLD_NOT_STARTED`, or `128 + n` for signal `n`;
 * so does a pool it cannot take a permit of at all.
 */
export async function runHeldHere(
  session: Session,
  deps: PermitDeps | undefined,
  onGranted: (permit: ExecPermit, hostSlots: number) => void,
): Promise<number> {
  const { io } = session;
  const env = (io.env ?? process.env) as NodeJS.ProcessEnv;
  const hostSlots = deps?.hostSlots ?? loadUserConfig({ env }).config.capacity.hostSlots;
  const prefix = `squeal ${session.name}`;
  const acquire = deps?.acquire ?? acquireExecPermit;
  const command = session.command.join(" ");
  const taken = await untilSignal((abort) =>
    acquire({
      dir: deps?.dir ?? slowSlotDir(env),
      token: session.held?.token ?? `${process.pid}-${Date.now()}`,
      worktreeId: worktreeIdFor(session.root ?? (session.cwd as AbsolutePath)),
      command,
      hostSlots,
      ...(deps?.cores === undefined ? {} : { cores: deps.cores }),
      signal: abort,
      onWait: (wait) => io.stderr(`${prefix}: ${waitText(wait)}\n`),
      log: (line) => io.stderr(`${line}\n`),
      ...(deps?.waitMs === undefined ? {} : { waitMs: deps.waitMs }),
      ...(deps?.pollMs === undefined ? {} : { pollMs: deps.pollMs }),
      ...(deps?.statusEveryMs === undefined ? {} : { statusEveryMs: deps.statusEveryMs }),
    }).catch((error: unknown) => (error instanceof Error ? error : new Error(String(error)))),
  );
  const { value: result, signal } = taken;
  // The pool's directory could not be prepared or read: loud, never a run past the pool.
  if (result instanceof Error) {
    await closeHold(session);
    io.stderr(
      `${prefix}: nothing is on hold and \`${command}\` did not start: ` +
        `could not take a host permit: ${result.message}\n`,
    );
    return HOLD_NOT_STARTED;
  }
  if (result.kind === "refused") {
    await closeHold(session);
    if (result.reason === "aborted" || signal !== null) {
      io.stderr(
        `${prefix}: \`${command}\` did not start: stopped while it waited for a host permit\n`,
      );
      return signalCode(signal);
    }
    io.stderr(
      `${prefix}: nothing is on hold and \`${command}\` did not start: no host permit came free ` +
        `in ${seconds(result.waitMs)} (${result.markedCores} of ${result.hostSlots} cores marked busy); ` +
        `held by ${blockersText(result.blockers)}\n`,
    );
    return HOLD_NOT_STARTED;
  }
  const { permit } = result;
  let ended: number | NotRun;
  try {
    onGranted(permit, hostSlots);
    ended = await runHere(session);
  } finally {
    permit.release();
  }
  if (typeof ended !== "number") io.stderr(`${prefix}: ${ended.failed}\n`);
  await closeHold(session);
  return typeof ended === "number" ? ended : ended.code;
}

/** D5.4's wait line: the marked cores against the slots, how long, and who holds them. */
export function waitText(wait: ExecPermitWait): string {
  return (
    `waiting for a host permit: ${wait.markedCores} of ${wait.hostSlots} cores marked busy; ` +
    `waited ${seconds(wait.waitedMs)} of ${seconds(wait.waitMs)}; held by ${blockersText(wait.blockers)}`
  );
}

/** The holders, each named as `squeal ps` would find it; `nobody marked` when none. */
export function blockersText(blockers: readonly ExecPermitBlocker[]): string {
  if (blockers.length === 0) return "no marked holder";
  return blockers.map(blockerText).join(", ");
}

/**
 * One holder: another held command (its mark), a daemon (its mark's
 * worktree, cores and permits), or a lock file whose mark expired or never
 * was (its pid and worktree, or unknown).
 */
export function blockerText(blocker: ExecPermitBlocker): string {
  const { exec, lock } = blocker;
  if (exec !== undefined) {
    const permit = exec.permitIndex === null ? "waiting" : `permit ${exec.permitIndex}`;
    const cores = blocker.cores === undefined ? "" : `, ${blocker.cores} cores`;
    return `command \`${exec.command}\` (pid ${exec.pid}, ${permit}${cores})`;
  }
  if (lock !== undefined) {
    if (lock.unknown === true || lock.pid === undefined) return `${lock.file} (holder unknown)`;
    const tree = lock.worktreeId === undefined ? "" : `, worktree ${lock.worktreeId}`;
    return `${lock.file} (pid ${lock.pid}${tree}, no fresh mark)`;
  }
  const cores = blocker.cores === undefined ? "" : `${blocker.cores} cores, `;
  return `daemon of worktree ${blocker.id} (${cores}${blocker.grant} permits)`;
}

function seconds(ms: number): string {
  return `${Math.round(ms / 1_000)} s`;
}
