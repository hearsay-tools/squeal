import type { LoadedPolicy } from "../core/types/policy.js";

/*
 * Row 005-164 (spec 019 D6): what `squeal checks` says of squeal.config.json
 * beside the checks it lists. The loader's own diagnostics (`loadPolicy`),
 * from the one read the listing uses: a file Squeal cannot use, and each
 * `checks` entry it left out and why. Without them an empty or partly
 * rejected `checks` read as "no checks key" and a rejected check vanished.
 */

/** The loader's problems that bear on `squeal checks`. */
export interface ChecksConfig {
  /** The file exists and Squeal cannot use it, so every key is a default: the loader's reason. */
  readonly unusable: string | null;
  /** Each problem of the `checks` key or one of its entries, in the loader's order. */
  readonly rejected: readonly string[];
}

export const NO_CONFIG_PROBLEMS: ChecksConfig = { unusable: null, rejected: [] };

/**
 * A problem of `checks` starts with its quoted path, `"checks"` or
 * `"checks[<n>]..."`, or is an unknown key under one: anchored, so a value
 * elsewhere that reads "checks" is not one.
 */
const CHECKS_PROBLEM = /^(?:unknown key )?"checks(?:"|\[)/;

export function checksConfig(loaded: LoadedPolicy): ChecksConfig {
  if (loaded.unparsed === true) return { unusable: loaded.problems[0] ?? null, rejected: [] };
  return { unusable: null, rejected: loaded.problems.filter((p) => CHECKS_PROBLEM.test(p)) };
}

/** The first line of `squeal checks`. */
export function introLine(config: ChecksConfig, accepted: number): string {
  if (config.unusable !== null) {
    return "Squeal cannot use squeal.config.json, so these are the default checks.";
  }
  if (accepted > 0) return "The checks Squeal runs in this repository (squeal.config.json):";
  // Row 005-164: an empty `checks` and a missing one read the same; neither is claimed.
  return config.rejected.length === 0
    ? "squeal.config.json declares no checks; these are the default checks."
    : "Squeal accepted no check in squeal.config.json, so these are the default checks.";
}

/** The block after the first line that names what Squeal could not use, with the recovery; `null` with none. */
export function problemsBlock(config: ChecksConfig, command: string): string | null {
  const check = `\`${command} setup --check\``;
  if (config.unusable !== null) {
    return [
      `squeal.config.json: ${shown(config.unusable)}`,
      `Fix the file; ${check} shows whether Squeal can use it.`,
      "",
    ].join("\n");
  }
  if (config.rejected.length === 0) return null;
  return [
    "Rejected in squeal.config.json, so Squeal does not run them:",
    ...config.rejected.map((problem) => `  ${shown(problem)}`),
    `Fix each in squeal.config.json; ${check} shows what is still rejected.`,
    "",
  ].join("\n");
}

/**
 * `problem` without the file's text: the loader's reason up to its `, got
 * <value>`, which can quote a whole object or the parser's view of the
 * file. Keep the path, the reason and the loader's validated group name.
 */
function shown(problem: string): string {
  if (problem.startsWith("not valid JSON")) return "not valid JSON";
  const got = problem.indexOf(", got ");
  if (got === -1) return problem;
  const group = /; group "[A-Za-z0-9][A-Za-z0-9_-]*" is left out$/.exec(problem);
  return problem.slice(0, got) + (group?.[0] ?? "");
}
