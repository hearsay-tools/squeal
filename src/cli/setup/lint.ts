import { existsSync } from "node:fs";
import { dirname, join, posix } from "node:path";
import type { AbsolutePath } from "../../core/types/common.js";
import type { LintTool } from "../../core/types/lint.js";
import type { Policy } from "../../core/types/policy.js";

/*
 * The linters a worktree has, for `squeal setup --plan` (spec 005 D3 as
 * amended 2026-12-04, row 005-145; spec 017 D1, D11): each tool Squeal can
 * run, whether the project installed it and which tracked config files name
 * it. Read-only, and no linter is loaded or run.
 */

/** One tool Squeal's lint check can run, as the worktree has it. */
export interface DetectedLinter {
  readonly tool: LintTool;
  /** `node_modules/<tool>/package.json` exists from the root up, as Node resolves the package. */
  readonly installed: boolean;
  /** Tracked config files of the tool, worktree-relative and sorted. */
  readonly configFiles: readonly string[];
}

/** The policy's `lint` keys beside what the worktree has. */
export interface LintFact {
  /** Policy `lint.enabled`. */
  readonly enabled: boolean;
  /** Policy `lint.tools`. */
  readonly configuredTools: readonly LintTool[];
  /** Every tool Squeal can run, in `TOOLS` order, installed or not. */
  readonly detected: readonly DetectedLinter[];
}

const TOOLS: readonly LintTool[] = ["eslint", "oxlint"];

/** Config file names by tool: ESLint's flat and legacy names, oxlint's JSON and config files. */
const CONFIG_NAMES: Readonly<Record<LintTool, RegExp>> = {
  eslint: /^(eslint\.config\.(js|mjs|cjs|ts|mts|cts)|\.eslintrc(\.(js|cjs|mjs|json|yaml|yml))?)$/,
  oxlint: /^(\.oxlintrc\.json|oxlint\.config\.(json|ts|mjs|js))$/,
};

const SKIPPED_DIRS = /(^|\/)(node_modules|fixture|fixtures|__fixtures__|docs)(\/|$)/;

export function detectLint(
  root: AbsolutePath,
  tracked: readonly string[],
  policy: Policy,
): LintFact {
  const configs = tracked.filter((path) => !SKIPPED_DIRS.test(path));
  return {
    enabled: policy.lint.enabled,
    configuredTools: policy.lint.tools,
    detected: TOOLS.map((tool) => ({
      tool,
      installed: installed(root, tool),
      configFiles: configs.filter((path) => CONFIG_NAMES[tool].test(posix.basename(path))).sort(),
    })),
  };
}

/** `<dir>/node_modules/<tool>/package.json` from the root up, as `discoverOxlint` looks for it. */
function installed(root: string, tool: LintTool): boolean {
  for (let dir = root; ; dir = dirname(dir)) {
    if (existsSync(join(dir, "node_modules", tool, "package.json"))) return true;
    if (dirname(dir) === dir) return false;
  }
}
