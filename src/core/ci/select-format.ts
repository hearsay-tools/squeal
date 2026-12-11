import { compare } from "../fs/compare.js";
import type { RelativePath } from "../types/common.js";
import type { SelectPlan, ShardFile } from "./select-types.js";

/*
 * Spec 018 D37, D38 (row 018-91): the plan's views. `list` and `args` print
 * paths for a runner's own command; `$GITHUB_OUTPUT` gets compact keys and
 * never a file list (GitHub caps outputs at 1 MB).
 */

/** `--shard <i>/<n>`. */
export interface ShardPick {
  readonly index: number;
  readonly count: number;
}

/** The plan's selected files, or shard `pick`'s files; sorted and deduplicated. */
export function pickedFiles(plan: SelectPlan, pick: ShardPick | null): ShardFile[] {
  const files =
    pick === null
      ? plan.projects.flatMap((p) => p.selected.map((f) => ({ project: p.project, path: f.path })))
      : (plan.shards.find((s) => s.index === pick.index)?.files ?? []);
  const seen = new Set<string>();
  return [...files]
    .sort((a, b) => compare(a.path, b.path) || compare(a.project, b.project))
    .filter((f) => {
      const id = `${f.project}\0${f.path}`;
      if (seen.has(id)) return false;
      seen.add(id);
      return true;
    });
}

/** The plan with only shard `pick` in `shards`. */
export function onlyShard(plan: SelectPlan, pick: ShardPick | null): SelectPlan {
  return pick === null
    ? plan
    : { ...plan, shards: plan.shards.filter((s) => s.index === pick.index) };
}

const joined = (items: readonly string[], z: boolean) =>
  items.map((item) => `${item}${z ? "\0" : "\n"}`).join("");

/** `path` relative to `cwd` (`""`: the root); a path outside it stays as it is. */
function relativeTo(path: RelativePath, cwd: string): string {
  const dir = cwd.replace(/^\.\/+/, "").replace(/\/+$/, "");
  return dir === "" || dir === "." || !path.startsWith(`${dir}/`)
    ? path
    : path.slice(dir.length + 1);
}

/** `--format list`: one path per line (NUL with `-z`), relative to `cwd` when given. */
export function listView(files: readonly ShardFile[], z: boolean, cwd: string | null): string {
  const paths = [...new Set(files.map((f) => (cwd === null ? f.path : relativeTo(f.path, cwd))))];
  return joined(paths.sort(compare), z);
}

/**
 * Review 0.1.787 S1: whether `path`, as `runner`'s `--format args` token,
 * cannot be passed as a literal path: one starting with `-` reads as an
 * option; pytest reads `[` as a node id. Node's globs read a backslash as an
 * escape, and expand braces holding a comma before any character class
 * applies, so `[{]x,y[}]` still matches `x` and `y` (checked by running
 * `node --test`). Such a plan runs everything (`unsafe-path`).
 */
export function unsafeArgument(
  runner: string,
  path: RelativePath,
  cwd: string | undefined,
): boolean {
  if (runner === "node-test") {
    const token = relativeTo(path, cwd ?? "");
    return token.startsWith("-") || token.includes("\\") || BRACE_LIST.test(token);
  }
  if (runner === "pytest") return path.startsWith("-") || path.includes("[");
  return runner === "jest" && path.startsWith("-");
}

/** A `{` with a comma and then a `}` after it: a brace list, however it is escaped. */
const BRACE_LIST = /\{.*,.*\}/s;

/** Node's glob characters, each written as a one-character class (`[` as `[[]`). */
const NODE_GLOB = /[*?[\]{}()]/g;

/**
 * `--format args` for `runner` (D37), or why there is none: `node-test`
 * paths relative to the project's `cwd`, glob characters escaped; `pytest`
 * one path per line for `@argsfile`; `jest` `--runTestsByPath` and the
 * paths (nothing at all when there are none, so `xargs -r` runs nothing);
 * `vitest` refused, its arguments being substring filters; refused too
 * when a path is no literal argument (`unsafeArgument`).
 */
export function argsView(
  runner: string,
  files: readonly ShardFile[],
  cwd: string | null,
  z: boolean,
): string | { readonly error: string } {
  const paths = [...new Set(files.map((f) => f.path))].sort(compare);
  const unsafe = paths.find((p) => unsafeArgument(runner, p, cwd ?? undefined));
  if (unsafe !== undefined) {
    return {
      error: `--format args: ${unsafe} is no safe ${runner} argument; run its full command`,
    };
  }
  if (runner === "node-test") {
    const relative = paths.map((p) => relativeTo(p, cwd ?? "").replace(NODE_GLOB, "[$&]"));
    return joined(relative, z);
  }
  if (runner === "pytest") return joined(paths, z);
  if (runner === "jest") return paths.length === 0 ? "" : joined(["--runTestsByPath", ...paths], z);
  if (runner === "vitest") {
    return {
      error:
        "--format args refuses vitest: its arguments are substring filters; run the manifest with squeal ci record --select <manifest>",
    };
  }
  return { error: `--format args has no form for runner "${runner}"; use --format list` };
}

/** D38: the `$GITHUB_OUTPUT` lines. */
export function githubOutput(plan: SelectPlan): string {
  const count = plan.shards.length;
  const selected = plan.projects.reduce((sum, p) => sum + p.selected.length, 0);
  const shards = Array.from({ length: count }, (_, i) => i + 1);
  const commits = plan.exports
    .filter((e) => e.ignored === undefined && e.commit !== null)
    .map((e) => e.commit);
  return [
    `full=${plan.full}`,
    `selected_count=${selected}`,
    `shard_count=${count}`,
    `matrix=${JSON.stringify({ shard: shards })}`,
    `export_commits=${commits.join(",")}`,
    "",
  ].join("\n");
}
