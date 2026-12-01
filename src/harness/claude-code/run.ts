import { locate } from "../shared/context.js";
import { type AdapterHookDeps, withHarness } from "../shared/hook.js";
import { forgetRoot, sessionLocation } from "../shared/session-root.js";
import type { Handler } from "./hook.js";
import { parseHookInput } from "./input.js";
import { CLAUDE_CODE_TRAITS } from "./traits.js";

export interface HookResult {
  readonly stdout: string;
  readonly stderr: string;
  readonly exitCode: 0 | 2;
}

const SILENT: HookResult = { stdout: "", stderr: "", exitCode: 0 };

/**
 * Hooks that fall back to `CLAUDE_PROJECT_DIR` when their cwd is outside any
 * worktree: SessionEnd must reach the store the session registered in even
 * after the agent left the repository (lessons, defect 5).
 */
const PROJECT_DIR_FALLBACK: ReadonlySet<string> = new Set(["session-end"]);

/**
 * Runs one hook on its stdin text, at the session's root (`sessionLocation`,
 * task 001-405); SessionEnd then forgets it, and a SubagentStop that does
 * not block forgets its subagent's (task 001-415). Spec 001 D9: every hook "exits 0 with no
 * output on any internal error". Malformed input, a cwd outside any git
 * worktree, a missing or unreadable store and every thrown error end silent.
 * `SQUEAL_HOOK_DEBUG=1` reports the swallowed error on stderr, which Claude
 * Code does not show the model after exit 0.
 */
export async function runHandler(
  name: string,
  handler: Handler,
  stdin: string,
  deps: AdapterHookDeps,
): Promise<HookResult> {
  const resolved = withHarness(deps, CLAUDE_CODE_TRAITS);
  try {
    const input = parseHookInput(stdin);
    if (input === null) return SILENT;
    const location =
      sessionLocation(input, name === "session-start", resolved.sessionRoots) ??
      projectDir(name, resolved);
    if (location === null) return SILENT;
    if (name === "session-end") forgetRoot(input, resolved.sessionRoots);
    const outcome = await handler(input, location, resolved);
    if (input.hook_event_name === "SubagentStop" && !blocks(outcome?.output)) {
      forgetRoot(input, resolved.sessionRoots);
    }
    if (outcome === null) return SILENT;
    return {
      stdout: outcome.output === undefined ? "" : JSON.stringify(outcome.output),
      stderr: outcome.stderr ?? "",
      exitCode: outcome.exitCode ?? 0,
    };
  } catch (error) {
    // Row 011-288: a report its output no longer carries stays owed.
    resolved.handOff?.abandon();
    if (resolved.env.SQUEAL_HOOK_DEBUG === "1") {
      return { ...SILENT, stderr: `squeal ${name} hook: ${String(error)}\n` };
    }
    return SILENT;
  }
}

/** A block keeps the subagent going, and its next hooks still need its root. */
function blocks(output: object | undefined): boolean {
  return output !== undefined && "decision" in output && output.decision === "block";
}

function projectDir(name: string, deps: AdapterHookDeps) {
  const dir = deps.env.CLAUDE_PROJECT_DIR;
  return PROJECT_DIR_FALLBACK.has(name) && dir !== undefined && dir !== "" ? locate(dir) : null;
}
