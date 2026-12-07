import { readPolicy } from "../core/daemon/policy.js";
import { repositoryRootOf } from "../core/daemon/user-config.js";
import { findWorktreeRoot, resolveCommonDir } from "../core/fs/git-layout.js";
import { isLocalPool, stackFor } from "../core/runner-host/remote/pools.js";
import { loadRemoteSettings, type WhenLost } from "../core/runner-host/remote/settings.js";
import { boundText } from "../core/scheduler/command-hold.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { ExecBeginOutcome } from "../core/types/daemon.js";
import { execBegin, execEnd } from "./exec-place.js";
import { runRemote } from "./exec-ssh.js";
import { signalCode, untilSignal } from "./held-process.js";
import {
  closeHold,
  type DaemonHold,
  daemonHoldText,
  HOLD_NOT_STARTED,
  HOLD_WAIT_MS,
  type HoldDeps,
  holdDaemon,
  openHold,
  parseHeld,
  recordChild,
  recordPlacement,
  type Session,
  untilText,
} from "./hold-life.js";
import { runHeldHere } from "./local-permit.js";
import type { CliIo } from "./main.js";

/*
 * Spec 030 D1, D2 (row 030-04): `squeal exec [--max <duration>] -- <command>
 * [args...]` runs the command as it is, where the worktree's pool stack
 * places it, with validation on hold, and stores nothing. With no remote
 * pool, or `remote.allowed: false`, it runs here as `squeal hold` does.
 * Otherwise the worktree's daemon places it (`exec-begin`): on its remote
 * machine with no local permit, here, or nowhere (exit 125). A daemon that
 * is not there or does not answer is never bypassed: the stack's
 * `whenLost` says whether the command runs here or not at all.
 */

const USAGE = "usage: squeal exec [--max <duration>] -- <command> [args...]\n";

/** Every start line ends with it (D1.5). */
const NOT_RECORDED = "output is not recorded; Squeal's stored results are unchanged";

/** Where the stack sends the command before the daemon is asked. */
type Plan =
  | { readonly kind: "local"; readonly why: string }
  | { readonly kind: "remote"; readonly whenLost: WhenLost };

export async function execCommand(
  args: readonly string[],
  io: CliIo,
  deps: HoldDeps = {},
): Promise<number> {
  const parsed = parseHeld(args);
  if (typeof parsed === "string") {
    io.stderr(`squeal exec: ${parsed}\n${USAGE}`);
    return 2;
  }
  const cwd = io.cwd ?? process.cwd();
  const root = findWorktreeRoot(cwd);
  const env = (io.env ?? process.env) as NodeJS.ProcessEnv;
  const plan: Plan =
    root === null
      ? { kind: "local", why: `${cwd} is not inside a git worktree` }
      : planOf(root, env);
  const opened = await openHold(
    "exec",
    parsed,
    io,
    deps,
    plan.kind === "local" ? "local" : undefined,
  );
  if ("refused" in opened) return opened.refused;
  const { session } = opened;
  if ("none" in opened) io.stderr(`squeal: nothing is on hold: ${opened.none}\n`);
  if (plan.kind === "local") {
    const told = await holdDaemon(session, deps.holdWaitMs ?? HOLD_WAIT_MS);
    return here(session, plan.why, told, deps);
  }
  const lost = (why: string, told: DaemonHold) => whenLost(session, plan.whenLost, why, told, deps);
  if ("none" in opened) return lost("no Squeal daemon has run in this worktree", { state: "none" });
  const told = await holdDaemon(session, deps.holdWaitMs ?? HOLD_WAIT_MS);
  if (told.state === "none") return lost("no Squeal daemon serves this worktree", told);
  if (told.state === "failed") return lost(`its daemon did not take the hold (${told.why})`, told);
  const { value: placed, signal } = await untilSignal((abort) =>
    execBegin(session, abort, () =>
      io.stderr("squeal exec: the daemon is still bringing the remote tree up to date\n"),
    ),
  );
  if (signal !== null) {
    await execEnd(session);
    await closeHold(session);
    io.stderr(`squeal exec: \`${session.held?.command}\` did not start: stopped by ${signal}\n`);
    return signalCode(signal);
  }
  if (!("outcome" in placed)) {
    const why = placed.daemon === "none" ? "no Squeal daemon serves this worktree" : placed.why;
    return lost(`its daemon could not place the command (${why})`, told);
  }
  return placedRun(session, placed.outcome, told, deps);
}

