import { failureOf, textOf } from "../shared/git.js";
import { DEFAULT_SHARED_REF } from "../shared/refs.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { LoadedExport } from "./select.js";
import {
  CONFIG_FILE,
  type ConfigAt,
  isInvalid,
  parseConfig,
  type ToTree,
} from "./select-compare.js";
import {
  blobText,
  commitOf,
  discover,
  git,
  LOCAL_TIMEOUT_MS,
  type LoadContext,
  loadGiven,
} from "./select-load.js";

/*
 * Spec 018 D37 (row 018-91): `ci select`'s reads of the repository, bounded:
 * a fixed number of git calls for `--to` and the base, at most
 * `DISCOVERY_DEPTH` first parents walked, one `ls-remote` and one fetch of
 * one results ref, and four calls per export. It reads commits, never the
 * working tree, and writes no ref, config or `FETCH_HEAD`.
 */

/** D37: first parents of `merge-base(base, to)` searched for an export. */
export const DISCOVERY_DEPTH = 50;

export interface SelectGitOptions {
  readonly root: AbsolutePath;
  /** Where relative `--export` files are. */
  readonly cwd: string;
  /** `--base`; `null` for the default. */
  readonly base: string | null;
  readonly to: string;
  /** `--export` files, refs or commits; empty to discover one. */
  readonly exports: readonly string[];
  /** The command's environment (`GITHUB_BASE_REF`). */
  readonly env: Readonly<Record<string, string | undefined>>;
}

/** What the git reads give the pure core. */
export interface SelectRead {
  readonly to: ToTree | null;
  readonly exports: readonly LoadedExport[];
  readonly fallback: readonly string[];
  /** `.node-version`, else `.nvmrc`, at `--to`, trimmed; `null` when neither. */
  readonly nodePin: string | null;
  readonly warnings: readonly string[];
}

/** `--to`'s files and directories with their ids (`ls-tree -r -t`), and its root tree. */
async function treeOf(root: AbsolutePath, commit: string): Promise<ToTree | string> {
  const listed = await git(root, ["ls-tree", "-r", "-t", "-z", "--full-tree", commit]);
  if (listed.code !== 0) return failureOf(listed, LOCAL_TIMEOUT_MS);
  const files = new Map<RelativePath, string>();
  const trees = new Map<RelativePath, string>();
  for (const line of listed.stdout.toString("utf8").split("\0")) {
    const tab = line.indexOf("\t");
    if (tab === -1) continue;
    const [, type, oid] = line.slice(0, tab).split(" ");
    const path = line.slice(tab + 1);
    if (type === "tree") trees.set(`${path}/`, oid as string);
    else files.set(path, oid as string);
  }
  const top = textOf(await git(root, ["rev-parse", `${commit}^{tree}`]));
  if (top !== null) trees.set("./", top);
  const config = await blobText(root, files.get(CONFIG_FILE));
  return { commit, files, trees, config: parseConfig(config) };
}

/** `--base`, else `origin/$GITHUB_BASE_REF`, else `origin/HEAD`. */
function baseName(options: SelectGitOptions): string {
  if (options.base !== null) return options.base;
  const ref = options.env.GITHUB_BASE_REF;
  return ref !== undefined && ref !== "" ? `origin/${ref}` : "origin/HEAD";
}

/** D37: the reads of one `ci select`. */
export async function readForSelect(options: SelectGitOptions): Promise<SelectRead> {
  const { root } = options;
  const warnings: string[] = [];
  const toCommit = await commitOf(root, options.to);
  if (toCommit === null) {
    const why = `no-commit: --to ${options.to} is not a commit here`;
    return { to: null, exports: [], fallback: [why], nodePin: null, warnings };
  }
  const tree = await treeOf(root, toCommit);
  if (typeof tree === "string") {
    return { to: null, exports: [], fallback: [`no-commit: ${tree}`], nodePin: null, warnings };
  }
  const pin =
    (await blobText(root, tree.files.get(".node-version"))) ??
    (await blobText(root, tree.files.get(".nvmrc")));
  const nodePin = pin === null ? null : pin.trim() || null;
  const base = await commitOf(root, baseName(options));
  const fallback: string[] = [];
  let line: string[] = [];
  if (base === null) {
    warnings.push(`base ${baseName(options)} is not a commit here`);
  } else {
    const merged = textOf(await git(root, ["merge-base", base, toCommit]));
    if (merged === null || merged === "") fallback.push("shallow-history");
    else {
      const args = ["rev-list", "--first-parent", `--max-count=${DISCOVERY_DEPTH}`, merged];
      line = (textOf(await git(root, args)) ?? "").split("\n").filter(Boolean);
    }
  }
  const prefix = sharedRef(tree.config);
  const ctx: LoadContext = { root, options, tree, base, line, prefix, warnings, fallback };
  const exports: LoadedExport[] = [];
  if (options.exports.length > 0) {
    for (const spec of options.exports) exports.push(await loadGiven(ctx, spec));
  } else if (base === null) {
    fallback.push(`no-base: ${baseName(options)}`);
  } else if (fallback.length === 0) {
    const found = await discover(ctx);
    if (found !== null) exports.push(found);
  }
  return { to: tree, exports, fallback, nodePin, warnings };
}

function sharedRef(config: ConfigAt): string {
  if (isInvalid(config)) return DEFAULT_SHARED_REF;
  const shared = config.config?.shared;
  const ref =
    typeof shared === "object" && shared !== null ? (shared as { ref?: unknown }).ref : undefined;
  return typeof ref === "string" && ref !== "" ? ref : DEFAULT_SHARED_REF;
}
