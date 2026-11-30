import type { SshResult, SshTarget } from "../../ssh.js";

/*
 * Spec 029 D2.4: the bootstrap runs inside `acquire`, before `remote.setup`
 * (spec 026 D13.1), so the setup script cannot install what it needs. A
 * remote script that lacks a tool exits `MISSING_EXIT` with a
 * `squeal-missing <tool>` line on stderr; the error names the tool, so the
 * user adds it to the machine's image or template.
 */

export const MISSING_EXIT = 4;

/** Shell: `need <tool>...` exits `MISSING_EXIT` naming the first one not on `PATH`. */
export const NEED = `need() { for t in "$@"; do command -v "$t" >/dev/null 2>&1 || { printf 'squeal-missing %s\\n' "$t" >&2; exit ${MISSING_EXIT}; }; done; }`;

/** Shell: exits `MISSING_EXIT` when there is no `git`. */
export const NEED_GIT = `command -v git >/dev/null 2>&1 || { printf 'squeal-missing git\\n' >&2; exit ${MISSING_EXIT}; }`;

/** The error for a script that found a tool missing; `null` when it did not. */
export function missingTool(target: SshTarget, result: SshResult): string | null {
  if (result.code !== MISSING_EXIT) return null;
  const tool = /squeal-missing (\S+)/.exec(result.stderr)?.[1];
  if (tool === undefined) return null;
  return (
    `${target.destination} has no ${tool}: the SSH bootstrap needs it before remote.setup runs; ` +
    "add it to the machine's image or template"
  );
}
