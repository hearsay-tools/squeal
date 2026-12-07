import { isAbsolute, relative, resolve, sep } from "node:path";
import { CHECK_MOMENTS as MOMENTS } from "../core/daemon/check-groups.js";
import type { CutSpec, ImportCut, TestGroup } from "../core/reach/v3-types.js";
import type { CheckMoment } from "../core/types/check-groups.js";
import type { RelativePath } from "../core/types/common.js";

/*
 * Spec 015 D11: the arguments of `squeal impact`. `--offset` pages the
 * lists (row 015-129). As amended 2026-12-07 (row 015-135), `--cut`,
 * `--without-input` and `--group` repeat, in the space or the `=` form,
 * and apply together in one simulation. A malformed value, a cut path
 * outside the worktree, or a group that is not a test group is a usage
 * error (exit 2).
 */

export const IMPACT_USAGE =
  "squeal impact [<path>...] [--cut <from>[:<to>] ...] [--without-input <glob> ...] [--group <name>=<moment> ...] [--limit <n>] [--offset <n>] [--json]";

export interface ImpactArgs {
  readonly json: boolean;
  readonly limit: number | null;
  readonly offset: number;
  readonly paths: readonly string[];
  /** `--cut` values as given. */
  readonly cuts: readonly string[];
  readonly withoutInputs: readonly string[];
  /** `--group` values as given. */
  readonly groups: readonly string[];
}

const COUNTS = { "--limit": 1, "--offset": 0 } as const;
const LISTS = ["--cut", "--without-input", "--group"] as const;

/** A whole number of `least` or more, digits only: `Number("")` and `Number(" ")` read 0 (row 015-129). */
function count(value: string | undefined, least: number): number | null {
  if (value === undefined || !/^\d+$/.test(value)) return null;
  const n = Number(value);
  return Number.isSafeInteger(n) && n >= least ? n : null;
}

/** The option `arg` names, of `options`, in the space or the `=` form. */
const optionOf = <T extends string>(options: readonly T[], arg: string) =>
  options.find((o) => arg === o || arg.startsWith(`${o}=`));

export function parseImpactArgs(args: readonly string[]): ImpactArgs | { readonly error: string } {
  let json = false;
  const counts: Record<string, number | null> = { "--limit": null, "--offset": 0 };
  const lists: Record<(typeof LISTS)[number], string[]> = {
    "--cut": [],
    "--without-input": [],
    "--group": [],
  };
  const paths: string[] = [];
  for (let at = 0; at < args.length; at++) {
    const arg = args[at] as string;
    const counted = optionOf(Object.keys(COUNTS) as (keyof typeof COUNTS)[], arg);
    const listed = optionOf(LISTS, arg);
    const option = counted ?? listed;
    if (arg === "--json") json = true;
    else if (option !== undefined) {
      const value = arg === option ? args[++at] : arg.slice(option.length + 1);
      if (counted !== undefined) {
        const least = COUNTS[counted];
        const n = count(value, least);
        if (n === null) {
          return {
            error: `${counted} takes a whole number of entries, ${least} or more, not "${value ?? ""}"`,
          };
        }
        counts[counted] = n;
      } else if (listed !== undefined) {
        if (value === undefined || value.trim() === "") {
          return { error: `${listed} takes a value, not "${value ?? ""}"` };
        }
        if (listed === "--cut") {
          const check = parseCutSyntax(value);
          if ("error" in check) return check;
        } else if (listed === "--group") {
          const check = parseGroupSyntax(value);
          if ("error" in check) return check;
        }
        lists[listed].push(value);
      }
    } else if (arg.startsWith("--")) return { error: `unknown option "${arg}"` };
    else paths.push(arg);
  }
  return {
    json,
    limit: counts["--limit"] ?? null,
    offset: counts["--offset"] ?? 0,
    paths,
    cuts: lists["--cut"],
    withoutInputs: lists["--without-input"],
    groups: lists["--group"],
  };
}