/** D2.1: no remote pool, a stack of `local` alone, or `remote.allowed: false` runs here. */
function planOf(root: AbsolutePath, env: NodeJS.ProcessEnv): Plan {
  const commonDir = resolveCommonDir(root);
  if (commonDir === null) return { kind: "local", why: `${root} has no Git common directory` };
  const found = stackFor(loadRemoteSettings(env), repositoryRootOf(root, commonDir), commonDir);
  const remote = found?.stack.pools.find((pool) => !isLocalPool(pool));
  if (found === null || remote === undefined || isLocalPool(remote)) {
    return { kind: "local", why: "no remote pool is configured for this repository" };
  }
  if (!readPolicy(root).remote.allowed) {
    return { kind: "local", why: "remote lanes are forbidden here (remote.allowed: false)" };
  }
  // A stack that lists `local` before its first remote pool takes runs here first.
  const first = found.stack.pools[0];
  return {
    kind: "remote",
    whenLost: first !== undefined && isLocalPool(first) ? "local" : remote.whenLost,
  };
}

async function placedRun(
  session: Session,
  outcome: ExecBeginOutcome,
  told: DaemonHold,
  deps: HoldDeps,
): Promise<number> {
  const { io } = session;
  const command = session.command.join(" ");
  if (outcome.placement === "local") {
    await recordPlacement(session, "local");
    return here(session, outcome.reason, told, deps);
  }
  if (outcome.placement === "refused") {
    await execEnd(session);
    await closeHold(session);
    io.stderr(
      `squeal exec: \`${command}\` did not start: ${outcome.reason}; ` +
        `run \`squeal hold -- ${command}\` to run it here on hold\n`,
    );
    return HOLD_NOT_STARTED;
  }
  const pool = outcome.pool === null ? "" : `, pool ${outcome.pool}`;
  io.stderr(
    `squeal exec: running \`${command}\` on remote machine ${outcome.machineId}${pool} ` +
      `(Node ${outcome.nodeVersion}, ${outcome.platform}); ${heldText(session)}; ${NOT_RECORDED}\n`,
  );
  let childSet: Promise<void> = Promise.resolve();
  const ended = await runRemote(
    {
      ssh: outcome.ssh,
      treeRoot: outcome.treeRoot,
      envPath: outcome.envPath,
      token: session.held?.token ?? "",
      command: session.command,
    },
    (child) => {
      // Review 0.1.777 B1: persist the SSH child's identity so wrapper-only death keeps the hold live.
      childSet = recordChild(session, child);
    },
  );
  await childSet;
  if (typeof ended !== "number") io.stderr(`squeal exec: ${ended.failed}\n`);
  // D3.2: the remote tree is swept while the machine is still busy, before the hold ends.
  const end = await execEnd(session);
  if (!("outcome" in end)) {
    const why = end.daemon === "none" ? "no Squeal daemon serves this worktree" : end.why;
    io.stderr(
      `squeal exec: the remote tree was not swept (${why}); the next Squeal run there sweeps it\n`,
    );
  } else if (end.outcome.kind === "sweep-failed") {
    io.stderr(
      `squeal exec: the remote tree was not swept (${end.outcome.error}); the next Squeal run there sweeps it\n`,
    );
  }
  await closeHold(session);
  return typeof ended === "number" ? ended : ended.code;
}

/**
 * D2.3: the daemon cannot place the command. `whenLost: "local"` runs it
 * here, saying why; `"not-run"` removes the hold and refuses it.
 */
async function whenLost(
  session: Session,
  policy: WhenLost,
  why: string,
  told: DaemonHold,
  deps: HoldDeps,
): Promise<number> {
  if (policy === "local") {
    await recordPlacement(session, "local");
    return here(session, `not on the remote: ${why}`, told, deps);
  }
  await closeHold(session);
  const command = session.command.join(" ");
  session.io.stderr(
    `squeal exec: \`${command}\` did not start: ${why}, and the remote stack's whenLost is ` +
      `"not-run"; run \`squeal hold -- ${command}\` to run it here on hold\n`,
  );
  return HOLD_NOT_STARTED;
}

/** Runs the command here with a host permit (D5), its start line saying why here. */
function here(session: Session, why: string, told: DaemonHold, deps: HoldDeps): Promise<number> {
  return runHeldHere(session, deps.permits, (permit, hostSlots) => {
    session.io.stderr(
      `squeal exec: running \`${session.command.join(" ")}\` here (${why}) with host permit ` +
        `${permit.permitIndex + 1} of ${hostSlots}; ${heldText(session)}; ${NOT_RECORDED}` +
        `${daemonHoldText(told)}\n`,
    );
  });
}

function heldText(session: Session): string {
  return session.held === null
    ? "nothing is on hold"
    : `validation is on hold at most ${untilText(session.held, boundText)}`;
}
