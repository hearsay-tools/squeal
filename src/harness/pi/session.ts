import { locate, usesSqueal } from "../shared/context.js";
import { deliver } from "../shared/deliver.js";
import { ensure } from "../shared/ensure.js";
import { type HookDeps, withContext } from "../shared/hook.js";
import { registerAndHandOver } from "../shared/owed.js";
import { endSession, registerAtStart } from "../shared/session.js";
import { entered, type PiDeps } from "./handed.js";
import type { PiSession, StartReason } from "./protocol.js";

/*
 * The worker's side of spec 009 D2 and D3 on the shared hook code (D6). A
 * consumer is `(session id, "main")`: Pi has no subagent inside one process.
 */

const consumerInput = (session: PiSession) => ({ session_id: session.sessionId });

/**
 * `session_start`: ensure the daemon, register, and return the registration
 * header to queue, or `null`. A repository that does not use Squeal gets
 * nothing, not even a daemon; without a usable store the daemon is still
 * ensured and the first tool boundary registers. `startup` and `resume`
 * unregister every other consumer of the session first; `new` and `fork`
 * carry a new session id, so a new consumer. `reload` re-runs the extension
 * in the same session: a consumer still registered keeps its view and hears
 * nothing, one that is not registers. The primer is not here: it goes in the
 * system prompt (D3 `before_agent_start`).
 */
export async function startSession(
  session: PiSession & { readonly reason: StartReason },
  deps: PiDeps,
): Promise<string | null> {
  const location = locate(session.cwd);
  if (location === null || !usesSqueal(location)) return null;
  let ensured = false;
  const text = await withContext(consumerInput(session), location, deps, async (opened) => {
    ensured = true;
    // Review 0.1.546 B1: the worker keeps the registration it hands here.
    const context = await entered(opened, deps);
    // Row 005-98: the registration first, then the daemon's start, then the hand-over.
    return registerAndHandOver(context, location, deps, {
      say: (startingSince) =>
        registerAtStart(
          { session_id: session.sessionId, source: session.reason },
          context,
          deps,
          startingSince,
        ),
    });
  });
  if (!ensured) await ensure(location, deps);
  return text;
}

/** `session_shutdown`: unregister every consumer of the session, as 001's SessionEnd. */
export async function shutdownSession(session: PiSession, deps: HookDeps): Promise<null> {
  const location = locate(session.cwd);
  if (location !== null) await endSession(consumerInput(session), [location], deps);
  return null;
}

/**
 * A tool boundary: the consumer's delta as text, registering one that is not
 * (shared `deliver`); `edited` when a call of the batch may have changed files.
 * Review 0.1.556: a registration here says the primer unless `session.primed`, the run's
 * system prompt has it; a store that came after the run's start gave that run none.
 */
export async function toolBoundary(
  session: PiSession & { readonly primed?: true },
  deps: PiDeps,
  edited = true,
): Promise<string | null> {
  const location = locate(session.cwd);
  if (location === null) return null;
  // Review 0.1.546 B1: a registration this worker handed is not owed again.
  const boundaryDeps: HookDeps = session.primed === true ? deps : { ...deps, unprimedRun: true };
  return withContext(consumerInput(session), location, boundaryDeps, async (context) =>
    deliver(await entered(context, deps), boundaryDeps, edited),
  );
}