/** `path` from `cwd` as a worktree-relative POSIX path; `null` outside the worktree at `root`. */
export function worktreePath(root: string, cwd: string, path: string): RelativePath | null {
  const rel = relative(root, resolve(cwd, path));
  if (rel === ".." || rel.startsWith(`..${sep}`) || isAbsolute(rel)) return null;
  return rel.split(sep).join("/");
}

/** The groups the policy resolves, as `--group` may name them. */
export interface KnownGroups {
  readonly tests: readonly TestGroup[];
  readonly lint: readonly string[];
}

/**
 * The cut flags as one `CutSpec`, `null` with none; an error names the
 * first bad value. `--cut` paths resolve from `cwd`.
 */
export function cutSpecOf(
  args: ImpactArgs,
  where: { readonly root: string; readonly cwd: string },
  known: KnownGroups,
): CutSpec | null | { readonly error: string } {
  if (args.cuts.length + args.withoutInputs.length + args.groups.length === 0) return null;
  const cuts: ImportCut[] = [];
  for (const value of args.cuts) {
    const cut = cutOf(value, where);
    if ("error" in cut) return cut;
    cuts.push(cut);
  }
  const groups: TestGroup[] = [];
  for (const value of args.groups) {
    const group = groupOf(value, known);
    if ("error" in group) return group;
    groups.push(group);
  }
  return { cuts, withoutInputs: args.withoutInputs, groups };
}

function parseCutSyntax(
  value: string,
): readonly [string, string | null] | { readonly error: string } {
  const colon = value.indexOf(":");
  const [from, to] = colon < 0 ? [value, null] : [value.slice(0, colon), value.slice(colon + 1)];
  if (from === "" || to === "") {
    return { error: `--cut takes <from> or <from>:<to>, both paths, not "${value}"` };
  }
  return [from, to];
}

/** `<from>` (a node cut) or `<from>:<to>` (an edge cut). */
function cutOf(
  value: string,
  { root, cwd }: { readonly root: string; readonly cwd: string },
): ImportCut | { readonly error: string } {
  const parsed = parseCutSyntax(value);
  if ("error" in parsed) return parsed;
  const [from, to] = parsed;
  const paths = [from, ...(to === null ? [] : [to])].map((p) => worktreePath(root, cwd, p));
  const outside = paths.indexOf(null);
  if (outside >= 0) {
    return { error: `--cut path "${outside === 0 ? from : to}" is outside the worktree ${root}` };
  }
  const whole = paths.indexOf("");
  if (whole >= 0) {
    return { error: `--cut path "${whole === 0 ? from : to}" names the worktree, not a file` };
  }
  const [fromPath, toPath = null] = paths as RelativePath[];
  return { from: fromPath as RelativePath, to: toPath };
}

function parseGroupSyntax(value: string): TestGroup | { readonly error: string } {
  const at = value.indexOf("=");
  const name = at < 0 ? "" : value.slice(0, at);
  const moment = at < 0 ? "" : value.slice(at + 1);
  if (name === "" || !MOMENTS.includes(moment as CheckMoment)) {
    return {
      error: `--group takes <name>=<moment>, the moment one of ${MOMENTS.join(", ")}, not "${value}"`,
    };
  }
  return { name, at: moment as CheckMoment };
}

/** `<name>=<moment>`, a test group and a moment. */
function groupOf(value: string, known: KnownGroups): TestGroup | { readonly error: string } {
  const parsed = parseGroupSyntax(value);
  if ("error" in parsed) return parsed;
  const { name, at } = parsed;
  if (known.lint.includes(name)) {
    return { error: `--group "${name}" is a lint group; it moves test groups only` };
  }
  if (!known.tests.some((g) => g.name === name)) {
    const names = known.tests.map((g) => g.name).join(", ");
    return { error: `--group "${name}" names no test group; the test groups are ${names}` };
  }
  return { name, at };
}
