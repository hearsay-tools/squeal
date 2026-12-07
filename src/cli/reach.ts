import type { CodeStore } from "../core/code/store/types.js";
import { readPolicy } from "../core/daemon/policy.js";
import { findWorktreeRoot } from "../core/fs/git-layout.js";
import { lexerReady } from "../core/reach/modules.js";
import { checkGroupsOf, readSnapshot } from "../core/reach/read.js";
import { buildReport } from "../core/reach/report.js";
import type { ReachReport } from "../core/reach/report-types.js";
import { openExistingCodeStore } from "../core/reach/stale-coverage.js";
import { CLI_READ_RETRY_MS, withStatusStore } from "../core/status/open.js";
import type { RelativePath } from "../core/types/common.js";
import type { CliIo } from "./main.js";
import { cutSpecOf, IMPACT_USAGE, parseImpactArgs, worktreePath } from "./reach-args.js";
import { formatImpact } from "./reach-format.js";
import { statusCommand } from "./status-command.js";

/*
 * Spec 015 D11: `squeal impact`, the on-demand edit-impact report (usage in
 * `reach-args.ts`). Pull only: it reads the stores, needs no daemon, runs
 * no test and writes nothing; it opens the code store only when it exists,
 * never creating it. Exit 0 with an answer, the proposal included; 1 when
 * there is no store or a path is outside the worktree; 2 on a usage error.
 * `squeal reach` is its hidden deprecated alias (amended 2026-11-22, row
 * 015-128). As amended 2026-12-07 (row 015-135): `v: 3` facts and exact
 * cuts, and `--cut`, `--without-input` and `--group` simulate together.
 */

export { IMPACT_USAGE };

/** What the deprecated alias prints to stderr before a text answer; `--json` stays quiet. */
export const REACH_DEPRECATED =
  "squeal reach is deprecated: use squeal impact, which gives the same answer.\n";

/** Entries per part in the text, D11's default. */
export const REACH_LIMIT = 10;

/** `squeal reach`, hidden and deprecated: `squeal impact`, with a notice on stderr unless `--json`. */
export function reachCommand(args: readonly string[], io: CliIo): Promise<number> {
  if (!args.includes("--json")) io.stderr(REACH_DEPRECATED);
  return impactCommand(args, io);
}

const usage = (io: CliIo, error: string) => {
  io.stderr(`squeal impact: ${error}\n\nUsage: ${IMPACT_USAGE}\n`);
  return 2;
};

/** `squeal impact`. Async only to compile the lexer, which reads barrels. */
export async function impactCommand(args: readonly string[], io: CliIo): Promise<number> {
  const parsed = parseImpactArgs(args);
  if ("error" in parsed) return usage(io, parsed.error);
  const cwd = io.cwd ?? process.cwd();
  const command = statusCommand(io.env ?? process.env);
  // Validate cut paths and group names before opening the store so malformed values always exit 2.
  const worktree = findWorktreeRoot(cwd);
  const spec =
    worktree === null
      ? null
      : cutSpecOf(parsed, { root: worktree, cwd }, checkGroupsOf(readPolicy(worktree)));
  if (spec !== null && "error" in spec) return usage(io, spec.error);
  await lexerReady;
  // Text lists 10 per part by default; --json gives every entry unless --limit is given.
  const limit = parsed.limit ?? (parsed.json ? null : REACH_LIMIT);
  const read = withStatusStore(cwd, { busyRetryMs: CLI_READ_RETRY_MS }, (context) => {
    const { root } = context;
    const paths = parsed.paths.map((p) => [p, worktreePath(root, cwd, p)] as const);
    const outside = paths.find(([, p]) => p === null);
    if (outside !== undefined)
      return { message: `"${outside[0]}" is outside the worktree ${root}` };
    const named = paths.length === 0 ? null : paths.map(([, p]) => p as RelativePath);
    const promotedGroups = new Set(
      (spec?.groups ?? []).filter((g) => g.at !== "manual").map((g) => g.name),
    );
    const run = (code: CodeStore | null): ReachReport => {
      const { snapshot, listed } = readSnapshot({
        store: context.store,
        root,
        code,
        promotedGroups,
      });
      return buildReport(snapshot, {
        paths: named,
        limit,
        offset: parsed.offset,
        command,
        listed,
        spec,
      });
    };
    const code = openExistingCodeStore(context.commonDir, CLI_READ_RETRY_MS);
    if (code === null) return run(null);
    try {
      return code.read(() => run(code));
    } finally {
      code.close();
    }
  });
  if (!("v" in read)) {
    const answer = "available" in read ? read : { v: 1, available: false, message: read.message };
    io.stdout(parsed.json ? `${JSON.stringify(answer, null, 2)}\n` : `${read.message}\n`);
    return 1;
  }
  io.stdout(parsed.json ? `${JSON.stringify(read, null, 2)}\n` : formatImpact(read, command));
  return 0;
}
